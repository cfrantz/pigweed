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
use core::cmp::min;
use core::ptr::NonNull;

use memory_config::MemoryRegionType;
use pw_status::{Error, Result};

use crate::Kernel;
use crate::scheduler::thread::ProcessRef;

// NOTE: we assume a rust slice is a fat pointer consisting of a pointer to data and a length.
struct Slice {
    addr: NonNull<u8>,
    size: usize,
}

// A buffer that resides in a process
//
// INVARIANTS:
// * All access to the underlying memory is done through the `UserBuffer`. The
//  `UserBuffer` will never expose a pointer or reference to the underlying memory.
//  Additionally `UserBuffer` is in its own leaf module to guard against other
//  code having access to its private fields.
// * Operation on the buffer always respects the access rights of the process to which
//   it is bound.
pub struct SyscallBuffer {
    // Pointer to an iovec of byte buffers.
    addr: NonNull<Slice>,
    // The sum of the sizes of all the buffers in the iovec.
    size: usize,
    // The length of the iovec:
    //     iovec_len will be >= 0 if `addr` points at a slice of slices.
    //     iovec_len will be -1 if `addr` points at a single u8 slice.
    iovec_len: isize,
    access_type: MemoryRegionType,
}

impl SyscallBuffer {
    /// Create a new iovec-buffer with access rights bound to the current process.
    pub fn new_iovec_in_current_process<K: Kernel>(
        kernel: K,
        access_type: MemoryRegionType,
        address: usize,
        length: usize,
    ) -> Result<Self> {
        let sched = kernel.get_scheduler().lock(kernel);
        let process = sched.current_thread().process();

        // SAFETY: Since there is no dynamic memory and processes can not be
        // terminated and restarted, the access check can happen at buffer creates
        // and still uphold the invariant that the processes access rights are respected.
        //
        // TODO: https://pwbug.dev/442660183 - Handle access checks with process termination.
        if !process.range_has_access(
            access_type,
            address..address + length * core::mem::size_of::<Slice>(),
        ) {
            return Err(Error::PermissionDenied);
        }

        let Some(addr) = NonNull::new(core::ptr::with_exposed_provenance_mut(address)) else {
            return Err(Error::InvalidArgument);
        };
        let iovec = unsafe { core::slice::from_raw_parts(addr.as_ptr(), length) };
        let size = Self::check_access(access_type, iovec, process)?;
        Ok(Self {
            addr,
            size,
            iovec_len: length as isize,
            access_type,
        })
    }

    /// Create a new single buffer with access rights bound to the current process.
    pub fn new_buffer_in_current_process<K: Kernel>(
        kernel: K,
        access_type: MemoryRegionType,
        address: usize,
        length: usize,
    ) -> Result<Self> {
        let sched = kernel.get_scheduler().lock(kernel);
        let process = sched.current_thread().process();

        // SAFETY: Since there is no dynamic memory and processes can not be
        // terminated and restarted, the access check can happen at buffer creates
        // and still uphold the invariant that the processes access rights are respected.
        //
        // TODO: https://pwbug.dev/442660183 - Handle access checks with process termination.
        if !process.range_has_access(access_type, address..address + length) {
            return Err(Error::PermissionDenied);
        }

        let Some(addr) = NonNull::new(core::ptr::with_exposed_provenance_mut(address)) else {
            return Err(Error::InvalidArgument);
        };
        Ok(Self {
            addr,
            size: length,
            iovec_len: -1,
            access_type,
        })
    }

    fn check_access<K: Kernel>(
        access_type: MemoryRegionType,
        iovec: &[Slice],
        process: ProcessRef<K>,
    ) -> Result<usize> {
        let mut size = 0;
        // Check each component of the slice.
        for v in iovec.iter() {
            if v.size == 0 {
                // We don't have to check permissions of a zero-length slice.
                // Rust will typically create an invalid pointer to represent a zero-length slice.
                continue;
            }
            let start = v.addr.as_ptr() as usize;
            let end = start + v.size;
            size += v.size;
            if !process.range_has_access(access_type, start..end) {
                return Err(Error::PermissionDenied);
            }
        }
        Ok(size)
    }

    /// Returns the size of the buffer.
    #[must_use]
    pub fn size(&self) -> usize {
        self.size
    }

    /// Reduce the size of the buffer
    ///
    /// # Panics
    /// Panics if new_len is greater than the current buffer length.
    pub fn truncate(&mut self, new_size: usize) {
        pw_assert::assert!(new_size <= self.size);
        self.size = new_size;
    }

