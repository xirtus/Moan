// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `tables/DbToLinearProvider.h` (Copyright 2019-2026 Paul Walker and
//! the Surge Synth Team, GPL-3.0-or-later).
#[allow(unused_imports)]
use crate::util::*;

#[derive(Clone, Debug)]
pub struct DbToLinearProvider {
    table_db: [f32; Self::N_POINTS],
}

impl Default for DbToLinearProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl DbToLinearProvider {
    pub const N_POINTS: usize = 512;

    /// Constructs and runs [`init`](Self::init).
    pub fn new() -> Self {
        const { assert!(Self::N_POINTS & (Self::N_POINTS - 1) == 0) };
        let mut r = Self {
            table_db: [0.0; Self::N_POINTS],
        };
        r.init();
        r
    }

    pub fn init(&mut self) {
        for i in 0..Self::N_POINTS {
            self.table_db[i] = 10.0f32.powf(0.05 * (i as f32 - 384.0));
        }
    }

    pub fn db_to_linear(&self, mut db: f32) -> f32 {
        db += 384.0;
        let e = db as i32;
        let a = db - e as f32;
        let m = (Self::N_POINTS - 1) as i32;
        (1.0 - a) * self.table_db[(e & m) as usize] + a * self.table_db[((e + 1) & m) as usize]
    }

    pub fn table(&self) -> &[f32; Self::N_POINTS] {
        &self.table_db
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_formula() {
        let p = DbToLinearProvider::new();
        for i in 0..DbToLinearProvider::N_POINTS {
            let f = 10.0f64.powf(0.05 * (i as f64 - 384.0));
            assert!(((p.table()[i] as f64 - f) / f).abs() < 1e-5, "{i}");
        }
        for db in [-60.0f32, -6.0, 0.0, 3.5, 12.0] {
            let f = 10.0f32.powf(db / 20.0);
            assert!(((p.db_to_linear(db) - f) / f).abs() < 2e-3, "{db}");
        }
    }
}
