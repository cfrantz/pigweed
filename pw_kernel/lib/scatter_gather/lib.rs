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
#![no_std]
use core::cmp::min;
use core::ptr::NonNull;

// NOTE: we assume a rust slice is a fat pointer consisting of a pointer to data and a length.
/// A Slice<T> is a struct with identical layout to a Rust slice.
pub struct Slice<T> {
    pub addr: NonNull<T>,
    pub size: usize,
}

impl<T> Slice<T> {
    pub fn as_slice(&self) -> &[T] {
        unsafe { core::slice::from_raw_parts(self.addr.as_ptr(), self.size) }
    }
}

/// Scatter Gather copy allows copying data between arbitrarily shaped vectors of slices.
/// - `src_offset` allows starting the copy at an arbitrary item (regardless of the shape of the slice).
/// - 'copy_len' specifies the number of items to be copied.
/// - The `src` and `dst` are vectors of slices.
///
/// Returns the number of items copied.
pub fn scatter_gather_copy<T: Sized>(
    mut src_offset: usize,
    mut copy_len: usize,
    src: &[Slice<T>],
    dst: &[Slice<T>],
) -> usize {
    if src.is_empty() || dst.is_empty() || copy_len == 0 {
        return 0;
    }
    let mut copied = 0;
    // src and dst indices into the slice of slices.
    let mut src_index = 0;
    let mut dst_index = 0;
    // src and dst offsets of the slice indexed by src_index or dst_index.
    let mut dst_offset = 0;

    // Advance src index to the src slice that contains the actual start.
    while src_offset >= src[src_index].size {
        src_offset -= src[src_index].size;
        src_index += 1;
        if src_index == src.len() {
            return copied;
        }
    }
    loop {
        // Determine how many elements we can copy.
        let n = min(
            src[src_index].size - src_offset,
            dst[dst_index].size - dst_offset,
        );
        let n = min(n, copy_len);
        unsafe {
            src[src_index]
                .addr
                .add(src_offset)
                .copy_to(dst[dst_index].addr.add(dst_offset), n);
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
            if src_index == src.len() {
                return copied;
            }
        }

        // Advance to the next dst slice if we've exhausted this one.
        dst_offset += n;
        if dst_offset == dst[dst_index].size {
            dst_index += 1;
            dst_offset = 0;
            if dst_index == dst.len() {
                return copied;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl<T> Slice<T> {
        fn new<'a>(s: &'a [&'a [T]]) -> &'a [Slice<T>] {
            unsafe { core::mem::transmute(s) }
        }
        fn new_mut<'a>(s: &'a mut [&'a mut [T]]) -> &'a [Slice<T>] {
            unsafe { core::mem::transmute(s) }
        }
    }

    // Checks that the layout of `Slice<T>` is the same as `&[T]`.
    #[test]
    fn slice_layout() {
        let a = &mut [0u8, 1, 2, 3];
        let b = unsafe { core::mem::transmute::<&[u8], Slice<u8>>(a) };
        let a_ptr = NonNull::new(a.as_mut_ptr()).expect("ptr is not null");
        let a_len = a.len();
        assert_eq!(a_ptr, b.addr);
        assert_eq!(a_len, b.size);
    }

    #[test]
    fn copy_one_buffer() {
        let a = [0u8, 1, 2, 3];
        let mut b = [0u8; 4];
        let len = scatter_gather_copy(
            0,
            b.len(),
            Slice::new(&[a.as_slice()]),
            Slice::new_mut(&mut [b.as_mut_slice()]),
        );
        assert_eq!(len, 4);
        assert_eq!(a, b);
    }

    #[test]
    fn copy_buffers() {
        let a1 = [0u8, 1, 2, 3];
        let a2 = [4u8, 5];
        let a3 = [6u8, 7];
        let mut b = [0u8; 8];
        let len = scatter_gather_copy(
            0,
            b.len(),
            Slice::new(&[a1.as_slice(), a2.as_slice(), a3.as_slice()]),
            Slice::new_mut(&mut [b.as_mut_slice()]),
        );
        assert_eq!(len, 8);
        assert_eq!(b, [0u8, 1, 2, 3, 4, 5, 6, 7]);
    }

    // 1. Basic Boundary and Edge Cases
    #[test]
    fn test_zero_copy_len() {
        let a = [1u8, 2, 3];
        let mut b = [0u8; 3];
        let len = scatter_gather_copy(
            0,
            0, // copy_len is 0
            Slice::new(&[a.as_slice()]),
            Slice::new_mut(&mut [b.as_mut_slice()]),
        );
        assert_eq!(len, 0);
        assert_eq!(b, [0, 0, 0]);
    }

    #[test]
    fn test_empty_src_array() {
        let mut b = [0u8; 4];
        let len = scatter_gather_copy(
            0,
            4,
            Slice::new(&[]), // Empty source vector
            Slice::new_mut(&mut [b.as_mut_slice()]),
        );
        assert_eq!(len, 0);
    }

    #[test]
    fn test_empty_dst_array() {
        let a = [1u8, 2];
        let len = scatter_gather_copy(
            0,
            2,
            Slice::new(&[a.as_slice()]),
            Slice::new_mut(&mut []), // Empty dest vector
        );
        assert_eq!(len, 0);
    }

    // 2. Source Offsets
    #[test]
    fn test_src_offset_skips_slice() {
        let a1 = [1u8, 2];
        let a2 = [3u8, 4, 5];
        let mut b = [0u8; 5];
        let len = scatter_gather_copy(
            3, // Skip first slice entirely, and skip 1 element of the second slice
            5,
            Slice::new(&[a1.as_slice(), a2.as_slice()]),
            Slice::new_mut(&mut [b.as_mut_slice()]),
        );
        assert_eq!(len, 2); // Should only copy [4, 5]
        assert_eq!(b, [4, 5, 0, 0, 0]);
    }

    #[test]
    fn test_src_offset_exact_boundary() {
        let a1 = [1u8, 2];
        let a2 = [3u8, 4];
        let mut b = [0u8; 4];
        let len = scatter_gather_copy(
            2, // Starts exactly at the beginning of a2
            4,
            Slice::new(&[a1.as_slice(), a2.as_slice()]),
            Slice::new_mut(&mut [b.as_mut_slice()]),
        );
        assert_eq!(len, 2);
        assert_eq!(b, [3, 4, 0, 0]);
    }

    #[test]
    fn test_src_offset_out_of_bounds() {
        let a = [1u8, 2];
        let mut b = [0u8; 2];
        let len = scatter_gather_copy(
            5, // Out of bounds
            2,
            Slice::new(&[a.as_slice()]),
            Slice::new_mut(&mut [b.as_mut_slice()]),
        );
        assert_eq!(len, 0);
        assert_eq!(b, [0, 0]);
    }

    // 3. Lengths and Truncations
    #[test]
    fn test_copy_len_less_than_available() {
        let a = [1u8, 2, 3, 4];
        let mut b = [0u8; 4];
        let len = scatter_gather_copy(
            0,
            2, // Restrict to copying only 2 elements
            Slice::new(&[a.as_slice()]),
            Slice::new_mut(&mut [b.as_mut_slice()]),
        );
        assert_eq!(len, 2);
        assert_eq!(b, [1, 2, 0, 0]);
    }

    #[test]
    fn test_dst_shorter_than_src() {
        let a = [1u8, 2, 3, 4];
        let mut b = [0u8; 2];
        let len = scatter_gather_copy(
            0,
            10, // Try to copy more than dst can hold
            Slice::new(&[a.as_slice()]),
            Slice::new_mut(&mut [b.as_mut_slice()]),
        );
        assert_eq!(len, 2); // Truncates at dst bounds
        assert_eq!(b, [1, 2]);
    }

    #[test]
    fn test_src_shorter_than_dst() {
        let a = [1u8, 2];
        let mut b = [0u8; 4];
        let len = scatter_gather_copy(
            0,
            10, // Try to copy more than src has
            Slice::new(&[a.as_slice()]),
            Slice::new_mut(&mut [b.as_mut_slice()]),
        );
        assert_eq!(len, 2); // Truncates at src bounds
        assert_eq!(b, [1, 2, 0, 0]);
    }

    // 4. Shape Mismatch (Scatter, Gather, Misalignment)
    #[test]
    fn test_scatter() {
        let a = [1u8, 2, 3, 4];
        let mut b1 = [0u8; 1];
        let mut b2 = [0u8; 2];
        let mut b3 = [0u8; 1];
        let len = scatter_gather_copy(
            0,
            4,
            Slice::new(&[a.as_slice()]), // 1 large src slice
            Slice::new_mut(&mut [b1.as_mut_slice(), b2.as_mut_slice(), b3.as_mut_slice()]), // Spread over 3 dst slices
        );
        assert_eq!(len, 4);
        assert_eq!(b1, [1]);
        assert_eq!(b2, [2, 3]);
        assert_eq!(b3, [4]);
    }

    #[test]
    fn test_misaligned_slices() {
        let a1 = [1u8, 2, 3];
        let a2 = [4u8, 5];
        let mut b1 = [0u8; 2];
        let mut b2 = [0u8; 4];
        let len = scatter_gather_copy(
            0,
            5,
            Slice::new(&[a1.as_slice(), a2.as_slice()]), // Boundaries at [3, 2]
            Slice::new_mut(&mut [b1.as_mut_slice(), b2.as_mut_slice()]), // Boundaries at [2, 4]
        );
        assert_eq!(len, 5);
        assert_eq!(b1, [1, 2]);
        assert_eq!(b2, [3, 4, 5, 0]);
    }

    // 5. Zero-Length Inner Slices
    #[test]
    fn test_empty_slices_in_src() {
        let a1 = [1u8, 2];
        let a2: [u8; 0] = [];
        let a3 = [3u8, 4];
        let mut b = [0u8; 4];
        let len = scatter_gather_copy(
            0,
            4,
            Slice::new(&[a1.as_slice(), a2.as_slice(), a3.as_slice()]), // inner slice a2 has length 0
            Slice::new_mut(&mut [b.as_mut_slice()]),
        );
        assert_eq!(len, 4);
        assert_eq!(b, [1, 2, 3, 4]); // Zero length slice should be cleanly skipped
    }

    #[test]
    fn test_empty_slices_in_dst() {
        let a = [1u8, 2, 3, 4];
        let mut b1 = [0u8; 2];
        let mut b2: [u8; 0] = [];
        let mut b3 = [0u8; 2];
        let len = scatter_gather_copy(
            0,
            4,
            Slice::new(&[a.as_slice()]),
            Slice::new_mut(&mut [b1.as_mut_slice(), b2.as_mut_slice(), b3.as_mut_slice()]), // inner slice b2 has length 0
        );
        assert_eq!(len, 4);
        assert_eq!(b1, [1, 2]);
        assert_eq!(b2, []); // Zero length slice should be cleanly skipped
        assert_eq!(b3, [3, 4]);
    }
}
