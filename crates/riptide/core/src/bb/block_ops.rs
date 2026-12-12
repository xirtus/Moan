// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `mechanics/block-ops.h` (Copyright 2019-2026 Paul Walker and the
//! Surge Synth Team, GPL-3.0-or-later). Namespace `mechanics`.
//!
//! C++ overloads get distinct names: `add_block` (3-arg) / `add_block_inplace`, `mul_block`
//! (block*block->dst) / `mul_block_scalar_to` / `mul_block_inplace` / `mul_block_inplace_scalar`,
//! `scale_by` / `scale_by_stereo` / `scale_by_scalar` / `scale_by_scalar_stereo`,
//! `scale_accumulate_from_to` / `scale_accumulate_from_to_stereo`.
#[allow(unused_imports)]
use crate::util::*;

#[inline]
pub fn clear_block<const BLOCKSIZE: usize>(f: &mut [f32]) {
    f[..BLOCKSIZE].fill(0.0);
}
#[inline]
pub fn set_block<const BLOCKSIZE: usize>(dst: &mut [f32], val: f32) {
    dst[..BLOCKSIZE].fill(val);
}
#[inline]
pub fn accumulate_from_to<const BLOCKSIZE: usize>(src: &[f32], dst: &mut [f32]) {
    for i in 0..BLOCKSIZE {
        dst[i] += src[i];
    }
}
#[inline]
pub fn scale_accumulate_from_to<const BLOCKSIZE: usize>(src: &[f32], scale: f32, dst: &mut [f32]) {
    for i in 0..BLOCKSIZE {
        dst[i] += src[i] * scale;
    }
}
#[inline]
pub fn scale_accumulate_from_to_stereo<const BLOCKSIZE: usize>(
    src_l: &[f32],
    src_r: &[f32],
    scale: f32,
    dst_l: &mut [f32],
    dst_r: &mut [f32],
) {
    for i in 0..BLOCKSIZE {
        dst_r[i] += src_r[i] * scale;
        dst_l[i] += src_l[i] * scale;
    }
}
#[inline]
pub fn copy_from_to<const BLOCKSIZE: usize>(src: &[f32], dst: &mut [f32]) {
    dst[..BLOCKSIZE].copy_from_slice(&src[..BLOCKSIZE]);
}
#[inline]
pub fn add_block<const BLOCKSIZE: usize>(src1: &[f32], src2: &[f32], dst: &mut [f32]) {
    for i in 0..BLOCKSIZE {
        dst[i] = src1[i] + src2[i];
    }
}
#[inline]
pub fn add_block_inplace<const BLOCKSIZE: usize>(srcdst: &mut [f32], src2: &[f32]) {
    for i in 0..BLOCKSIZE {
        srcdst[i] = srcdst[i] + src2[i];
    }
}
#[inline]
pub fn mul_block<const BLOCKSIZE: usize>(src1: &[f32], src2: &[f32], dst: &mut [f32]) {
    for i in 0..BLOCKSIZE {
        dst[i] = src1[i] * src2[i];
    }
}
#[inline]
pub fn mul_block_scalar_to<const BLOCKSIZE: usize>(src1: &[f32], scalar: f32, dst: &mut [f32]) {
    for i in 0..BLOCKSIZE {
        dst[i] = src1[i] * scalar;
    }
}
#[inline]
pub fn mul_block_inplace<const BLOCKSIZE: usize>(src_dst: &mut [f32], by: &[f32]) {
    for i in 0..BLOCKSIZE {
        src_dst[i] = src_dst[i] * by[i];
    }
}
#[inline]
pub fn mul_block_inplace_scalar<const BLOCKSIZE: usize>(src_dst: &mut [f32], by: f32) {
    for i in 0..BLOCKSIZE {
        src_dst[i] = src_dst[i] * by;
    }
}
#[inline]
pub fn scale_by<const BLOCKSIZE: usize>(scale: &[f32], target: &mut [f32]) {
    for i in 0..BLOCKSIZE {
        target[i] *= scale[i];
    }
}
#[inline]
pub fn scale_by_stereo<const BLOCKSIZE: usize>(
    scale: &[f32],
    target_l: &mut [f32],
    target_r: &mut [f32],
) {
    for i in 0..BLOCKSIZE {
        target_l[i] *= scale[i];
        target_r[i] *= scale[i];
    }
}
#[inline]
pub fn scale_by_scalar<const BLOCKSIZE: usize>(scale: f32, target: &mut [f32]) {
    for i in 0..BLOCKSIZE {
        target[i] *= scale;
    }
}
#[inline]
pub fn scale_by_scalar_stereo<const BLOCKSIZE: usize>(
    scale: f32,
    target_l: &mut [f32],
    target_r: &mut [f32],
) {
    for i in 0..BLOCKSIZE {
        target_l[i] *= scale;
        target_r[i] *= scale;
    }
}

/// `std::max(a, b)`: `(a < b) ? b : a`.
#[inline]
fn std_max(a: f32, b: f32) -> f32 {
    if a < b {
        b
    } else {
        a
    }
}

#[inline]
pub fn block_abs_max<const BLOCKSIZE: usize>(d: &[f32]) -> f32 {
    // Note there used to be a SIMD version of this before hash fc9ab6258c93e which was slower
    // with modern compilers
    let mut r = 0.0f32;
    for i in 0..BLOCKSIZE {
        r = std_max(r, d[i].abs());
    }
    r
}
#[inline]
pub fn block_max<const BLOCKSIZE: usize>(d: &[f32]) -> f32 {
    let mut r = 0.0f32;
    for i in 0..BLOCKSIZE {
        r = std_max(r, d[i]);
    }
    r
}
#[inline]
pub fn block_abs_avg<const BLOCKSIZE: usize>(d: &[f32]) -> f32 {
    let mut r = 0.0f32;
    for i in 0..BLOCKSIZE {
        r += d[i].abs();
    }
    r /= BLOCKSIZE as f32;
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ops() {
        let mut a = [1.0f32, -2.0, 3.0, -4.0];
        let b = [1.0f32; 4];
        let mut c = [0.0f32; 4];
        add_block::<4>(&a, &b, &mut c);
        assert_eq!(c, [2.0, -1.0, 4.0, -3.0]);
        assert_eq!(block_abs_max::<4>(&a), 4.0);
        assert_eq!(block_max::<4>(&a), 3.0);
        assert_eq!(block_abs_avg::<4>(&a), 2.5);
        scale_by_scalar::<4>(2.0, &mut a);
        assert_eq!(a[3], -8.0);
        scale_accumulate_from_to::<4>(&b, 0.5, &mut c);
        assert_eq!(c[0], 2.5);
        clear_block::<4>(&mut c);
        assert_eq!(c, [0.0; 4]);
    }
}
