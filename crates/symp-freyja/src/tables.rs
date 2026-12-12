// SPDX-License-Identifier: GPL-3.0-or-later
//! Band-limited wavetables, ported from Odin 2's `WavetableContainer`.
//!
//! Each of the 160 waves has 33 sub-tables, one per minor third from A0 (27.5 Hz). A sub-table
//! holds only the harmonics that stay below Nyquist for notes up to its seed frequency. Odin
//! ships these precomputed for 44.1 kHz; here they are rebuilt for the host rate from the
//! Fourier coefficients in `data/wt_coeffs.bin`, which reproduces Odin's tables exactly at
//! 44.1 kHz.

use alloc::vec;
use alloc::vec::Vec;

pub const WT_LEN: usize = 512;
pub const SUBTABLES: usize = 33;
pub const NUM_WAVETABLES: usize = 160;
pub const NUM_HARMONICS: usize = 256;
/// 3 wavedraw + 3 chipdraw + 3 specdraw tables follow the 160 fixed waves.
pub const NUM_DRAW_TABLES: usize = 9;
pub const WAVEDRAW_STEPS: usize = 193;
pub const CHIPDRAW_STEPS: usize = 32;
pub const SPECDRAW_STEPS: usize = 49;

const COEFFS: &[u8] = include_bytes!("../data/wt_coeffs.bin");

pub type Table = [f32; WT_LEN];

fn coeff(table: usize, kind: usize, h: usize) -> f32 {
    let i = ((table * 2 + kind) * NUM_HARMONICS + h) * 4;
    f32::from_le_bytes([COEFFS[i], COEFFS[i + 1], COEFFS[i + 2], COEFFS[i + 3]])
}

/// How many harmonics (exclusive upper bound, as in Odin's loop) a sub-table may hold.
fn harmonic_limit(sr: f32, sub: usize, cap: usize) -> usize {
    let mut seed = 27.5f64;
    for _ in 0..sub {
        seed *= 1.189_207_115_0;
    }
    let n = ((sr as f64 * 0.5 / seed) - 1.0) as i64;
    n.clamp(0, cap as i64) as usize
}

struct Trig {
    sin: Vec<f32>,
    cos: Vec<f32>,
}

impl Trig {
    fn new() -> Self {
        let mut sin = vec![0.0; WT_LEN];
        let mut cos = vec![0.0; WT_LEN];
        for i in 0..WT_LEN {
            let a = core::f64::consts::TAU * i as f64 / WT_LEN as f64;
            sin[i] = libm::sin(a) as f32;
            cos[i] = libm::cos(a) as f32;
        }
        Trig { sin, cos }
    }
}

/// Fill `out` (SUBTABLES tables) from sine/cosine coefficients, adding harmonics from the
/// highest sub-table down so each harmonic is summed once.
fn synth_subtables(out: &mut [Table], sin_c: &[f32], cos_c: &[f32], sr: f32, cap: usize, trig: &Trig) {
    let mut acc = [0.0f64; WT_LEN];
    let mut have = 1usize; // harmonics 1..have already summed
    for sub in (0..SUBTABLES).rev() {
        let n = harmonic_limit(sr, sub, cap);
        while have < n {
            let (s, c) = (sin_c[have] as f64, cos_c[have] as f64);
            if s != 0.0 || c != 0.0 {
                for (pos, a) in acc.iter_mut().enumerate() {
                    let idx = (pos * have) % WT_LEN;
                    *a += s * trig.sin[idx] as f64 + c * trig.cos[idx] as f64;
                }
            }
            have += 1;
        }
        for (o, a) in out[sub].iter_mut().zip(acc.iter()) {
            *o = *a as f32;
        }
    }
}

fn normalize(tables: &mut [Table]) {
    let max = tables
        .iter()
        .flat_map(|t| t.iter())
        .fold(0.0f32, |m, v| m.max(v.abs()));
    if max > 1e-5 {
        let k = 1.0 / max;
        tables.iter_mut().for_each(|t| t.iter_mut().for_each(|v| *v *= k));
    }
}

/// The 160 fixed waves at one sample rate. Shared read-only between voices and instances.
pub struct WtBank {
    pub sample_rate: f32,
    tables: Vec<Table>, // NUM_WAVETABLES * SUBTABLES
}

