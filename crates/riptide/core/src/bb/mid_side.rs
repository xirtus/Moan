// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/MidSide.h` (Copyright 2019-2026 Paul Walker and the Surge
//! Synth Team, GPL-3.0-or-later).

pub fn encode_ms<const BLOCKSIZE: usize>(l: &[f32], r: &[f32], m: &mut [f32], s: &mut [f32]) {
    for i in 0..BLOCKSIZE {
        m[i] = 0.5 * (l[i] + r[i]);
        s[i] = 0.5 * (l[i] - r[i]);
    }
}

pub fn decode_ms<const BLOCKSIZE: usize>(m: &[f32], s: &[f32], l: &mut [f32], r: &mut [f32]) {
    for i in 0..BLOCKSIZE {
        l[i] = m[i] + s[i];
        r[i] = m[i] - s[i];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let l = [1.0f32, 0.5, -0.25, 0.0];
        let r = [0.0f32, 0.5, 0.75, -1.0];
        let (mut m, mut s, mut l2, mut r2) = ([0.0; 4], [0.0; 4], [0.0; 4], [0.0; 4]);
        encode_ms::<4>(&l, &r, &mut m, &mut s);
        decode_ms::<4>(&m, &s, &mut l2, &mut r2);
        assert_eq!(l, l2);
        assert_eq!(r, r2);
    }
}
