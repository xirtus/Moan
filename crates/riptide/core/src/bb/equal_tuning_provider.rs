// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `tables/EqualTuningProvider.h` (Copyright 2019-2026 Paul Walker and
//! the Surge Synth Team, GPL-3.0-or-later).
#[allow(unused_imports)]
use crate::util::*;
use alloc::boxed::Box;

pub const TUNING_TABLE_SIZE: usize = 512;

#[derive(Clone, Debug)]
pub struct EqualTuningProvider {
    pub table_pitch: [f32; TUNING_TABLE_SIZE],
    pub table_pitch_inv: [f32; TUNING_TABLE_SIZE],
    /// Declared (and left zeroed) upstream too.
    pub table_note_omega: [[f32; TUNING_TABLE_SIZE]; 2],
    /// 2^0 -> 2^+/-1/12th. See comment in note_to_pitch
    pub table_two_to_the: [f32; 1001],
    pub table_two_to_the_minus: [f32; 1001],
    pub initialized: bool,
}

impl Default for EqualTuningProvider {
    fn default() -> Self {
        Self {
            table_pitch: [0.0; TUNING_TABLE_SIZE],
            table_pitch_inv: [0.0; TUNING_TABLE_SIZE],
            table_note_omega: [[0.0; TUNING_TABLE_SIZE]; 2],
            table_two_to_the: [0.0; 1001],
            table_two_to_the_minus: [0.0; 1001],
            initialized: false,
        }
    }
}

impl EqualTuningProvider {
    pub const TUNING_TABLE_SIZE: usize = TUNING_TABLE_SIZE;

    /// Heap-allocated and initialised (the struct is ~16 KB).
    pub fn new_boxed() -> Box<Self> {
        let mut r = Box::<Self>::default();
        r.init();
        r
    }

    pub fn init(&mut self) {
        if self.initialized {
            return;
        }
        for i in 0..TUNING_TABLE_SIZE {
            self.table_pitch[i] = 2.0f32.powf((i as f32 - 256.0) * (1.0 / 12.0));
            self.table_pitch_inv[i] = 1.0 / self.table_pitch[i];
        }
        for i in 0..1001 {
            let twelths = i as f64 * 1.0 / 12.0 / 1000.0;
            self.table_two_to_the[i] = F64Ext::powf(2.0, twelths) as f32;
            self.table_two_to_the_minus[i] = F64Ext::powf(2.0, -twelths) as f32;
        }
        self.initialized = true;
    }

    /// note is float offset from note 69 / A440;
    /// return is 2^(note / 12), namely frequency / 440.0
    pub fn note_to_pitch(&self, note: f32) -> f32 {
        let lo = 1.0e-4f32;
        let hi = TUNING_TABLE_SIZE as f32 - 1.0e-4f32;
        let v = note + 256.0;
        let x = if v < lo {
            lo
        } else if hi < v {
            hi
        } else {
            v
        };
        let e = x as i16;
        let a = x - e as f32;

        let pow2pos = a * 1000.0;
        let pow2idx = pow2pos as i32;
        let pow2frac = pow2pos - pow2idx as f32;
        let i = pow2idx as usize;
        let pow2v =
            (1.0 - pow2frac) * self.table_two_to_the[i] + pow2frac * self.table_two_to_the[i + 1];
        self.table_pitch[e as usize] * pow2v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pitches() {
        let p = EqualTuningProvider::new_boxed();
        assert!((p.note_to_pitch(0.0) - 1.0).abs() < 1e-6);
        assert!((p.note_to_pitch(12.0) - 2.0).abs() < 1e-5);
        assert!((p.note_to_pitch(-12.0) - 0.5).abs() < 1e-6);
        let r = 2.0f32.powf(7.3 / 12.0);
        assert!((p.note_to_pitch(7.3) - r).abs() / r < 1e-4);
        // tables are 1/12 octave apart, the fine table is 1/12 octave long: the result is
        // 2^(note/12) via table_pitch[e] * 2^(a/12)
        assert!(!p.note_to_pitch(1e9).is_nan());
    }
}
