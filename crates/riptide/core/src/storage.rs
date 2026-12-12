// SPDX-License-Identifier: GPL-3.0-or-later
//! Engine-wide shared state and lookup tables: a Rust port of the DSP-relevant parts of Surge XT
//! `SurgeStorage` (Surge XT, GPL-3.0-or-later, (c) Surge Synth Team / Vember Audio).
//!
//! Tuning is fixed to 12-TET (Surge's default); the `*_ignoring_tuning` and tuned variants
//! therefore coincide, but both names are kept so ported code reads like the original.

use crate::bb::rng::SurgeRng;
use crate::bb::sinc::SurgeSincTables;
use crate::consts::*;
#[allow(unused_imports)]
use crate::util::*;
use alloc::boxed::Box;
use alloc::vec::Vec;

pub use crate::wavetable::Wavetable;

#[inline]
fn finite_or_zero(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

pub struct Storage {
    pub samplerate: f32,
    pub samplerate_inv: f32,
    pub dsamplerate: f64,
    pub dsamplerate_inv: f64,
    pub dsamplerate_os: f64,
    pub dsamplerate_os_inv: f64,
    /// Host tempo in BPM and the derived sync ratios (Surge `temposyncratio = tempo / 120`).
    pub tempo: f64,
    pub temposyncratio: f32,
    pub temposyncratio_inv: f32,
    /// Song position in beats (quarter notes).
    pub songpos: f64,
    pub is_playing: bool,
    pub nyquist_pitch: f32,
    pub vu_falloff: f32,

    pub table_db: [f32; TUNING_TABLE_SIZE],
    pub table_pitch: [f32; TUNING_TABLE_SIZE],
    pub table_pitch_inv: [f32; TUNING_TABLE_SIZE],
    pub table_note_omega: [[f32; TUNING_TABLE_SIZE]; 2],
    pub table_envrate_linear: [f32; TUNING_TABLE_SIZE],
    pub table_envrate_lpf: [f32; TUNING_TABLE_SIZE],
    pub table_glide_exp: [f32; TUNING_TABLE_SIZE],
    pub table_glide_log: [f32; TUNING_TABLE_SIZE],
    pub table_two_to_the: [f32; 1001],
    pub table_two_to_the_minus: [f32; 1001],

    pub sinc: Box<SurgeSincTables>,
    pub rng: SurgeRng,

    /// The Window oscillator's window shapes (Surge `WindowWT`, from `windows.wt`).
    pub window_wt: Wavetable,
    /// Live audio input (stereo, non-oversampled) for Audio Input oscillator / effect and the
    /// Vocoder's modulator. Fill each block from the host sidechain; zeros if none.
    pub audio_in: [[f32; BLOCK_SIZE]; 2],
    /// The other scene's output (for Audio Input "scene B into A" routing).
    pub audio_otherscene: [[f32; BLOCK_SIZE_OS]; 2],
    pub mpe_enabled: bool,
    pub active_voice_count: i32,
}

impl Storage {
    pub fn new(samplerate: f32) -> Box<Self> {
        let mut s = Box::new(Storage {
            samplerate: 48000.0,
            samplerate_inv: 1.0 / 48000.0,
            dsamplerate: 48000.0,
            dsamplerate_inv: 1.0 / 48000.0,
            dsamplerate_os: 96000.0,
            dsamplerate_os_inv: 1.0 / 96000.0,
            tempo: 120.0,
            temposyncratio: 1.0,
            temposyncratio_inv: 1.0,
            songpos: 0.0,
            is_playing: false,
            nyquist_pitch: 0.0,
            vu_falloff: 0.0,
            table_db: [0.0; TUNING_TABLE_SIZE],
            table_pitch: [0.0; TUNING_TABLE_SIZE],
            table_pitch_inv: [0.0; TUNING_TABLE_SIZE],
            table_note_omega: [[0.0; TUNING_TABLE_SIZE]; 2],
            table_envrate_linear: [0.0; TUNING_TABLE_SIZE],
            table_envrate_lpf: [0.0; TUNING_TABLE_SIZE],
            table_glide_exp: [0.0; TUNING_TABLE_SIZE],
            table_glide_log: [0.0; TUNING_TABLE_SIZE],
            table_two_to_the: [0.0; 1001],
            table_two_to_the_minus: [0.0; 1001],
            sinc: SurgeSincTables::new_boxed(),
            rng: SurgeRng::new(0x5EED_1234),
            window_wt: Wavetable::default(),
            audio_in: [[0.0; BLOCK_SIZE]; 2],
            audio_otherscene: [[0.0; BLOCK_SIZE_OS]; 2],
            mpe_enabled: false,
            active_voice_count: 0,
        });
        s.set_samplerate(samplerate);
        s
    }

    /// Surge `SurgeStorage::setSamplerate` + `init_tables`.
    pub fn set_samplerate(&mut self, sr: f32) {
        self.samplerate = sr;
        self.samplerate_inv = 1.0 / sr;
        self.dsamplerate = sr as f64;
        self.dsamplerate_inv = 1.0 / sr as f64;
        self.dsamplerate_os = sr as f64 * OSC_OVERSAMPLING as f64;
        self.dsamplerate_os_inv = 1.0 / self.dsamplerate_os;
        self.init_tables();
    }

    pub fn set_tempo(&mut self, bpm: f64) {
        self.tempo = bpm.max(1.0);
        self.temposyncratio = (self.tempo / 120.0) as f32;
        self.temposyncratio_inv = 1.0 / self.temposyncratio;
    }

    fn init_tables(&mut self) {
        let db60 = 10f32.powf(0.05 * -60.0);
        let _512th = 1.0f32 / 512.0;
        for i in 0..TUNING_TABLE_SIZE {
            self.table_db[i] = 10f32.powf(0.05 * (i as f32 - 384.0));
            self.table_pitch[i] = 2f32.powf((i as f32 - 256.0) * (1.0 / 12.0));
            self.table_pitch_inv[i] = 1.0 / self.table_pitch[i];
            let w = 2.0 * core::f64::consts::PI * (0.5f64).min(440.0 * self.table_pitch[i] as f64 * self.dsamplerate_os_inv);
            self.table_note_omega[0][i] = w.sin() as f32;
            self.table_note_omega[1][i] = w.cos() as f32;
            let k = self.dsamplerate_os * 2f64.powf((i as f64 - 256.0) / 16.0) / BLOCK_SIZE_OS as f64;
            self.table_envrate_linear[i] = (1.0 / k) as f32;
            self.table_envrate_lpf[i] = (1.0 - ((db60 as f64).ln() / k).exp()) as f32;
            self.table_glide_log[i] =
                ((1.0 + (i as f32 * _512th * 10.0)) as f64).log2() as f32 / (1.0f64 + 10.0).log2() as f32;
            self.table_glide_exp[511 - i] = 1.0 - self.table_glide_log[i];
        }
        for i in 0..1001 {
            let twelths = i as f64 / 12.0 / 1000.0;
            self.table_two_to_the[i] = 2f64.powf(twelths) as f32;
            self.table_two_to_the_minus[i] = 2f64.powf(-twelths) as f32;
        }
        self.nyquist_pitch = (12.0
            * ((0.75 * core::f64::consts::PI) / (self.dsamplerate_os_inv * 2.0 * core::f64::consts::PI * 440.0)).ln()
            / 2f64.ln()) as f32;
        self.vu_falloff = (-2.0 * core::f32::consts::PI * (60.0 * self.samplerate_inv)).exp();
    }

    // ---- pitch ------------------------------------------------------------------------------

    pub fn note_to_pitch_ignoring_tuning(&self, x: f32) -> f32 {
        let x = limit_range(finite_or_zero(x) + 256.0, 1.0e-4, TUNING_TABLE_SIZE as f32 - 1.0e-4);
        let e = x as i32 as usize;
        let a = x - e as f32;
        let pow2pos = a * 1000.0;
        let pow2idx = pow2pos as usize;
        let pow2frac = pow2pos - pow2idx as f32;
        let pow2v = (1.0 - pow2frac) * self.table_two_to_the[pow2idx] + pow2frac * self.table_two_to_the[(pow2idx + 1).min(1000)];
        self.table_pitch[e] * pow2v
    }
    pub fn note_to_pitch_inv_ignoring_tuning(&self, x: f32) -> f32 {
        let x = limit_range(finite_or_zero(x) + 256.0, 0.0, TUNING_TABLE_SIZE as f32 - 1.0e-4);
        let e = x as i32 as usize;
        let a = x - e as f32;
        let pow2pos = a * 1000.0;
        let pow2idx = pow2pos as usize;
        let pow2frac = pow2pos - pow2idx as f32;
        let pow2v = (1.0 - pow2frac) * self.table_two_to_the_minus[pow2idx]
            + pow2frac * self.table_two_to_the_minus[(pow2idx + 1).min(1000)];
        self.table_pitch_inv[e] * pow2v
    }
    #[inline]
    pub fn note_to_pitch(&self, x: f32) -> f32 {
        self.note_to_pitch_ignoring_tuning(x)
    }
    #[inline]
    pub fn note_to_pitch_inv(&self, x: f32) -> f32 {
        self.note_to_pitch_inv_ignoring_tuning(x)
    }
    /// Surge `note_to_pitch_tuningctr`: pitch relative to tuning centre (12-TET: same).
    #[inline]
    pub fn note_to_pitch_tuningctr(&self, x: f32) -> f32 {
        self.note_to_pitch_ignoring_tuning(x)
    }
    #[inline]
    pub fn note_to_pitch_inv_tuningctr(&self, x: f32) -> f32 {
        self.note_to_pitch_inv_ignoring_tuning(x)
    }
    /// Returns (sin, cos) of the per-OS-sample angular frequency for note `x`.
    pub fn note_to_omega(&self, x: f32) -> (f32, f32) {
        let x = limit_range(finite_or_zero(x) + 256.0, 0.0, TUNING_TABLE_SIZE as f32 - 1.0e-4);
        let e = x as usize;
        let a = x - e as f32;
        let n = (e + 1) & 0x1ff;
        (
            (1.0 - a) * self.table_note_omega[0][e] + a * self.table_note_omega[0][n],
            (1.0 - a) * self.table_note_omega[1][e] + a * self.table_note_omega[1][n],
        )
    }
    #[inline]
    pub fn note_to_omega_ignoring_tuning(&self, x: f32) -> (f32, f32) {
        self.note_to_omega(x)
    }

    // ---- levels & rates ---------------------------------------------------------------------

    pub fn db_to_linear(&self, x: f32) -> f32 {
        let x = finite_or_zero(x) + 384.0;
        let e = x as i32;
        let a = x - e as f32;
        (1.0 - a) * self.table_db[(e & 0x1ff) as usize] + a * self.table_db[((e + 1) & 0x1ff) as usize]
    }
    pub fn envelope_rate_lpf(&self, x: f32) -> f32 {
        let x = finite_or_zero(x) * 16.0 + 256.0;
        let e = x as i32;
        let a = x - e as f32;
        (1.0 - a) * self.table_envrate_lpf[(e & 0x1ff) as usize] + a * self.table_envrate_lpf[((e + 1) & 0x1ff) as usize]
    }
    pub fn envelope_rate_linear(&self, x: f32) -> f32 {
        let x = finite_or_zero(x) * 16.0 + 256.0;
        let e = x as i32;
        let a = x - e as f32;
        (1.0 - a) * self.table_envrate_linear[(e & 0x1ff) as usize]
            + a * self.table_envrate_linear[((e + 1) & 0x1ff) as usize]
    }
    pub fn envelope_rate_linear_nowrap(&self, x: f32) -> f32 {
        let x = finite_or_zero(x) * 16.0 + 256.0;
        let e = (x as i32).clamp(0, 0x1ff - 1);
        let a = x - e as f32;
        (1.0 - a) * self.table_envrate_linear[(e & 0x1ff) as usize]
            + a * self.table_envrate_linear[((e + 1) & 0x1ff) as usize]
    }
    pub fn glide_exp(&self, x: f32) -> f32 {
        let x = x * 511.0;
        let e = x as i32;
        let a = x - e as f32;
        (1.0 - a) * self.table_glide_exp[(e & 0x1ff) as usize] + a * self.table_glide_exp[((e + 1) & 0x1ff) as usize]
    }
    pub fn glide_log(&self, x: f32) -> f32 {
        let x = x * 511.0;
        let e = x as i32;
        let a = x - e as f32;
        (1.0 - a) * self.table_glide_log[(e & 0x1ff) as usize] + a * self.table_glide_log[((e + 1) & 0x1ff) as usize]
    }

    // ---- waveshaper tables (sst-waveshapers globalWaveshaperTables) -------------------------

    /// Surge `lookup_waveshape`.
    pub fn lookup_waveshape(&self, entry: i32, x: f32) -> f32 {
        let x = x * 32.0 + 512.0;
        let e = x as i32;
        let a = x - e as f32;
        if e > 0x3fd {
            return 1.0;
        }
        if e < 1 {
            return -1.0;
        }
        let t = crate::ws_tables::table(entry);
        (1.0 - a) * t[(e & 0x3ff) as usize] + a * t[((e + 1) & 0x3ff) as usize]
    }
    /// Surge `lookup_waveshape_warp`.
    pub fn lookup_waveshape_warp(&self, entry: i32, x: f32) -> f32 {
        let x = x * 256.0 + 512.0;
        let e = x as i32;
        let a = x - e as f32;
        let t = crate::ws_tables::table(entry);
        (1.0 - a) * t[(e & 0x3ff) as usize] + a * t[((e + 1) & 0x3ff) as usize]
    }

    // ---- random -----------------------------------------------------------------------------

    /// Uniform in [0,1). (Surge `rand_01`)
    #[inline]
    pub fn rand_01(&self) -> f32 {
        self.rng.unif01()
    }
    /// Uniform in [-1,1). (Surge `rand_pm1`)
    #[inline]
    pub fn rand_pm1(&self) -> f32 {
        self.rng.unifpm1()
    }
    #[inline]
    pub fn rand_u32(&self) -> u32 {
        self.rng.next_u32()
    }
    /// Surge `rand()` (0..RAND_MAX=2^31-1).
    #[inline]
    pub fn rand(&self) -> i32 {
        (self.rng.next_u32() >> 1) as i32
    }
}

/// Convenience: a vector of owned wavetables (factory library), indexed by id.
pub type WavetableLibrary = Vec<Wavetable>;
