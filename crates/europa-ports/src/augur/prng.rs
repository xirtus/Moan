// SPDX-License-Identifier: GPL-3.0-or-later
/// Aria's private xoroshiro128+ (`prng.hpp`, WTFPL).
#[derive(Clone, Copy, Default)]
pub(crate) struct Prng {
    s: [u64; 2],
}

/// x86-64 GCC float -> uint64 conversion (cvttss2si with the 2^63 split).
fn f32_to_u64(x: f32) -> u64 {
    const P63: f32 = 9.223_372e18;
    if x.is_nan() || x >= 1.844_674_4e19 || x < -9.223_372e18 {
        return 0x8000_0000_0000_0000;
    }
    if x < P63 {
        x as i64 as u64
    } else {
        ((x - P63) as i64 as u64) ^ 0x8000_0000_0000_0000
    }
}

impl Prng {
    fn next(&mut self) -> u64 {
        let s0 = self.s[0];
        let mut s1 = self.s[1];
        let r = s0.wrapping_add(s1);
        s1 ^= s0;
        self.s[0] = s0.rotate_left(24) ^ s1 ^ (s1 << 16);
        self.s[1] = s1.rotate_left(37);
        r
    }
    pub(crate) fn init(&mut self, seed1: f32, seed2: f32) {
        self.s[0] = f32_to_u64(seed1 * 572376460694501u64 as f32);
        self.s[1] = f32_to_u64(seed2 * 645624357248923u64 as f32);
        for _ in 0..50 {
            self.next();
        }
    }
    pub(crate) fn uniform(&mut self) -> f32 {
        for _ in 0..50 {
            self.next();
        }
        ((self.next() >> 40) as f64 / 16777216.0) as f32
    }
}

