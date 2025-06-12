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

use core::arch::asm;

use riscv;

mod exceptions;
mod protection;
mod regs;
mod spinlock;
mod threads;

// TODO: choose the timer implementation relevant to the target.
//mod timer;
#[path = "riscv/rv_timer.rs"]
mod timer;

use crate::arch::ArchInterface;

pub struct Arch {}

impl ArchInterface for Arch {
    type ThreadState = threads::ArchThreadState;
    type BareSpinLock = spinlock::BareSpinLock;
    type Clock = timer::Clock;
    type MemoryConfig = protection::MemoryConfig;

    fn early_init() {
        // Ibex has custom double-fault-detection (see
        // https://ibex-core.readthedocs.io/en/latest/03_reference/exception_interrupts.html#double-fault-detect).
        // Opentitan has logic that looks at the double_fault_seen_o signal from
        // ibex, and raises fatal_core_event. Unfortunately, this prevents our
        // kernel-crash handler from executing, which is really annoying. So we
        // clear the CPUCTRLSTS.SYNC_EXC_SEEN bit on every trap to ensure that
        // ibex never detects a double fault.
        // Revisit this after talking to the open-titan team to better
        // understand how firmware should notify the user about fatal errors
        // (and capture critical information)
        // FIXME: This logic should only be used on ibex.
        //csr_clear_bits::<{ csr::IBEX_CPUCTRLSTS }>(csr::IBEX_CPUCTLRSTS_MASK_SYNC_EXC_SEEN);
        unsafe {
            core::arch::asm!("csrc 0x7c0, {val}", val = in(reg) 0x40);
        }

        // Make sure interrupts are disabled
        Self::disable_interrupts();
        // TODO: hack to set MTVEC on Opentitan Earlgrey.
        exceptions::setup_traps();

        timer::early_init();
    }

    fn init() {
        timer::init();
    }

    fn enable_interrupts() {
        unsafe {
            riscv::register::mstatus::set_mie();
        }
    }

    fn disable_interrupts() {
        unsafe {
            riscv::register::mstatus::clear_mie();
        }
    }

    fn interrupts_enabled() -> bool {
        riscv::register::mstatus::read().mie()
    }

    fn idle() {
        riscv::asm::wfi();
    }

    fn panic() -> ! {
        unsafe {
            asm!("ebreak");
        }
        #[allow(clippy::empty_loop)]
        loop {}
    }
}