impl WtBank {
    pub fn new(sample_rate: f32) -> Self {
        let trig = Trig::new();
        let mut tables = vec![[0.0f32; WT_LEN]; NUM_WAVETABLES * SUBTABLES];
        let mut s = [0.0f32; NUM_HARMONICS];
        let mut c = [0.0f32; NUM_HARMONICS];
        for wt in 0..NUM_WAVETABLES {
            for h in 0..NUM_HARMONICS {
                s[h] = coeff(wt, 0, h);
                c[h] = coeff(wt, 1, h);
            }
            let out = &mut tables[wt * SUBTABLES..(wt + 1) * SUBTABLES];
            synth_subtables(out, &s, &c, sample_rate, NUM_HARMONICS, &trig);
        }
        WtBank { sample_rate, tables }
    }

    #[inline]
    pub fn get(&self, wt: usize, sub: usize) -> &Table {
        &self.tables[wt * SUBTABLES + sub]
    }
}

/// The per-instance drawn waves (wavedraw, chipdraw, specdraw; one per oscillator slot).
pub struct DrawTables {
    pub sample_rate: f32,
    tables: Vec<Table>, // NUM_DRAW_TABLES * SUBTABLES
    trig: Trig,
}

fn const_seg_sin(a: f32, b: f32, h: f32, k: usize) -> f32 {
    if k == 0 {
        return 0.0;
    }
    let k = k as f32;
    h / k * (libm::cosf(a * k) - libm::cosf(b * k))
}
fn const_seg_cos(a: f32, b: f32, h: f32, k: usize) -> f32 {
    if k == 0 {
        return (b - a) * h;
    }
    let k = k as f32;
    h / k * (libm::sinf(b * k) - libm::sinf(a * k))
}
fn lin_seg_sin(a: f32, b: f32, fa: f32, fb: f32, k: usize) -> f32 {
    let m = (fb - fa) / (b - a);
    let c = fa - m * a;
    if k == 0 {
        return m / 2.0 * b * b + c * b - m / 2.0 * a * a - c * a;
    }
    let k = k as f32;
    (m * (libm::sinf(b * k) - libm::sinf(a * k)) + k * (a * m + c) * libm::cosf(a * k)
        - k * (b * m + c) * libm::cosf(b * k))
        / k
        / k
}
fn lin_seg_cos(a: f32, b: f32, fa: f32, fb: f32, k: usize) -> f32 {
    if k == 0 {
        return 0.0;
    }
    let m = (fb - fa) / (b - a);
    let c = fa - m * a;
    let k = k as f32;
    (-k * (a * m + c) * libm::sinf(a * k) - m * libm::cosf(a * k) + k * (b * m + c) * libm::sinf(b * k)
        + m * libm::cosf(b * k))
        / k
        / k
}

impl DrawTables {
    pub fn new(sample_rate: f32) -> Self {
        DrawTables {
            sample_rate,
            tables: vec![[0.0f32; WT_LEN]; NUM_DRAW_TABLES * SUBTABLES],
            trig: Trig::new(),
        }
    }

    #[inline]
    pub fn get(&self, draw: usize, sub: usize) -> &Table {
        &self.tables[draw * SUBTABLES + sub]
    }

    fn write(&mut self, draw: usize, s: &[f32], c: &[f32], cap: usize) {
        let sr = self.sample_rate;
        let mut tmp = vec![[0.0f32; WT_LEN]; SUBTABLES];
        synth_subtables(&mut tmp, s, c, sr, cap, &self.trig);
        normalize(&mut tmp);
        self.tables[draw * SUBTABLES..(draw + 1) * SUBTABLES].copy_from_slice(&tmp);
    }

