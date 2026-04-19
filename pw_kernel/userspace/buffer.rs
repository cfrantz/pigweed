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

/// Converts a slice into syscall args for a SyscallBuffer in the kernel.
/// The kernel SyscallBuffer can handle either single buffers or a vector
/// of buffers.  We distinguish between them via the sign of the length.
/// - Positive lengths represent the size of a single buffer.
/// - Negative lengths represent the length of the vector of buffers.
pub trait AsSyscallBuffer {
    fn as_raw(self) -> (*const u8, isize);
}

// Converts a simple u8 slice.
impl AsSyscallBuffer for &[u8] {
    fn as_raw(self) -> (*const u8, isize) {
        (self.as_ptr(), self.len() as isize)
    }
}

// Converts a simple u8 array.
impl<const N: usize> AsSyscallBuffer for &[u8; N] {
    fn as_raw(self) -> (*const u8, isize) {
        (self.as_ptr(), self.len() as isize)
    }
}

// Converts a slice of u8 slices.
impl AsSyscallBuffer for &[&[u8]] {
    fn as_raw(self) -> (*const u8, isize) {
        (self.as_ptr() as *const u8, -(self.len() as isize))
    }
}

// Converts an array of u8 slices.
impl<const N: usize> AsSyscallBuffer for &[&[u8]; N] {
    fn as_raw(self) -> (*const u8, isize) {
        (self.as_ptr() as *const u8, -(self.len() as isize))
    }
}

/// Converts a mutable slice into syscall args for a SyscallBuffer in the kernel.
pub trait AsSyscallBufferMut {
    fn as_raw_mut(self) -> (*mut u8, isize);
}

// Converts a simple u8 slice.
impl AsSyscallBufferMut for &mut [u8] {
    fn as_raw_mut(self) -> (*mut u8, isize) {
        (self.as_mut_ptr(), self.len() as isize)
    }
}

// Converts a simple u8 array.
impl<const N: usize> AsSyscallBufferMut for &mut [u8; N] {
    fn as_raw_mut(self) -> (*mut u8, isize) {
        (self.as_mut_ptr(), self.len() as isize)
    }
}

// Converts a slice of u8 slices.
impl AsSyscallBufferMut for &mut [&mut [u8]] {
    fn as_raw_mut(self) -> (*mut u8, isize) {
        (self.as_mut_ptr() as *mut u8, -(self.len() as isize))
    }
}

// Converts an array of u8 slices.
impl<const N: usize> AsSyscallBufferMut for &mut [&mut [u8]; N] {
    fn as_raw_mut(self) -> (*mut u8, isize) {
        (self.as_mut_ptr() as *mut u8, -(self.len() as isize))
    }
}