    /// Copy from this buffer into another.
    ///
    /// Copies data from this buffer into `into_buffer`, starting at `offset` bytes
    /// from the beginning of this buffer.  Will copy maximum number of bytes
    /// that exist and this buffer and will fit into `into_buffer`
    ///
    /// # Returns
    /// - Ok(0): No data was copied.  This can occur if `offset` is equal to the
    ///   size of the buffer or `into_buffer is of size zero.
    /// - Ok(len): Returns the number of bytes copied.
    /// - Error::PermissionDenied: Either this buffer is not readable or `into_buffer`
    ///   is not writeable
    /// - Error::OutOfRange: `offset` is larger than the size of the buffer.
    pub fn copy_into(&self, offset: usize, into_buffer: &mut SyscallBuffer) -> Result<usize> {
        if !self.access_type.is_readable() || !into_buffer.access_type.is_writeable() {
            return Err(Error::PermissionDenied);
        }

        if offset > self.size {
            return Err(Error::OutOfRange);
        }

        let available_bytes = self.size - offset;
        let copy_len = min(available_bytes, into_buffer.size);

        // We create slice-of-slice for the source and destination in case they're single buffers.
        // We won't use these unless the iovec_len is correct.
        let single_src = [self.as_slice()];
        let single_dst = [into_buffer.as_slice()];

        let src = if self.iovec_len == -1 {
            single_src.as_slice()
        } else {
            self.as_slice_slice()
        };
        let dst = if into_buffer.iovec_len == -1 {
            single_dst.as_slice()
        } else {
            into_buffer.as_slice_slice()
        };

        let copied = Self::copy_iovec_to_iovec(offset, copy_len, src, dst);
        Ok(copied)
    }

    fn copy_iovec_to_iovec(
        src_offset: usize,
        copy_len: usize,
        src: &[Slice],
        dst: &[Slice],
    ) -> usize {
        let mut copy_len = copy_len;
        let mut copied = 0;
        // src and dst indices into the slice of slices.
        let mut src_index = 0;
        let mut dst_index = 0;
        // src and dst offsets of the slice indexed by src_index or dst_index.
        let mut src_offset = src_offset;
        let mut dst_offset = 0;

        // Advance src index to the src slice that contains the actual start.
        while src_offset >= src[src_index].size {
            src_offset -= src[src_index].size;
            src_index += 1;
        }
        loop {
            // Determine how many bytes we can copy.
            let n = min(
                src[src_index].size - src_offset,
                dst[dst_index].size - dst_offset,
            );
            let n = min(n, copy_len);
            unsafe {
                src[src_index]
                    .addr
                    .byte_add(src_offset)
                    .copy_to(dst[dst_index].addr.byte_add(dst_offset), n);
            }

            copied += n;
            copy_len -= n;
            if copy_len == 0 {
                // Exit if we're done.
                return copied;
            }

            // Advance to the next src slice if we've exhausted this one.
            src_offset += n;
            if src_offset == src[src_index].size {
                src_index += 1;
                src_offset = 0;
            }

            // Advance to the next dst slice if we've exhausted this one.
            dst_offset += n;
            if dst_offset == dst[dst_index].size {
                dst_index += 1;
                dst_offset = 0;
            }
        }
    }

    #[must_use]
    fn as_slice_slice(&self) -> &[Slice] {
        // TODO: panic if iovec_len == -1
        // When iovec_len >= 0, `addr` points to a userspace slice of slices.
        unsafe { core::slice::from_raw_parts(self.addr.as_ptr(), self.iovec_len as usize) }
    }

    #[must_use]
    pub fn as_slices(&self) -> &[&[u8]] {
        unsafe {
            // Safety: Address and size are checked and validated in `new()`.
            // The `Slice` type is isomorphic to the underlying rust representation of a slice.
            core::mem::transmute(self.as_slice_slice())
        }
    }

    #[must_use]
    fn as_slice(&self) -> Slice {
        // TODO: panic if iovec_len >= 0.  You must not use this slice if the buffer is an iovec.
        // When iovec_len == -1, `addr` points to a userspace u8 buffer of length `self.size`.
        let addr = unsafe { core::mem::transmute::<NonNull<Slice>, NonNull<u8>>(self.addr) };
        Slice {
            addr,
            size: self.size,
        }
    }
}
