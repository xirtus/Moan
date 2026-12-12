// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `tables/TwoToTheXProvider.h` (Copyright 2019-2026 Paul Walker and
//! the Surge Synth Team, GPL-3.0-or-later).
#[allow(unused_imports)]
use crate::util::*;

#[derive(Clone, Debug)]
pub struct TwoToTheXProvider {
    pub is_init: bool,
    /// `providerRange` entries upstream, plus one guard entry (2^(range + intBase)) so the
    /// clamped top input `x - intBase == providerRange` (an out-of-bounds read upstream) gives
    /// the mathematically right value instead of a panic.
    pub base_value: [f32; Self::PROVIDER_RANGE as usize + 1],
    pub table_two_to_the: [f32; Self::N_INTERP],
}

impl Default for TwoToTheXProvider {
    fn default() -> Self {
        Self {
            is_init: false,
            base_value: [0.0; Self::PROVIDER_RANGE as usize + 1],
            table_two_to_the: [0.0; Self::N_INTERP],
        }
    }
}

impl TwoToTheXProvider {
    pub const INT_BASE: i32 = -15;
    pub const PROVIDER_RANGE: i32 = 32;
    pub const N_INTERP: usize = 1001;

    /// Constructs and runs [`init`](Self::init).
    pub fn new() -> Self {
        let mut r = Self::default();
        r.init();
        r
    }

    pub fn init(&mut self) {
        if self.is_init {
            return;
        }
        for i in 0..=Self::PROVIDER_RANGE {
            self.base_value[i as usize] = F64Ext::powi(2.0, i + Self::INT_BASE) as f32;
        }
        for i in 0..Self::N_INTERP {
            let frac = i as f64 * 1.0 / (Self::N_INTERP - 1) as f64;
            self.table_two_to_the[i] = F64Ext::powf(2.0, frac) as f32;
        }
        self.is_init = true;
    }

    pub fn two_to_the(&self, x: f32) -> f32 {
        let mut xb = x - Self::INT_BASE as f32;
        let hi = Self::PROVIDER_RANGE as f32 * 1.0;
        xb = if xb < 0.0 {
            0.0
        } else if hi < xb {
            hi
        } else {
            xb
        };
        let e = xb as i16;
        let a = xb - e as f32;

        let pow2pos = a * (Self::N_INTERP - 1) as f32;
        let pow2idx = pow2pos as i32;
        let pow2frac = pow2pos - pow2idx as f32;
        let i = pow2idx as usize;
        let pow2v =
            (1.0 - pow2frac) * self.table_two_to_the[i] + pow2frac * self.table_two_to_the[i + 1];

        self.base_value[e as usize] * pow2v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_exp2() {
        let p = TwoToTheXProvider::new();
        let mut x = -14.9f32;
        while x < 16.9 {
            let r = 2.0f64.powf(x as f64);
            assert!(((p.two_to_the(x) as f64 - r) / r).abs() < 1e-5, "{x}");
            x += 0.137;
        }
        assert_eq!(p.two_to_the(100.0), 131072.0);
    }
}
