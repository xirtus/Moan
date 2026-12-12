// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `tables/SimpleSineProvider.h` (Copyright 2019-2026 Paul Walker and
//! the Surge Synth Team, GPL-3.0-or-later).
#[allow(unused_imports)]
use crate::util::*;
use alloc::boxed::Box;

#[derive(Clone, Debug)]
pub struct SimpleSineProvider {
    pub table: [f32; Self::TABLE_SIZE],
}

impl SimpleSineProvider {
    pub const TABLE_SIZE: usize = 8192;

    /// Heap-allocated (32 KB) and filled.
    pub fn new_boxed() -> Box<Self> {
        let mut r = Box::new(Self {
            table: [0.0; Self::TABLE_SIZE],
        });
        for i in 0..Self::TABLE_SIZE {
            r.table[i] =
                F64Ext::sin(2.0 * core::f64::consts::PI * i as f64 / Self::TABLE_SIZE as f64)
                    as f32;
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sine() {
        let s = SimpleSineProvider::new_boxed();
        assert_eq!(s.table[0], 0.0);
        assert!((s.table[2048] - 1.0).abs() < 1e-7);
        assert!((s.table[6144] + 1.0).abs() < 1e-7);
    }
}
