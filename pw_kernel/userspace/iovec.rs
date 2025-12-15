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

/// Convert a type into a slice.
pub trait AsSlice {
    type R: AsIoVec;
    fn as_slice(self) -> Self::R;
}

/// Convert a slice into an iovec.
pub trait AsIoVec {
    unsafe fn as_iovec<'a>(&'a self) -> &'a [&'a [u8]];
}

// Converts a single buffer into an iovec of 1.
impl AsIoVec for &[u8] {
    unsafe fn as_iovec<'b>(&'b self) -> &'b [&'b [u8]] {
        core::slice::from_ref(self)
    }
}
// Converts an iovec to an iovec (no-op).
impl AsIoVec for &[&[u8]] {
    unsafe fn as_iovec<'b>(&'b self) -> &'b [&'b [u8]] {
        *self
    }
}

// Converts a slice to a slice (no-op).
impl<'a> AsSlice for &'a [u8] {
    type R = &'a [u8];
    fn as_slice(self) -> Self::R {
        self
    }
}
// Converts an array to a slice.
impl<'a, const N: usize> AsSlice for &'a [u8; N] {
    type R = &'a [u8];
    fn as_slice(self) -> Self::R {
        self.as_slice()
    }
}
// Converts a slice of buffers to a slice (no-op).
impl<'a> AsSlice for &'a [&'a [u8]] {
    type R = &'a [&'a [u8]];
    fn as_slice(self) -> Self::R {
        self
    }
}
// Converts an array of buffers to a slice.
impl<'a, const N: usize> AsSlice for &'a [&'a [u8]; N] {
    type R = &'a [&'a [u8]];
    fn as_slice(self) -> Self::R {
        self.as_slice()
    }
}

/// Converts a type into a mutable slice.
pub trait AsSliceMut {
    type R: AsIoVecMut;
    fn as_slice(self) -> Self::R;
}

/// Converts a mutable slice into an iovec.
pub trait AsIoVecMut {
    unsafe fn as_iovec<'b>(&'b mut self) -> &'b mut [&'b mut [u8]];
}

// Converts a single buffer into an iovec of 1.
impl AsIoVecMut for &mut [u8] {
    unsafe fn as_iovec<'b>(&'b mut self) -> &'b mut [&'b mut [u8]] {
        unsafe {
            // SAFETY: Clearly 'b has a shorter lifetime than whatever Self is.
            core::mem::transmute::<&mut [&mut [u8]], &'b mut [&'b mut [u8]]>(core::slice::from_mut(
                self,
            ))
        }
    }
}
// Converts an iovec to an iovec (no-op).
impl AsIoVecMut for &mut [&mut [u8]] {
    unsafe fn as_iovec<'b>(&'b mut self) -> &'b mut [&'b mut [u8]] {
        unsafe {
            // SAFETY: Clearly 'b has a shorter lifetime than whatever Self is.
            core::mem::transmute::<&mut [&mut [u8]], &'b mut [&'b mut [u8]]>(*self)
        }
    }
}

// Converts a slice to a slice (no-op).
impl<'a> AsSliceMut for &'a mut [u8] {
    type R = &'a mut [u8];
    fn as_slice(self) -> Self::R {
        self
    }
}
// Converts an array to a slice.
impl<'a, const N: usize> AsSliceMut for &'a mut [u8; N] {
    type R = &'a mut [u8];
    fn as_slice(self) -> Self::R {
        self.as_mut_slice()
    }
}
// Converts a slice of buffers to a slice (no-op).
impl<'a> AsSliceMut for &'a mut [&'a mut [u8]] {
    type R = &'a mut [&'a mut [u8]];
    fn as_slice(self) -> Self::R {
        self
    }
}
// Converts an array of buffers to a slice.
impl<'a, const N: usize> AsSliceMut for &'a mut [&'a mut [u8]; N] {
    type R = &'a mut [&'a mut [u8]];
    fn as_slice(self) -> Self::R {
        self.as_mut_slice()
    }
}