    /// Odin `createWavedrawTable` for slot 0..3.
    pub fn set_wavedraw(&mut self, slot: usize, values: &[f32; WAVEDRAW_STEPS], const_sections: bool) {
        let w = core::f32::consts::TAU / WAVEDRAW_STEPS as f32;
        let mut s = [0.0f32; NUM_HARMONICS];
        let mut c = [0.0f32; NUM_HARMONICS];
        for k in 1..NUM_HARMONICS {
            for seg in 0..WAVEDRAW_STEPS {
                let (a, b) = (seg as f32 * w, (seg + 1) as f32 * w);
                if const_sections {
                    s[k] += const_seg_sin(a, b, values[seg], k);
                    c[k] += const_seg_cos(a, b, values[seg], k);
                } else {
                    let end = if seg == WAVEDRAW_STEPS - 1 { values[0] } else { values[seg + 1] };
                    s[k] += lin_seg_sin(a, b, values[seg], end, k);
                    c[k] += lin_seg_cos(a, b, values[seg], end, k);
                }
            }
        }
        self.write(slot, &s, &c, NUM_HARMONICS);
    }

    /// Odin `createChipdrawTable` for slot 0..3.
    pub fn set_chipdraw(&mut self, slot: usize, values: &[f32; CHIPDRAW_STEPS]) {
        let w = core::f32::consts::TAU / CHIPDRAW_STEPS as f32;
        let mut s = [0.0f32; NUM_HARMONICS];
        let mut c = [0.0f32; NUM_HARMONICS];
        for k in 1..NUM_HARMONICS {
            for seg in 0..CHIPDRAW_STEPS {
                let (a, b) = (seg as f32 * w, (seg + 1) as f32 * w);
                s[k] += const_seg_sin(a, b, values[seg], k);
                c[k] += const_seg_cos(a, b, values[seg], k);
            }
        }
        self.write(3 + slot, &s, &c, NUM_HARMONICS);
    }

    /// Odin `createSpecdrawTable` for slot 0..3: harmonic k gets values[k-1] / sqrt(k).
    pub fn set_specdraw(&mut self, slot: usize, values: &[f32; SPECDRAW_STEPS]) {
        let mut s = [0.0f32; NUM_HARMONICS];
        let c = [0.0f32; NUM_HARMONICS];
        for k in 1..=SPECDRAW_STEPS {
            s[k] = values[k - 1] / libm::sqrtf(k as f32);
        }
        self.write(6 + slot, &s, &c, SPECDRAW_STEPS + 1);
    }
}

/// Read access to every table an oscillator may select: 0..160 fixed, 160..169 drawn.
#[derive(Clone, Copy)]
pub struct Tables<'a> {
    pub bank: &'a WtBank,
    pub draw: &'a DrawTables,
}

impl<'a> Tables<'a> {
    #[inline]
    pub fn get(&self, wt: usize, sub: usize) -> &'a Table {
        if wt < NUM_WAVETABLES {
            self.bank.get(wt, sub)
        } else {
            self.draw.get((wt - NUM_WAVETABLES).min(NUM_DRAW_TABLES - 1), sub)
        }
    }
}

/// Odin's sub-table lookup: first table whose seed frequency is above `freq`.
pub fn subtable_for(freq: f32) -> usize {
    let mut seed = 27.5f32;
    let f = freq.abs();
    for t in 0..SUBTABLES {
        if f < seed {
            return t;
        }
        seed *= 1.189_207;
    }
    SUBTABLES - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saw_matches_odin_shape() {
        let bank = WtBank::new(44_100.0);
        let saw = bank.get(5, 0);
        // Odin's "Saw" (WT_NR 5) is a rising-phase sine series: positive in the first half.
        assert!(saw[128] > 0.3 && saw[384] < -0.3);
        let peak = saw.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.9 && peak <= 1.01, "peak {peak}");
    }

    #[test]
    fn high_subtables_are_band_limited() {
        let bank = WtBank::new(48_000.0);
        let t = bank.get(5, 32);
        // Only the fundamental survives: the table is (close to) a pure sine.
        let mut err = 0.0f32;
        let amp = t[128];
        for (i, v) in t.iter().enumerate() {
            let s = libm::sinf(core::f32::consts::TAU * i as f32 / WT_LEN as f32) * amp;
            err = err.max((v - s).abs());
        }
        assert!(err < 1e-3, "err {err}");
    }

    #[test]
    fn subtable_lookup() {
        assert_eq!(subtable_for(20.0), 0);
        assert_eq!(subtable_for(100.0), 8);
        assert_eq!(subtable_for(30_000.0), SUBTABLES - 1);
    }
}
