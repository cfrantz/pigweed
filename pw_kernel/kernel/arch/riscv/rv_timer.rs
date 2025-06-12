// Copyright 2025 The Pigweed Authors
//
// Licensed under the Apache License, Version 2.0 (the "License"); you may not
// use this file except in compliance with the License. You may obtain a copy of
// the License at
//
//     https://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS, WITHOUT
// WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied. See the
// License for the specific language governing permissions and limitations under
// the License.

use core::ptr::{with_exposed_provenance, with_exposed_provenance_mut};
use kernel_config::{KernelConfig, KernelConfigInterface};
use pw_log::info;
use time::Clock as _;
use time::Duration;

use crate::arch::riscv::spinlock::InterruptGuard;
use crate::scheduler;

const RV_TIMER_BASE: usize = 0x4010_0000;
const RV_TIMER_CTRL: usize = RV_TIMER_BASE + 0x04;
const RV_TIMER_INTR_ENABLE: usize = RV_TIMER_BASE + 0x100;
const RV_TIMER_INTR_STATE: usize = RV_TIMER_BASE + 0x104;
const RV_TIMER_COMPARE: usize = RV_TIMER_BASE + 0x118;
const RV_TIMER_VALUE: usize = RV_TIMER_BASE + 0x110;

fn read_mtime() -> u64 {
    // TODO: make sure this is 32bit safe by reading high and low parts separately.
    let reg = with_exposed_provenance::<u64>(RV_TIMER_VALUE);
    unsafe { reg.read_volatile() }
}

fn write_mtimecmp(value: u64) {
    let reg = with_exposed_provenance_mut::<u64>(RV_TIMER_COMPARE);
    // TODO: make sure this is 32bit safe by writing high and low parts separately.
    unsafe { reg.write_volatile(value) }
}

#[inline(never)]
fn set_next_monotonic_tick() {
    let _guard = InterruptGuard::new();
    ack_timer();

    let now = read_mtime();

    let ticks_per_monotonic: Duration<Clock> =
        time::Duration::from_millis((1000 / KernelConfig::SCHEDULER_TICK_HZ).into());
    // safe to cast to u64 as ticks_per_monotonic will never be negative here,
    let next = now.checked_add(ticks_per_monotonic.ticks().cast_unsigned());
    if let Some(val) = next {
        write_mtimecmp(val);
    } else {
        pw_assert::debug_panic!("next_monotonic_tick overflow");
    }
}

fn disable_timer() {
    unsafe {
        // Simply disable the interrupt.
        riscv::register::mie::clear_mtimer();
    }
}

fn enable_timer() {
    unsafe {
        riscv::register::mie::set_mtimer();
    }
}

fn ack_timer() {
    let intr_state = with_exposed_provenance_mut::<u32>(RV_TIMER_INTR_STATE);
    unsafe {
        // Clear any pending interrupt.
        intr_state.write_volatile(1);
    }
}

fn init_timer() {
    let ctrl = with_exposed_provenance_mut::<u32>(RV_TIMER_CTRL);
    let intr_enable = with_exposed_provenance_mut::<u32>(RV_TIMER_INTR_ENABLE);
    let intr_state = with_exposed_provenance_mut::<u32>(RV_TIMER_INTR_STATE);
    let compare = with_exposed_provenance_mut::<u64>(RV_TIMER_COMPARE);
    unsafe {
        // Set the compare value to the maximum.
        compare.write_volatile(u64::MAX);
        // Clear any pending interrupt.
        intr_state.write_volatile(1);
        // Enable interrupts.
        intr_enable.write_volatile(1);
        // Start the timer.
        ctrl.write_volatile(1);
    }
}

pub fn early_init() {
    info!("starting monotonic timer");
    init_timer();

    disable_timer();
    set_next_monotonic_tick();
    enable_timer();
}

pub fn init() {}

pub fn mtimer_tick() {
    set_next_monotonic_tick();

    scheduler::tick(Clock::now());
}

pub struct Clock;

impl time::Clock for Clock {
    // TODO: For OpenTitan Earlgrey:
    // - on the FPGA, the peripheral clock domain is 6 Mhz.
    // - on the chip, the peripheral clock domain is 24 Mhz.
    const TICKS_PER_SEC: u64 = 6_000_000;

    fn now() -> time::Instant<Self> {
        time::Instant::from_ticks(read_mtime())
    }
}
