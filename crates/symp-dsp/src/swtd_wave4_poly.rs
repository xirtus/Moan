//! Project SYMP — Wave 4 Polyphonic & Hybrid Synthesizer Architectures (`swtd_wave4_poly.rs`).
//!
//! Clean-room zero-dependency, zero-allocation, zero-trademark Rust DSP engines
//! implementing `symp_model::SympInstrument`:
//! 1.  `SympBassline55Engine` ("org.symp.ba55",       "SYMP Bassline-55", "Analog Mono")
//! 2.  `SympMatriarch4Engine` ("org.symp.matratze",   "SYMP Matra-4", "Analog Poly")
//! 3.  `SympLabyrinthEngine`  ("org.symp.holzweg",    "SYMP Labyrinthine",   "Generative")
//! 4.  `SympRev16Engine`      ("org.symp.reeves",     "SYMP Reeves-16",      "Analog Poly")
//! 5.  `SympTake5Engine`      ("org.symp.f1ve",       "SYMP Fivefold",      "Analog Poly")
//! 6.  `SympPeak3Engine`      ("org.symp.pipapo",     "SYMP Pinnacle-3",      "Hybrid Poly")
//! 7.  `SympEvolver4Engine`   ("org.symp.holymoly",   "SYMP Evolve-4",   "Hybrid Poly")
//! 8.  `SympTrigon6Engine`    ("org.symp.treegone",   "SYMP Tritone-6",    "Analog Poly")
//! 9.  `SympArtemisEngine`    ("org.symp.hartermist", "SYMP Artemis Mist",     "Analog Poly")
//! 10. `SympDominoEngine`     ("org.symp.herrin",     "SYMP Domino",      "Hybrid Poly")
//!
//! Hard real-time & numerical invariants:
//! - Zero external crate dependencies beyond `symp-model` and internal `symp-dsp` primitives.
//! - Strict 0 heap allocations in `process()`, `set_param()`, `load_preset()`, `set_sample_rate()`, and `reset()`.
//! - Sample-rate-invariant envelopes, filters, and delay taps across 44.1 kHz, 48 kHz, and 96 kHz.
//! - Bit-deterministic (`DetRng`), finite, bounded stereo output (`peak <= 1.0`).

#[allow(unused_imports)]
use crate::no_std_math::{F64Ext, FloatExt};
use alloc::boxed::Box;

use core::f32::consts::{PI, TAU};

use symp_model::{
    midi_note_to_hz, ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument,
};

use crate::primitives::{Adaa1Tanh, CytomicSvf, PlateReverb, SrDcBlocker, SvfMode};
use crate::rng::DetRng;
use crate::smoother::Smoother;
use crate::space::soft_limit;

const CHORUS_BUF_LEN: usize = 2048;
const CHORUS_BUF_MASK: usize = CHORUS_BUF_LEN - 1;
const DELAY_BUF_LEN: usize = 16384;
const DELAY_BUF_MASK: usize = DELAY_BUF_LEN - 1;
const COMB_BUF_LEN: usize = 2048;
const COMB_BUF_MASK: usize = COMB_BUF_LEN - 1;

// ============================================================================
// Shared Zero-Allocation DSP Building Blocks
// ============================================================================

#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let u = t / dt;
        u + u - u * u - 1.0
    } else if t > 1.0 - dt {
        let u = (t - 1.0) / dt;
        u * u + u + u + 1.0
    } else {
        0.0
    }
}

#[inline]
fn fast_tanh_pade(x: f32) -> f32 {
    if x > 3.0 {
        1.0
    } else if x < -3.0 {
        -1.0
    } else {
        let x2 = x * x;
        x * (27.0 + x2) / (27.0 + 9.0 * x2)
    }
}

#[inline]
fn semitones_ratio(semi: f32) -> f32 {
    2.0_f32.powf(semi * (1.0 / 12.0))
}

#[inline]
fn cents_ratio(cents: f32) -> f32 {
    2.0_f32.powf(cents * (1.0 / 1200.0))
}

#[inline]
fn exp_coeff(time_s: f32, sr: f32) -> f32 {
    let samples = (time_s.max(0.0005) * sr).max(1.0);
    1.0 - (-1.0 / samples).exp()
}

/// Band-limited PolyBLEP multi-waveform oscillator with continuous morph & wavefold helpers.
#[derive(Debug, Clone, Copy)]
struct BlepOsc {
    phase: f32,
    tri_int: f32,
}

impl BlepOsc {
    const fn new() -> Self {
        Self {
            phase: 0.0,
            tri_int: 0.0,
        }
    }

    fn reset(&mut self, phase: f32) {
        self.phase = phase.rem_euclid(1.0);
        self.tri_int = 0.0;
    }

    #[inline]
    fn advance(&mut self, freq_hz: f32, sr: f32) -> (f32, f32, bool) {
        let dt = (freq_hz / sr).clamp(1e-6, 0.46);
        let p = self.phase;
        self.phase += dt;
        let wrapped = self.phase >= 1.0;
        if wrapped {
            self.phase -= self.phase.floor();
        }
        (p, dt, wrapped)
    }

    #[inline]
    fn eval_saw(p: f32, dt: f32) -> f32 {
        let mut y = 2.0 * p - 1.0;
        y -= poly_blep(p, dt);
        y
    }

    #[inline]
    fn eval_pulse(p: f32, dt: f32, pw: f32) -> f32 {
        let w = pw.clamp(0.08, 0.92);
        let mut y = if p < w { 1.0 } else { -1.0 };
        y += poly_blep(p, dt);
        let p2 = (p - w).rem_euclid(1.0);
        y -= poly_blep(p2, dt);
        y
    }

    #[inline]
    fn eval_tri(&mut self, p: f32, dt: f32) -> f32 {
        let sq = Self::eval_pulse(p, dt, 0.5);
        self.tri_int = (self.tri_int * 0.996 + dt * 4.0 * sq).clamp(-1.2, 1.2);
        self.tri_int
    }

    #[inline]
    fn eval_sine(p: f32) -> f32 {
        (p * TAU).sin()
    }

    /// Waveform selector: 0 = Saw, 1 = Pulse(pw), 2 = Triangle, 3 = Sine.
    #[inline]
    fn next_wave(&mut self, freq_hz: f32, sr: f32, wave: u8, pw: f32) -> f32 {
        let (p, dt, _) = self.advance(freq_hz, sr);
        match wave {
            0 => Self::eval_saw(p, dt),
            1 => Self::eval_pulse(p, dt, pw),
            2 => self.eval_tri(p, dt),
            _ => Self::eval_sine(p),
        }
    }

    /// Continuous shape morph: 0.0 = Tri -> 0.5 = Saw -> 1.0 = Pulse(0.35).
    #[inline]
    fn next_morph(&mut self, freq_hz: f32, sr: f32, shape: f32) -> f32 {
        let (p, dt, _) = self.advance(freq_hz, sr);
        let s = shape.clamp(0.0, 1.0);
        let tri = self.eval_tri(p, dt);
        let saw = Self::eval_saw(p, dt);
        if s < 0.5 {
            let t = s * 2.0;
            tri * (1.0 - t) + saw * t
        } else {
            let t = (s - 0.5) * 2.0;
            let pul = Self::eval_pulse(p, dt, 0.5 - 0.25 * t);
            saw * (1.0 - t) + pul * t
        }
    }

    /// Harmonic/Wavetable hybrid morph: 0.0 = VA Saw/Pulse, 1.0 = Chebyshev/formant bank.
    #[inline]
    fn next_hybrid_wt(&mut self, freq_hz: f32, sr: f32, wt: f32) -> f32 {
        let (p, dt, _) = self.advance(freq_hz, sr);
        let w = wt.clamp(0.0, 1.0);
        let saw = Self::eval_saw(p, dt);
        let phase = p * TAU;
        let h1 = phase.sin();
        let h2 = (2.0 * phase).sin();
        let h3 = (3.0 * phase).sin();
        let h5 = (5.0 * phase).sin();
        let wt_sig =
            (h1 * 0.52 + h2 * 0.30 * w + h3 * 0.24 * (1.0 - w) + h5 * 0.22 * w).clamp(-1.0, 1.0);
        saw * (1.0 - w) + wt_sig * w
    }
}

/// Sample-rate-invariant exponential ADSR envelope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnvStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone, Copy)]
struct Adsr {
    stage: EnvStage,
    value: f32,
}

impl Adsr {
    const fn new() -> Self {
        Self {
            stage: EnvStage::Idle,
            value: 0.0,
        }
    }

    fn reset(&mut self) {
        self.stage = EnvStage::Idle;
        self.value = 0.0;
    }

    fn gate_on(&mut self) {
        self.stage = EnvStage::Attack;
    }

    fn gate_off(&mut self) {
        if self.stage != EnvStage::Idle {
            self.stage = EnvStage::Release;
        }
    }

    #[inline]
    fn is_active(&self) -> bool {
        self.stage != EnvStage::Idle
    }

    #[inline]
    fn next(&mut self, attack_s: f32, decay_s: f32, sustain: f32, release_s: f32, sr: f32) -> f32 {
        let sus = sustain.clamp(0.0, 1.0);
        match self.stage {
            EnvStage::Idle => {
                self.value = 0.0;
            }
            EnvStage::Attack => {
                let c = exp_coeff(attack_s.max(0.001) * 0.35, sr);
                self.value += c * (1.15 - self.value);
                if self.value >= 1.0 {
                    self.value = 1.0;
                    self.stage = EnvStage::Decay;
                }
            }
            EnvStage::Decay => {
                let c = exp_coeff(decay_s.max(0.004) * 0.35, sr);
                self.value += c * (sus - self.value);
                if (self.value - sus).abs() < 1e-4 {
                    self.value = sus;
                    self.stage = EnvStage::Sustain;
                }
            }
            EnvStage::Sustain => {
                let c = exp_coeff(0.015, sr);
                self.value += c * (sus - self.value);
            }
            EnvStage::Release => {
                let c = exp_coeff(release_s.max(0.004) * 0.35, sr);
                self.value += c * (0.0 - self.value);
                if self.value < 1e-5 {
                    self.value = 0.0;
                    self.stage = EnvStage::Idle;
                }
            }
        }
        self.value
    }
}

/// 4-pole saturating transistor / diode ladder filter (supports 12 dB, 18 dB, 24 dB LP).
#[derive(Debug, Clone, Copy)]
struct LadderFilter {
    s: [f32; 4],
}

impl LadderFilter {
    const fn new() -> Self {
        Self { s: [0.0; 4] }
    }

    fn clear(&mut self) {
        self.s = [0.0; 4];
    }

    /// `poles`: 0 = 12 dB (2-pole), 1 = 18 dB (3-pole), 2 = 24 dB (4-pole).
    #[inline]
    fn process(&mut self, x: f32, cutoff_hz: f32, res: f32, poles: u8, drive: f32, sr: f32) -> f32 {
        let fc = cutoff_hz.clamp(24.0, sr * 0.42);
        let g = (PI * fc / sr).tan().min(3.5);
        let g1 = g / (1.0 + g);
        let k = match poles {
            0 => res.clamp(0.0, 0.96) * 2.2,
            1 => res.clamp(0.0, 0.96) * 3.15,
            _ => res.clamp(0.0, 0.96) * 3.75,
        };
        let drv = 1.0 + drive.clamp(0.0, 1.0) * 2.6;
        let fb_tap = match poles {
            0 => self.s[1],
            1 => self.s[2],
            _ => self.s[3],
        };
        let u = fast_tanh_pade(x * drv - k * fast_tanh_pade(fb_tap * 1.15));

        let v0 = (u - self.s[0]) * g1;
        let y0 = v0 + self.s[0];
        self.s[0] = fast_tanh_pade((y0 + v0).clamp(-4.0, 4.0));

        let v1 = (y0 - self.s[1]) * g1;
        let y1 = v1 + self.s[1];
        self.s[1] = fast_tanh_pade((y1 + v1).clamp(-4.0, 4.0));

        let v2 = (y1 - self.s[2]) * g1;
        let y2 = v2 + self.s[2];
        self.s[2] = fast_tanh_pade((y2 + v2).clamp(-4.0, 4.0));

        let v3 = (y2 - self.s[3]) * g1;
        let y3 = v3 + self.s[3];
        self.s[3] = fast_tanh_pade((y3 + v3).clamp(-4.0, 4.0));

        let raw = match poles {
            0 => y1,
            1 => y2,
            _ => y3,
        };
        raw * (1.0 + 0.35 * res.clamp(0.0, 1.0))
    }
}

/// Zero-allocation stereo ensemble chorus with quadrature LFO.
#[derive(Clone)]
struct StereoChorus {
    buf_l: [f32; CHORUS_BUF_LEN],
    buf_r: [f32; CHORUS_BUF_LEN],
    idx: usize,
    lfo_phase: f32,
    sr: f32,
}

impl StereoChorus {
    fn new(sr: f32) -> Self {
        Self {
            buf_l: [0.0; CHORUS_BUF_LEN],
            buf_r: [0.0; CHORUS_BUF_LEN],
            idx: 0,
            lfo_phase: 0.0,
            sr: sr.max(8000.0),
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    fn clear(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.idx = 0;
        self.lfo_phase = 0.0;
    }

    #[inline]
    fn read_linear(buf: &[f32; CHORUS_BUF_LEN], idx: usize, delay_samps: f32) -> f32 {
        let d = delay_samps.clamp(1.0, (CHORUS_BUF_LEN - 4) as f32);
        let fl = d.floor();
        let i0 = idx.wrapping_sub(fl as usize) & CHORUS_BUF_MASK;
        let i1 = idx.wrapping_sub(fl as usize + 1) & CHORUS_BUF_MASK;
        let frac = d - fl;
        buf[i0] + frac * (buf[i1] - buf[i0])
    }

    #[inline]
    fn process(
        &mut self,
        in_l: f32,
        in_r: f32,
        rate_hz: f32,
        depth_ms: f32,
        mix: f32,
    ) -> (f32, f32) {
        if mix < 0.001 {
            return (in_l, in_r);
        }
        self.buf_l[self.idx] = in_l;
        self.buf_r[self.idx] = in_r;

        self.lfo_phase += rate_hz.clamp(0.05, 8.0) / self.sr;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= 1.0;
        }
        let s1 = (self.lfo_phase * TAU).sin();
        let s2 = ((self.lfo_phase + 0.25) * TAU).sin();
        let s3 = ((self.lfo_phase + 0.62) * TAU).sin();

        let ms_to_samps = 0.001 * self.sr;
        let d_l = (9.5 + depth_ms * s1) * ms_to_samps;
        let d_r = (11.2 + depth_ms * s2) * ms_to_samps;
        let d_c = (7.4 + depth_ms * 0.7 * s3) * ms_to_samps;

        let wl = 0.68 * Self::read_linear(&self.buf_l, self.idx, d_l)
            + 0.32 * Self::read_linear(&self.buf_r, self.idx, d_c);
        let wr = 0.68 * Self::read_linear(&self.buf_r, self.idx, d_r)
            + 0.32 * Self::read_linear(&self.buf_l, self.idx, d_c);

        self.idx = (self.idx + 1) & CHORUS_BUF_MASK;
        let m = mix.clamp(0.0, 1.0);
        (
            in_l * (1.0 - 0.45 * m) + wl * m,
            in_r * (1.0 - 0.45 * m) + wr * m,
        )
    }
}

/// Zero-allocation stereo BBD / tape / ping-pong delay with HF damping.
#[derive(Clone)]
struct StereoDelay {
    buf_l: [f32; DELAY_BUF_LEN],
    buf_r: [f32; DELAY_BUF_LEN],
    idx: usize,
    lp_l: f32,
    lp_r: f32,
    sr: f32,
}

impl StereoDelay {
    fn new(sr: f32) -> Self {
        Self {
            buf_l: [0.0; DELAY_BUF_LEN],
            buf_r: [0.0; DELAY_BUF_LEN],
            idx: 0,
            lp_l: 0.0,
            lp_r: 0.0,
            sr: sr.max(8000.0),
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    fn clear(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.idx = 0;
        self.lp_l = 0.0;
        self.lp_r = 0.0;
    }

    #[inline]
    fn process(
        &mut self,
        in_l: f32,
        in_r: f32,
        time_ms: f32,
        feedback: f32,
        damp_hz: f32,
        mix: f32,
    ) -> (f32, f32) {
        if mix < 0.001 {
            return (in_l, in_r);
        }
        let max_samps = (DELAY_BUF_LEN - 8) as f32;
        let d_l = (time_ms.clamp(20.0, 320.0) * 0.001 * self.sr).clamp(16.0, max_samps);
        let d_r = (d_l * 0.75).clamp(16.0, max_samps);

        let il = self.idx.wrapping_sub(d_l as usize) & DELAY_BUF_MASK;
        let ir = self.idx.wrapping_sub(d_r as usize) & DELAY_BUF_MASK;
        let tap_l = self.buf_l[il];
        let tap_r = self.buf_r[ir];

        let damp_a = (-TAU * damp_hz.clamp(800.0, 9000.0) / self.sr)
            .exp()
            .clamp(0.05, 0.96);
        self.lp_l = (1.0 - damp_a) * tap_l + damp_a * self.lp_l;
        self.lp_r = (1.0 - damp_a) * tap_r + damp_a * self.lp_r;

        let fb = feedback.clamp(0.0, 0.84);
        self.buf_l[self.idx] = fast_tanh_pade((in_l + fb * self.lp_r).clamp(-3.0, 3.0));
        self.buf_r[self.idx] = fast_tanh_pade((in_r + fb * self.lp_l).clamp(-3.0, 3.0));
        self.idx = (self.idx + 1) & DELAY_BUF_MASK;

        let m = mix.clamp(0.0, 1.0);
        (in_l + tap_l * m * 0.65, in_r + tap_r * m * 0.65)
    }
}

/// Deterministic polyphonic voice allocator helper (steals oldest idle or oldest active voice).
#[inline]
fn pick_voice_slot<T, FActive, FAge>(voices: &[T], is_active: FActive, age: FAge) -> usize
where
    FActive: Fn(&T) -> bool,
    FAge: Fn(&T) -> u64,
{
    for (i, v) in voices.iter().enumerate() {
        if !is_active(v) {
            return i;
        }
    }
    let mut best = 0usize;
    let mut oldest = u64::MAX;
    for (i, v) in voices.iter().enumerate() {
        let a = age(v);
        if a < oldest {
            oldest = a;
            best = i;
        }
    }
    best
}

#[inline]
fn stereo_pan_gains(voice_idx: usize, total_voices: usize, spread: f32) -> (f32, f32) {
    let denom = (total_voices.max(2) - 1) as f32;
    let norm = ((voice_idx as f32) / denom) * 2.0 - 1.0;
    let p = (norm * spread.clamp(0.0, 1.0)).clamp(-1.0, 1.0);
    let angle = (p + 1.0) * 0.25 * PI;
    (angle.cos(), angle.sin())
}

// ============================================================================
// Engine 1: SympBassline55Engine ("org.symp.ba55" — "SYMP Bassline-55")
// ============================================================================

pub const BASSLINE55_PARAM_COUNT: usize = 17;
pub const BASSLINE55_PRESET_COUNT: usize = 4;

static BASSLINE55_PARAM_SPECS: [ParamSpec; BASSLINE55_PARAM_COUNT] = [
    ParamSpec::new(0, "Wave", "Osc", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(1, "PW / Shape", "Osc", 0.1, 0.9, 0.48, "", false),
    ParamSpec::new(2, "Sub Level", "Osc", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(3, "FM Amount", "Osc", 0.0, 1.0, 0.18, "", false),
    ParamSpec::new(4, "Detune", "Osc", 0.0, 40.0, 6.0, "ct", false),
    ParamSpec::new(5, "Glide", "Osc", 0.001, 0.35, 0.015, "s", false),
    ParamSpec::new(6, "Filter Mode", "Filter", 0.0, 2.0, 1.0, "", true),
    ParamSpec::new(7, "Cutoff", "Filter", 30.0, 14000.0, 780.0, "Hz", false),
    ParamSpec::new(8, "Resonance", "Filter", 0.0, 0.96, 0.58, "", false),
    ParamSpec::new(9, "Drive", "Filter", 0.0, 1.0, 0.42, "", false),
    ParamSpec::new(10, "Env Mod", "Filter", -1.0, 1.0, 0.68, "", false),
    ParamSpec::new(11, "Amp Attack", "Env", 0.001, 1.0, 0.002, "s", false),
    ParamSpec::new(12, "Amp Decay", "Env", 0.02, 2.5, 0.28, "s", false),
    ParamSpec::new(13, "Amp Sustain", "Env", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(14, "BBD Time", "FX", 20.0, 320.0, 165.0, "ms", false),
    ParamSpec::new(15, "BBD Mix", "FX", 0.0, 1.0, 0.22, "", false),
    ParamSpec::new(16, "Master Gain", "Out", 0.0, 1.0, 0.80, "", false),
];

#[derive(Clone, Copy)]
struct Bassline55Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; BASSLINE55_PARAM_COUNT],
}

static BASSLINE55_PRESETS: [Bassline55Preset; BASSLINE55_PRESET_COUNT] = [
    Bassline55Preset {
        name: "Acid Sub 55",
        category: "Bass",
        vals: [
            0.0, 0.48, 0.48, 0.14, 6.0, 0.015, 1.0, 620.0, 0.68, 0.48, 0.76, 0.002, 0.26, 0.30,
            165.0, 0.18, 0.82,
        ],
    },
    Bassline55Preset {
        name: "FM Growl Bass",
        category: "Bass",
        vals: [
            1.0, 0.32, 0.55, 0.64, 12.0, 0.022, 0.0, 920.0, 0.45, 0.62, 0.65, 0.003, 0.34, 0.45,
            140.0, 0.14, 0.80,
        ],
    },
    Bassline55Preset {
        name: "Reso Zap Mono",
        category: "Lead",
        vals: [
            3.0, 0.24, 0.35, 0.30, 8.0, 0.045, 2.0, 1100.0, 0.82, 0.52, 0.85, 0.001, 0.22, 0.15,
            210.0, 0.32, 0.78,
        ],
    },
    Bassline55Preset {
        name: "Deep Dub 55",
        category: "Bass",
        vals: [
            2.0, 0.50, 0.72, 0.08, 4.0, 0.030, 0.0, 380.0, 0.36, 0.28, 0.52, 0.005, 0.42, 0.40,
            240.0, 0.36, 0.82,
        ],
    },
];

/// Acid / FM mono bassline synthesizer.
#[derive(Clone)]
pub struct SympBassline55Engine {
    sr: f32,
    params: [f32; BASSLINE55_PARAM_COUNT],
    smooth: [Smoother; BASSLINE55_PARAM_COUNT],
    note: u8,
    velocity: f32,
    gate_count: u8,
    curr_hz: f32,
    target_hz: f32,
    vco1: BlepOsc,
    vco2: BlepOsc,
    sub_osc: BlepOsc,
    amp_env: Adsr,
    mod_env: Adsr,
    ladder: LadderFilter,
    svf: CytomicSvf,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    delay: Box<StereoDelay>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympBassline55Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; BASSLINE55_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); BASSLINE55_PARAM_COUNT];
        for i in 0..BASSLINE55_PARAM_COUNT {
            params[i] = BASSLINE55_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            note: 36,
            velocity: 0.0,
            gate_count: 0,
            curr_hz: midi_note_to_hz(36.0),
            target_hz: midi_note_to_hz(36.0),
            vco1: BlepOsc::new(),
            vco2: BlepOsc::new(),
            sub_osc: BlepOsc::new(),
            amp_env: Adsr::new(),
            mod_env: Adsr::new(),
            ladder: LadderFilter::new(),
            svf: CytomicSvf::new(),
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            delay: Box::new(StereoDelay::new(sr)),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
        };
        engine.load_preset(0);
        engine
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        self.note = note;
        self.target_hz = midi_note_to_hz(f32::from(note));
        if self.gate_count == 0 {
            self.curr_hz = self.target_hz;
            self.vco1.reset(0.0);
            self.vco2.reset(0.25);
            self.sub_osc.reset(0.0);
        }
        self.gate_count = self.gate_count.saturating_add(1);
        self.velocity = velocity.clamp(0.1, 1.0);
        self.amp_env.gate_on();
        self.mod_env.gate_on();
    }

    fn note_off(&mut self, _note: u8) {
        if self.gate_count > 0 {
            self.gate_count -= 1;
        }
        if self.gate_count == 0 {
            self.amp_env.gate_off();
            self.mod_env.gate_off();
        }
    }
}

impl SympInstrument for SympBassline55Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.ba55"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Bassline-55"
    }

    fn category(&self) -> &'static str {
        "Analog Mono"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &BASSLINE55_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < BASSLINE55_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < BASSLINE55_PARAM_COUNT {
            let v = BASSLINE55_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        BASSLINE55_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(BASSLINE55_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: BASSLINE55_PRESETS[idx].name,
            category: BASSLINE55_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(BASSLINE55_PRESET_COUNT - 1);
        let vals = BASSLINE55_PRESETS[idx].vals;
        for i in 0..BASSLINE55_PARAM_COUNT {
            let v = BASSLINE55_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(8.0, self.sr);
        }
        self.delay.set_sample_rate(self.sr);
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }

    fn reset(&mut self) {
        self.gate_count = 0;
        self.velocity = 0.0;
        self.vco1.reset(0.0);
        self.vco2.reset(0.25);
        self.sub_osc.reset(0.0);
        self.amp_env.reset();
        self.mod_env.reset();
        self.ladder.clear();
        self.svf.clear();
        self.pitch_bend_semi = 0.0;
        self.mod_wheel = 0.0;
        self.delay.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..BASSLINE55_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } => self.note_on(note, velocity),
                    SympEventKind::NoteOff { note } => self.note_off(note),
                    SympEventKind::PitchBend { semitones } => self.pitch_bend_semi = semitones,
                    SympEventKind::ControlChange { cc: 1, value } => {
                        self.mod_wheel = value.clamp(0.0, 1.0)
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let wave = self.params[0].round() as u8;
            let pw = self.smooth[1].next();
            let sub_lvl = self.smooth[2].next();
            let fm_amt = self.smooth[3].next();
            let detune_ct = self.smooth[4].next();
            let glide_s = self.smooth[5].next();
            let filt_mode = self.params[6].round() as u8;
            let base_cut = self.smooth[7].next();
            let res = self.smooth[8].next();
            let drive = self.smooth[9].next();
            let env_mod = self.smooth[10].next();
            let atk = self.smooth[11].next();
            let dec = self.smooth[12].next();
            let sus = self.smooth[13].next();
            let del_ms = self.smooth[14].next();
            let del_mix = self.smooth[15].next();
            let master = self.smooth[16].next();

            let glide_c = exp_coeff(glide_s, self.sr);
            self.curr_hz += glide_c * (self.target_hz - self.curr_hz);

            let mut mono = 0.0f32;
            if self.amp_env.is_active() {
                let amp = self
                    .amp_env
                    .next(atk, dec, sus, (dec * 0.45).max(0.015), self.sr);
                let menv = self
                    .mod_env
                    .next(0.001, (dec * 0.8).max(0.02), 0.05, 0.04, self.sr);

                let f_base = self.curr_hz * semitones_ratio(self.pitch_bend_semi);
                let sub = self.sub_osc.next_wave(f_base * 0.5, self.sr, 1, 0.5);
                let fm_hz = f_base * (1.0 + fm_amt * 2.2 * sub * (0.4 + 0.6 * menv));

                let o1 = match wave {
                    3 => {
                        0.6 * self.vco1.next_wave(fm_hz, self.sr, 0, pw)
                            + 0.5
                                * self.vco2.next_wave(
                                    fm_hz * cents_ratio(detune_ct),
                                    self.sr,
                                    1,
                                    pw,
                                )
                    }
                    _ => {
                        0.72 * self.vco1.next_wave(fm_hz, self.sr, wave, pw)
                            + 0.35
                                * self.vco2.next_wave(
                                    fm_hz * cents_ratio(detune_ct),
                                    self.sr,
                                    wave,
                                    pw,
                                )
                    }
                };
                let raw = o1 + sub_lvl * 0.65 * sub;

                let accent = 0.7 + 0.6 * self.velocity;
                let cut = (base_cut
                    * 2.0_f32.powf((env_mod * 4.5 * menv + self.mod_wheel * 2.0) * accent))
                .clamp(30.0, self.sr * 0.42);

                let filtered = match filt_mode {
                    0 => self.ladder.process(raw, cut, res, 2, drive, self.sr),
                    1 => self.ladder.process(raw, cut, res, 1, drive, self.sr),
                    _ => {
                        let drv = fast_tanh_pade(raw * (1.0 + drive * 2.5));
                        self.svf
                            .process(drv, cut, 0.5 + res * 7.5, SvfMode::Bp12, self.sr)
                    }
                };

                mono = filtered * amp * self.velocity * 0.75;
            }

            let (dl, dr) = self
                .delay
                .process(mono, mono, del_ms, 0.38, 2800.0, del_mix);
            let l = soft_limit(self.dc_l.process(self.sat_l.process(dl * master * 1.1)));
            let r = soft_limit(self.dc_r.process(self.sat_r.process(dr * master * 1.1)));
            out_l[s] = if l.is_finite() { l } else { 0.0 };
            out_r[s] = if r.is_finite() { r } else { 0.0 };
        }
    }
}

// ============================================================================
// Engine 2: SympMatriarch4Engine ("org.symp.matratze" — "SYMP Matra-4")
// ============================================================================

const MATRIARCH_VOICES: usize = 4;
pub const MATRIARCH4_PARAM_COUNT: usize = 22;
pub const MATRIARCH4_PRESET_COUNT: usize = 4;

static MATRIARCH4_PARAM_SPECS: [ParamSpec; MATRIARCH4_PARAM_COUNT] = [
    ParamSpec::new(0, "Wide Detune", "Osc", 0.0, 1.0, 0.0, "", true),
    ParamSpec::new(1, "VCO Wave", "Osc", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(2, "VCO Detune", "Osc", 0.0, 50.0, 12.0, "ct", false),
    ParamSpec::new(3, "Sub Level", "Osc", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(4, "Filter Routing", "Filter", 0.0, 2.0, 2.0, "", true),
    ParamSpec::new(5, "Cutoff A", "Filter", 40.0, 16000.0, 2200.0, "Hz", false),
    ParamSpec::new(6, "Cutoff B", "Filter", 40.0, 16000.0, 3400.0, "Hz", false),
    ParamSpec::new(7, "Resonance", "Filter", 0.0, 0.94, 0.32, "", false),
    ParamSpec::new(8, "Filter Env Amt", "Filter", -1.0, 1.0, 0.52, "", false),
    ParamSpec::new(9, "Amp Attack", "Env", 0.001, 3.0, 0.015, "s", false),
    ParamSpec::new(10, "Amp Decay", "Env", 0.01, 4.0, 0.45, "s", false),
    ParamSpec::new(11, "Amp Sustain", "Env", 0.0, 1.0, 0.72, "", false),
    ParamSpec::new(12, "Amp Release", "Env", 0.01, 5.0, 0.55, "s", false),
    ParamSpec::new(13, "BBD Time", "FX", 20.0, 320.0, 210.0, "ms", false),
    ParamSpec::new(14, "BBD Feedback", "FX", 0.0, 0.80, 0.38, "", false),
    ParamSpec::new(15, "BBD Mix", "FX", 0.0, 1.0, 0.28, "", false),
    ParamSpec::new(16, "Reverb Mix", "FX", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(17, "Master Gain", "Out", 0.0, 1.0, 0.78, "", false),
    ParamSpec::new(18, "VCO 3 Level", "Osc", 0.0, 1.0, 0.20, "", false),
    ParamSpec::new(19, "VCO 3 Octave", "Osc", -2.0, 2.0, -1.0, " oct", true),
    ParamSpec::new(20, "VCO 4 Level", "Osc", 0.0, 1.0, 0.14, "", false),
    ParamSpec::new(21, "VCO 4 Octave", "Osc", -2.0, 2.0, 1.0, " oct", true),
];

#[derive(Clone, Copy)]
struct Matriarch4Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; MATRIARCH4_PARAM_COUNT],
}

static MATRIARCH4_PRESETS: [Matriarch4Preset; MATRIARCH4_PRESET_COUNT] = [
    Matriarch4Preset {
        name: "Four VCO Brass",
        category: "Brass",
        vals: [
            0.0, 0.0, 14.0, 0.35, 2.0, 1800.0, 2600.0, 0.28, 0.56, 0.035, 0.42, 0.74, 0.45, 195.0,
            0.32, 0.22, 0.28, 0.78, 0.20, -1.0, 0.14, 1.0,
        ],
    },
    Matriarch4Preset {
        name: "Dual Filter Pad",
        category: "Pad",
        vals: [
            0.0, 2.0, 18.0, 0.45, 1.0, 1200.0, 4200.0, 0.44, 0.38, 0.280, 0.90, 0.82, 1.35, 240.0,
            0.48, 0.38, 0.46, 0.76, 0.24, -1.0, 0.24, 0.0,
        ],
    },
    Matriarch4Preset {
        name: "BBD Pluck",
        category: "Pluck",
        vals: [
            0.0, 1.0, 8.0, 0.25, 0.0, 1600.0, 2400.0, 0.36, 0.72, 0.002, 0.28, 0.14, 0.32, 160.0,
            0.52, 0.42, 0.30, 0.80, 0.0, -1.0, 0.20, 1.0,
        ],
    },
    Matriarch4Preset {
        name: "Wide Lead",
        category: "Lead",
        vals: [
            1.0, 0.0, 22.0, 0.50, 2.0, 3200.0, 4000.0, 0.40, 0.48, 0.006, 0.32, 0.80, 0.28, 180.0,
            0.35, 0.26, 0.24, 0.78, 0.16, 0.0, 0.26, 1.0,
        ],
    },
];

#[derive(Clone, Copy)]
struct Matriarch4Voice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    vco1: BlepOsc,
    vco2: BlepOsc,
    vco3: BlepOsc,
    vco4: BlepOsc,
    sub: BlepOsc,
    amp_env: Adsr,
    mod_env: Adsr,
    filt_a: LadderFilter,
    filt_b: LadderFilter,
}

impl Matriarch4Voice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 0.0,
            age: 0,
            vco1: BlepOsc::new(),
            vco2: BlepOsc::new(),
            vco3: BlepOsc::new(),
            vco4: BlepOsc::new(),
            sub: BlepOsc::new(),
            amp_env: Adsr::new(),
            mod_env: Adsr::new(),
            filt_a: LadderFilter::new(),
            filt_b: LadderFilter::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.velocity = 0.0;
        self.vco1.reset(0.0);
        self.vco2.reset(0.3);
        self.vco3.reset(0.5);
        self.vco4.reset(0.75);
        self.sub.reset(0.0);
        self.amp_env.reset();
        self.mod_env.reset();
        self.filt_a.clear();
        self.filt_b.clear();
    }
}

/// Four-voice, four-VCO analog-style synthesizer with stereo filters, BBD delay and reverb.
#[derive(Clone)]
pub struct SympMatriarch4Engine {
    sr: f32,
    params: [f32; MATRIARCH4_PARAM_COUNT],
    smooth: [Smoother; MATRIARCH4_PARAM_COUNT],
    voices: [Matriarch4Voice; MATRIARCH_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    rng: DetRng,
    delay: Box<StereoDelay>,
    reverb: Box<PlateReverb>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympMatriarch4Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; MATRIARCH4_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); MATRIARCH4_PARAM_COUNT];
        for i in 0..MATRIARCH4_PARAM_COUNT {
            params[i] = MATRIARCH4_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [Matriarch4Voice::new(); MATRIARCH_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            rng: DetRng::new(0x4D41_5452_0000_0002),
            delay: Box::new(StereoDelay::new(sr)),
            reverb: Box::new(PlateReverb::new(sr)),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
        };
        engine.load_preset(0);
        engine
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let slot = pick_voice_slot(&self.voices, |v| v.active, |v| v.age);
        self.age_counter = self.age_counter.wrapping_add(1);
        let p_seed = (self.rng.next_bipolar() * 0.5 + 0.5) * 0.25;
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        v.vco1.reset(p_seed);
        v.vco2.reset((p_seed + 0.37).rem_euclid(1.0));
        v.vco3.reset(p_seed + 0.5);
        v.vco4.reset(p_seed + 0.75);
        v.sub.reset(0.0);
        v.filt_a.clear();
        v.filt_b.clear();
        v.amp_env.gate_on();
        v.mod_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
                v.mod_env.gate_off();
            }
        }
    }
}

impl SympInstrument for SympMatriarch4Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.matratze"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Matra-4"
    }

    fn category(&self) -> &'static str {
        "Analog Poly"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &MATRIARCH4_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < MATRIARCH4_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < MATRIARCH4_PARAM_COUNT {
            let v = MATRIARCH4_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        MATRIARCH4_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(MATRIARCH4_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: MATRIARCH4_PRESETS[idx].name,
            category: MATRIARCH4_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(MATRIARCH4_PRESET_COUNT - 1);
        let vals = MATRIARCH4_PRESETS[idx].vals;
        for i in 0..MATRIARCH4_PARAM_COUNT {
            let v = MATRIARCH4_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(8.0, self.sr);
        }
        self.delay.set_sample_rate(self.sr);
        self.reverb.set_sample_rate(self.sr);
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }

    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.age_counter = 0;
        self.pitch_bend_semi = 0.0;
        self.mod_wheel = 0.0;
        self.rng = DetRng::new(0x4D41_5452_0000_0002);
        self.delay.clear();
        self.reverb.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..MATRIARCH4_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;
        let vco3_ratio = semitones_ratio(12.0 * self.params[19]);
        let vco4_ratio = semitones_ratio(12.0 * self.params[21]);

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } => self.note_on(note, velocity),
                    SympEventKind::NoteOff { note } => self.note_off(note),
                    SympEventKind::PitchBend { semitones } => self.pitch_bend_semi = semitones,
                    SympEventKind::ControlChange { cc: 1, value } => {
                        self.mod_wheel = value.clamp(0.0, 1.0)
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let voice_mode = self.params[0].round() as u8;
            let wave = self.params[1].round() as u8;
            let detune = self.smooth[2].next();
            let sub_lvl = self.smooth[3].next();
            let routing = self.params[4].round() as u8;
            let cut_a = self.smooth[5].next();
            let cut_b = self.smooth[6].next();
            let res = self.smooth[7].next();
            let f_env_amt = self.smooth[8].next();
            let atk = self.smooth[9].next();
            let dec = self.smooth[10].next();
            let sus = self.smooth[11].next();
            let rel = self.smooth[12].next();
            let bbd_ms = self.smooth[13].next();
            let bbd_fb = self.smooth[14].next();
            let bbd_mix = self.smooth[15].next();
            let rev_mix = self.smooth[16].next();
            let master = self.smooth[17].next();
            let vco3_level = self.smooth[18].next();
            let vco4_level = self.smooth[20].next();

            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;

            for (vi, v) in self.voices.iter_mut().enumerate() {
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, self.sr);
                let menv = v.mod_env.next(atk * 0.5, dec, sus * 0.4, rel, self.sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let semi_off = if voice_mode == 1 {
                    (vi as f32 - 1.5) * 0.08
                } else {
                    0.0
                };
                let f0 = midi_note_to_hz(f32::from(v.note))
                    * semitones_ratio(self.pitch_bend_semi + semi_off);
                let o1 = v.vco1.next_wave(f0, self.sr, wave, 0.42);
                let o2 = v
                    .vco2
                    .next_wave(f0 * cents_ratio(detune), self.sr, wave, 0.58);
                let sub = v.sub.next_wave(f0 * 0.5, self.sr, 1, 0.5);
                let o3 = v.vco3.next_wave(f0 * vco3_ratio, self.sr, wave, 0.45);
                let o4 = v.vco4.next_wave(f0 * vco4_ratio, self.sr, wave, 0.55);
                let raw = 0.55 * o1
                    + 0.50 * o2
                    + sub_lvl * 0.45 * sub
                    + 0.5 * (vco3_level * o3 + vco4_level * o4);

                let env_mult = 2.0_f32.powf(f_env_amt * 4.0 * menv + self.mod_wheel * 1.5);
                let fc_a = (cut_a * env_mult).clamp(40.0, self.sr * 0.42);
                let fc_b = (cut_b * env_mult).clamp(40.0, self.sr * 0.42);

                let (vl, vr) = match routing {
                    0 => {
                        // Series
                        let ya = v.filt_a.process(raw, fc_a, res, 2, 0.25, self.sr);
                        let yb = v.filt_b.process(ya, fc_b, res * 0.7, 0, 0.15, self.sr);
                        (yb, yb)
                    }
                    1 => {
                        // Parallel
                        let ya = v.filt_a.process(raw, fc_a, res, 2, 0.25, self.sr);
                        let yb = v.filt_b.process(raw, fc_b, res, 0, 0.25, self.sr);
                        let y = 0.55 * (ya + yb);
                        (y, y)
                    }
                    _ => {
                        // Stereo dual filter
                        let ya = v.filt_a.process(
                            o1 + 0.65 * vco3_level * o3 + sub_lvl * 0.35 * sub,
                            fc_a,
                            res,
                            2,
                            0.25,
                            self.sr,
                        );
                        let yb = v.filt_b.process(
                            o2 + 0.65 * vco4_level * o4 + sub_lvl * 0.35 * sub,
                            fc_b,
                            res,
                            2,
                            0.25,
                            self.sr,
                        );
                        (ya, yb)
                    }
                };

                let (pl, pr) = stereo_pan_gains(vi, MATRIARCH_VOICES, 0.45);
                let g = amp * v.velocity * 0.42;
                sum_l += vl * pl * g;
                sum_r += vr * pr * g;
            }

            let (dl, dr) = self
                .delay
                .process(sum_l, sum_r, bbd_ms, bbd_fb, 2600.0, bbd_mix);
            let (wet_l, wet_r) = self.reverb.process(dl, dr, 0.62, 0.55);
            let rl = dl + (wet_l - dl) * rev_mix;
            let rr = dr + (wet_r - dr) * rev_mix;
            let l = soft_limit(self.dc_l.process(self.sat_l.process(rl * master * 1.15)));
            let r = soft_limit(self.dc_r.process(self.sat_r.process(rr * master * 1.15)));
            out_l[s] = if l.is_finite() { l } else { 0.0 };
            out_r[s] = if r.is_finite() { r } else { 0.0 };
        }
    }
}

// ============================================================================
// Engine 3: SympLabyrinthEngine ("org.symp.holzweg" — "SYMP Labyrinthine")
// ============================================================================

const LABYRINTH_VOICES: usize = 4;
pub const LABYRINTH_PARAM_COUNT: usize = 17;
pub const LABYRINTH_PRESET_COUNT: usize = 4;

static LABYRINTH_PARAM_SPECS: [ParamSpec; LABYRINTH_PARAM_COUNT] = [
    ParamSpec::new(0, "VCO1 Sine Lvl", "Osc", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(1, "VCO2 Fold Amt", "Osc", 0.0, 1.0, 0.48, "", false),
    ParamSpec::new(2, "VCO2 Ratio", "Osc", 0.5, 4.0, 1.5, "", false),
    ParamSpec::new(3, "Ring Mod Mix", "Osc", 0.0, 1.0, 0.28, "", false),
    ParamSpec::new(4, "Shift Clock", "Mod", 0.5, 24.0, 4.5, "Hz", false),
    ParamSpec::new(5, "Shift Mutate", "Mod", 0.0, 1.0, 0.25, "", false),
    ParamSpec::new(6, "Mod To Fold", "Mod", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(7, "Mod To Cutoff", "Mod", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(8, "Filter Mode", "Filter", 0.0, 2.0, 0.0, "", true),
    ParamSpec::new(9, "Cutoff", "Filter", 60.0, 16000.0, 1800.0, "Hz", false),
    ParamSpec::new(10, "Resonance", "Filter", 0.0, 0.94, 0.38, "", false),
    ParamSpec::new(11, "Amp Attack", "Env", 0.001, 2.0, 0.008, "s", false),
    ParamSpec::new(12, "Amp Decay", "Env", 0.02, 3.0, 0.45, "s", false),
    ParamSpec::new(13, "Amp Sustain", "Env", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(14, "Amp Release", "Env", 0.01, 4.0, 0.65, "s", false),
    ParamSpec::new(15, "Delay Mix", "FX", 0.0, 1.0, 0.32, "", false),
    ParamSpec::new(16, "Master Gain", "Out", 0.0, 1.0, 0.78, "", false),
];

#[derive(Clone, Copy)]
struct LabyrinthPreset {
    name: &'static str,
    category: &'static str,
    vals: [f32; LABYRINTH_PARAM_COUNT],
}

static LABYRINTH_PRESETS: [LabyrinthPreset; LABYRINTH_PRESET_COUNT] = [
    LabyrinthPreset {
        name: "Labyrinth Bell",
        category: "Keys",
        vals: [
            0.70, 0.42, 2.0, 0.35, 3.5, 0.18, 0.35, 0.42, 0.0, 2400.0, 0.32, 0.003, 0.55, 0.30,
            0.85, 0.36, 0.78,
        ],
    },
    LabyrinthPreset {
        name: "West Coast Fold",
        category: "Pluck",
        vals: [
            0.55, 0.74, 1.5, 0.22, 6.0, 0.32, 0.65, 0.60, 0.0, 1600.0, 0.44, 0.002, 0.32, 0.18,
            0.45, 0.28, 0.80,
        ],
    },
    LabyrinthPreset {
        name: "Shift Register Arp",
        category: "Generative",
        vals: [
            0.60, 0.55, 1.25, 0.45, 9.5, 0.48, 0.52, 0.78, 1.0, 1400.0, 0.55, 0.004, 0.28, 0.40,
            0.50, 0.42, 0.78,
        ],
    },
    LabyrinthPreset {
        name: "Ring Mod Drone",
        category: "Pad",
        vals: [
            0.75, 0.38, 1.414, 0.62, 1.8, 0.12, 0.40, 0.48, 0.0, 1200.0, 0.28, 0.250, 0.90, 0.82,
            1.25, 0.45, 0.76,
        ],
    },
];

#[derive(Clone, Copy)]
struct LabyrinthVoice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    vco1: BlepOsc,
    vco2: BlepOsc,
    amp_env: Adsr,
    svf: CytomicSvf,
}

impl LabyrinthVoice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 0.0,
            age: 0,
            vco1: BlepOsc::new(),
            vco2: BlepOsc::new(),
            amp_env: Adsr::new(),
            svf: CytomicSvf::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.velocity = 0.0;
        self.vco1.reset(0.0);
        self.vco2.reset(0.0);
        self.amp_env.reset();
        self.svf.clear();
    }
}

/// Parallel dual-VCO wavefolder + dual 8-step shift-register generative synthesizer.
#[derive(Clone)]
pub struct SympLabyrinthEngine {
    sr: f32,
    params: [f32; LABYRINTH_PARAM_COUNT],
    smooth: [Smoother; LABYRINTH_PARAM_COUNT],
    voices: [LabyrinthVoice; LABYRINTH_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    rng: DetRng,
    clock_phase: f32,
    reg_a: u8,
    reg_b: u8,
    mod_a_smooth: f32,
    mod_b_smooth: f32,
    delay: Box<StereoDelay>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympLabyrinthEngine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; LABYRINTH_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); LABYRINTH_PARAM_COUNT];
        for i in 0..LABYRINTH_PARAM_COUNT {
            params[i] = LABYRINTH_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [LabyrinthVoice::new(); LABYRINTH_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            rng: DetRng::new(0x4C41_4259_0000_0003),
            clock_phase: 0.0,
            reg_a: 0b1011_0101,
            reg_b: 0b0110_1011,
            mod_a_smooth: 0.5,
            mod_b_smooth: 0.5,
            delay: Box::new(StereoDelay::new(sr)),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
        };
        engine.load_preset(0);
        engine
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let slot = pick_voice_slot(&self.voices, |v| v.active, |v| v.age);
        self.age_counter = self.age_counter.wrapping_add(1);
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        v.vco1.reset(0.0);
        v.vco2.reset(0.15);
        v.svf.clear();
        v.amp_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
            }
        }
    }

    #[inline]
    fn step_shift_registers(&mut self, mutate: f32) {
        let bit_a = (self.reg_a >> 7) & 1;
        let flip_a = if (self.rng.next_bipolar() * 0.5 + 0.5) < mutate * 0.5 {
            1
        } else {
            0
        };
        self.reg_a = (self.reg_a << 1) | (bit_a ^ flip_a);

        let bit_b = (self.reg_b >> 7) & 1;
        let flip_b = if (self.rng.next_bipolar() * 0.5 + 0.5) < mutate * 0.5 {
            1
        } else {
            0
        };
        self.reg_b = (self.reg_b << 1) | (bit_b ^ flip_b);
    }
}

impl SympInstrument for SympLabyrinthEngine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.holzweg"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Labyrinthine"
    }

    fn category(&self) -> &'static str {
        "Generative"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &LABYRINTH_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < LABYRINTH_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < LABYRINTH_PARAM_COUNT {
            let v = LABYRINTH_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        LABYRINTH_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(LABYRINTH_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: LABYRINTH_PRESETS[idx].name,
            category: LABYRINTH_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(LABYRINTH_PRESET_COUNT - 1);
        let vals = LABYRINTH_PRESETS[idx].vals;
        for i in 0..LABYRINTH_PARAM_COUNT {
            let v = LABYRINTH_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(8.0, self.sr);
        }
        self.delay.set_sample_rate(self.sr);
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }

    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.age_counter = 0;
        self.pitch_bend_semi = 0.0;
        self.mod_wheel = 0.0;
        self.rng = DetRng::new(0x4C41_4259_0000_0003);
        self.clock_phase = 0.0;
        self.reg_a = 0b1011_0101;
        self.reg_b = 0b0110_1011;
        self.mod_a_smooth = 0.5;
        self.mod_b_smooth = 0.5;
        self.delay.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..LABYRINTH_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } => self.note_on(note, velocity),
                    SympEventKind::NoteOff { note } => self.note_off(note),
                    SympEventKind::PitchBend { semitones } => self.pitch_bend_semi = semitones,
                    SympEventKind::ControlChange { cc: 1, value } => {
                        self.mod_wheel = value.clamp(0.0, 1.0)
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let v1_lvl = self.smooth[0].next();
            let fold_amt = self.smooth[1].next();
            let v2_ratio = self.smooth[2].next();
            let ring_mix = self.smooth[3].next();
            let clk_hz = self.smooth[4].next();
            let mutate = self.smooth[5].next();
            let mod_fold = self.smooth[6].next();
            let mod_cut = self.smooth[7].next();
            let filt_mode = self.params[8].round() as u8;
            let base_cut = self.smooth[9].next();
            let res = self.smooth[10].next();
            let atk = self.smooth[11].next();
            let dec = self.smooth[12].next();
            let sus = self.smooth[13].next();
            let rel = self.smooth[14].next();
            let del_mix = self.smooth[15].next();
            let master = self.smooth[16].next();

            self.clock_phase += clk_hz / self.sr;
            if self.clock_phase >= 1.0 {
                self.clock_phase -= 1.0;
                self.step_shift_registers(mutate);
            }
            let target_a = (self.reg_a & 0x0F) as f32 / 15.0;
            let target_b = (self.reg_b & 0x0F) as f32 / 15.0;
            let sm_c = exp_coeff(0.008, self.sr);
            self.mod_a_smooth += sm_c * (target_a - self.mod_a_smooth);
            self.mod_b_smooth += sm_c * (target_b - self.mod_b_smooth);

            let mode = match filt_mode {
                1 => SvfMode::Bp12,
                2 => SvfMode::Hp12,
                _ => SvfMode::Lp12,
            };

            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;

            for (vi, v) in self.voices.iter_mut().enumerate() {
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, self.sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let f0 = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(self.pitch_bend_semi);
                let s1 = v.vco1.next_wave(f0, self.sr, 3, 0.5);
                let tri2 = v.vco2.next_wave(f0 * v2_ratio, self.sr, 2, 0.5);
                let fold_gain =
                    1.0 + (fold_amt + mod_fold * self.mod_a_smooth).clamp(0.0, 1.5) * 4.5;
                let s2 = (tri2 * fold_gain * PI * 0.5).sin();
                let ring = s1 * s2;
                let raw = v1_lvl * s1 + (1.0 - ring_mix * 0.5) * 0.6 * s2 + ring_mix * ring;

                let fc = (base_cut
                    * 2.0_f32
                        .powf((mod_cut * (self.mod_b_smooth - 0.3) * 3.8) + self.mod_wheel * 1.5))
                .clamp(60.0, self.sr * 0.42);
                let filt = v.svf.process(raw, fc, 0.65 + res * 8.0, mode, self.sr);

                let (pl, pr) = stereo_pan_gains(vi, LABYRINTH_VOICES, 0.55);
                let g = amp * v.velocity * 0.45;
                sum_l += filt * pl * g;
                sum_r += filt * pr * g;
            }

            let (dl, dr) = self
                .delay
                .process(sum_l, sum_r, 225.0, 0.44, 3400.0, del_mix);
            let l = soft_limit(self.dc_l.process(self.sat_l.process(dl * master * 1.1)));
            let r = soft_limit(self.dc_r.process(self.sat_r.process(dr * master * 1.1)));
            out_l[s] = if l.is_finite() { l } else { 0.0 };
            out_r[s] = if r.is_finite() { r } else { 0.0 };
        }
    }
}

// ============================================================================
// Engine 4: SympRev16Engine ("org.symp.reeves" — "SYMP Reeves-16")
// ============================================================================

const REV16_VOICES: usize = 8;
pub const REV16_PARAM_COUNT: usize = 17;
pub const REV16_PRESET_COUNT: usize = 4;

static REV16_PARAM_SPECS: [ParamSpec; REV16_PARAM_COUNT] = [
    ParamSpec::new(0, "DCO1 Wave", "Osc", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(1, "DCO2 Wave", "Osc", 0.0, 3.0, 1.0, "", true),
    ParamSpec::new(2, "PWM Depth", "Osc", 0.0, 0.42, 0.24, "", false),
    ParamSpec::new(3, "Sub Level", "Osc", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(4, "Layer B Mix", "Osc", 0.0, 1.0, 0.40, "", false),
    ParamSpec::new(5, "Layer B Shift", "Osc", -12.0, 12.0, 7.0, "st", false),
    ParamSpec::new(6, "Filter Poles", "Filter", 0.0, 1.0, 1.0, "", true),
    ParamSpec::new(7, "Cutoff", "Filter", 40.0, 18000.0, 2800.0, "Hz", false),
    ParamSpec::new(8, "Resonance", "Filter", 0.0, 0.95, 0.28, "", false),
    ParamSpec::new(9, "Filter Env Amt", "Filter", -1.0, 1.0, 0.48, "", false),
    ParamSpec::new(10, "Amp Attack", "Env", 0.001, 3.0, 0.018, "s", false),
    ParamSpec::new(11, "Amp Decay", "Env", 0.01, 4.0, 0.50, "s", false),
    ParamSpec::new(12, "Amp Sustain", "Env", 0.0, 1.0, 0.75, "", false),
    ParamSpec::new(13, "Amp Release", "Env", 0.01, 5.0, 0.60, "s", false),
    ParamSpec::new(14, "Chorus Mix", "FX", 0.0, 1.0, 0.38, "", false),
    ParamSpec::new(15, "Delay Mix", "FX", 0.0, 1.0, 0.24, "", false),
    ParamSpec::new(16, "Master Gain", "Out", 0.0, 1.0, 0.76, "", false),
];

#[derive(Clone, Copy)]
struct Rev16Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; REV16_PARAM_COUNT],
}

static REV16_PRESETS: [Rev16Preset; REV16_PRESET_COUNT] = [
    Rev16Preset {
        name: "Prophetic Brass",
        category: "Brass",
        vals: [
            0.0, 0.0, 0.18, 0.28, 0.35, 0.0, 1.0, 2400.0, 0.26, 0.55, 0.040, 0.45, 0.76, 0.48,
            0.36, 0.18, 0.76,
        ],
    },
    Rev16Preset {
        name: "Bi-Timbral Strings",
        category: "Strings",
        vals: [
            0.0, 1.0, 0.32, 0.22, 0.55, 12.0, 0.0, 3800.0, 0.20, 0.32, 0.240, 0.85, 0.86, 1.15,
            0.62, 0.28, 0.75,
        ],
    },
    Rev16Preset {
        name: "PWM Pad 16",
        category: "Pad",
        vals: [
            1.0, 1.0, 0.38, 0.36, 0.45, 7.0, 1.0, 2200.0, 0.34, 0.40, 0.180, 0.90, 0.82, 1.20,
            0.58, 0.35, 0.76,
        ],
    },
    Rev16Preset {
        name: "Curtis Poly Keys",
        category: "Keys",
        vals: [
            0.0, 2.0, 0.20, 0.30, 0.30, 0.0, 1.0, 3200.0, 0.30, 0.52, 0.004, 0.38, 0.52, 0.42,
            0.32, 0.22, 0.78,
        ],
    },
];

#[derive(Clone, Copy)]
struct Rev16Voice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    dco1: BlepOsc,
    dco2: BlepOsc,
    sub: BlepOsc,
    layer_b: BlepOsc,
    amp_env: Adsr,
    mod_env: Adsr,
    curtis: LadderFilter,
}

impl Rev16Voice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 0.0,
            age: 0,
            dco1: BlepOsc::new(),
            dco2: BlepOsc::new(),
            sub: BlepOsc::new(),
            layer_b: BlepOsc::new(),
            amp_env: Adsr::new(),
            mod_env: Adsr::new(),
            curtis: LadderFilter::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.velocity = 0.0;
        self.dco1.reset(0.0);
        self.dco2.reset(0.25);
        self.sub.reset(0.0);
        self.layer_b.reset(0.5);
        self.amp_env.reset();
        self.mod_env.reset();
        self.curtis.clear();
    }
}

/// 8-voice bi-timbral analog polysynth with shapeshifting PWM and 2/4-pole Curtis-style LPF.
#[derive(Clone)]
pub struct SympRev16Engine {
    sr: f32,
    params: [f32; REV16_PARAM_COUNT],
    smooth: [Smoother; REV16_PARAM_COUNT],
    voices: [Rev16Voice; REV16_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    lfo_phase: f32,
    rng: DetRng,
    chorus: Box<StereoChorus>,
    delay: Box<StereoDelay>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympRev16Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; REV16_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); REV16_PARAM_COUNT];
        for i in 0..REV16_PARAM_COUNT {
            params[i] = REV16_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [Rev16Voice::new(); REV16_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            lfo_phase: 0.0,
            rng: DetRng::new(0x5245_5631_0000_0004),
            chorus: Box::new(StereoChorus::new(sr)),
            delay: Box::new(StereoDelay::new(sr)),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
        };
        engine.load_preset(0);
        engine
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let slot = pick_voice_slot(&self.voices, |v| v.active, |v| v.age);
        self.age_counter = self.age_counter.wrapping_add(1);
        let p_seed = (self.rng.next_bipolar() * 0.5 + 0.5) * 0.2;
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        v.dco1.reset(p_seed);
        v.dco2.reset((p_seed + 0.31).rem_euclid(1.0));
        v.sub.reset(0.0);
        v.layer_b.reset((p_seed + 0.61).rem_euclid(1.0));
        v.curtis.clear();
        v.amp_env.gate_on();
        v.mod_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
                v.mod_env.gate_off();
            }
        }
    }
}

impl SympInstrument for SympRev16Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.reeves"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Reeves-16"
    }

    fn category(&self) -> &'static str {
        "Analog Poly"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &REV16_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < REV16_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < REV16_PARAM_COUNT {
            let v = REV16_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        REV16_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(REV16_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: REV16_PRESETS[idx].name,
            category: REV16_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(REV16_PRESET_COUNT - 1);
        let vals = REV16_PRESETS[idx].vals;
        for i in 0..REV16_PARAM_COUNT {
            let v = REV16_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(8.0, self.sr);
        }
        self.chorus.set_sample_rate(self.sr);
        self.delay.set_sample_rate(self.sr);
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }

    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.age_counter = 0;
        self.pitch_bend_semi = 0.0;
        self.mod_wheel = 0.0;
        self.lfo_phase = 0.0;
        self.rng = DetRng::new(0x5245_5631_0000_0004);
        self.chorus.clear();
        self.delay.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..REV16_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } => self.note_on(note, velocity),
                    SympEventKind::NoteOff { note } => self.note_off(note),
                    SympEventKind::PitchBend { semitones } => self.pitch_bend_semi = semitones,
                    SympEventKind::ControlChange { cc: 1, value } => {
                        self.mod_wheel = value.clamp(0.0, 1.0)
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let w1 = self.params[0].round() as u8;
            let w2 = self.params[1].round() as u8;
            let pwm_depth = self.smooth[2].next();
            let sub_lvl = self.smooth[3].next();
            let layer_b_mix = self.smooth[4].next();
            let layer_b_shift = self.smooth[5].next();
            let poles = if self.params[6].round() > 0.5 { 2 } else { 0 };
            let base_cut = self.smooth[7].next();
            let res = self.smooth[8].next();
            let f_env_amt = self.smooth[9].next();
            let atk = self.smooth[10].next();
            let dec = self.smooth[11].next();
            let sus = self.smooth[12].next();
            let rel = self.smooth[13].next();
            let ch_mix = self.smooth[14].next();
            let del_mix = self.smooth[15].next();
            let master = self.smooth[16].next();

            self.lfo_phase += 1.4 / self.sr;
            if self.lfo_phase >= 1.0 {
                self.lfo_phase -= 1.0;
            }
            let pw = 0.5 + pwm_depth * (self.lfo_phase * TAU).sin();

            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;

            for (vi, v) in self.voices.iter_mut().enumerate() {
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, self.sr);
                let menv = v.mod_env.next(atk * 0.5, dec, sus * 0.4, rel, self.sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let f0 = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(self.pitch_bend_semi);
                let o1 = v.dco1.next_wave(f0, self.sr, w1, pw);
                let o2 = v
                    .dco2
                    .next_wave(f0 * cents_ratio(7.0), self.sr, w2, 1.0 - pw);
                let sub = v.sub.next_wave(f0 * 0.5, self.sr, 1, 0.5);
                let ob = v.layer_b.next_wave(
                    f0 * semitones_ratio(layer_b_shift) * cents_ratio(4.0),
                    self.sr,
                    1,
                    pw,
                );

                let layer_a = 0.55 * o1 + 0.50 * o2 + sub_lvl * 0.45 * sub;
                let raw = layer_a * (1.0 - 0.35 * layer_b_mix) + ob * layer_b_mix * 0.55;

                let cut = (base_cut * 2.0_f32.powf(f_env_amt * 4.0 * menv + self.mod_wheel * 1.8))
                    .clamp(40.0, self.sr * 0.42);
                let filt = v.curtis.process(raw, cut, res, poles, 0.20, self.sr);

                let (pl, pr) = stereo_pan_gains(vi, REV16_VOICES, 0.50);
                let g = amp * v.velocity * 0.36;
                sum_l += filt * pl * g;
                sum_r += filt * pr * g;
            }

            let (cl, cr) = self.chorus.process(sum_l, sum_r, 0.55, 3.2, ch_mix);
            let (dl, dr) = self.delay.process(cl, cr, 240.0, 0.36, 3600.0, del_mix);
            let l = soft_limit(self.dc_l.process(self.sat_l.process(dl * master * 1.15)));
            let r = soft_limit(self.dc_r.process(self.sat_r.process(dr * master * 1.15)));
            out_l[s] = if l.is_finite() { l } else { 0.0 };
            out_r[s] = if r.is_finite() { r } else { 0.0 };
        }
    }
}

// ============================================================================
// Engine 5: SympTake5Engine ("org.symp.f1ve" — "SYMP Fivefold")
// ============================================================================

const TAKE5_VOICES: usize = 5;
pub const TAKE5_PARAM_COUNT: usize = 17;
pub const TAKE5_PRESET_COUNT: usize = 4;

static TAKE5_PARAM_SPECS: [ParamSpec; TAKE5_PARAM_COUNT] = [
    ParamSpec::new(0, "VCO1 Shape", "Osc", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(1, "VCO2 Shape", "Osc", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(2, "VCO2 Semi", "Osc", -24.0, 24.0, 0.0, "st", false),
    ParamSpec::new(3, "VCO2 Fine", "Osc", -50.0, 50.0, 8.0, "ct", false),
    ParamSpec::new(4, "Sub Level", "Osc", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(5, "FM Amount", "Osc", 0.0, 1.0, 0.12, "", false),
    ParamSpec::new(6, "Cutoff", "Filter", 40.0, 18000.0, 2600.0, "Hz", false),
    ParamSpec::new(7, "Resonance", "Filter", 0.0, 0.95, 0.30, "", false),
    ParamSpec::new(8, "Overdrive", "Filter", 0.0, 1.0, 0.22, "", false),
    ParamSpec::new(9, "Filter Env Amt", "Filter", -1.0, 1.0, 0.50, "", false),
    ParamSpec::new(10, "Amp Attack", "Env", 0.001, 3.0, 0.010, "s", false),
    ParamSpec::new(11, "Amp Decay", "Env", 0.01, 4.0, 0.42, "s", false),
    ParamSpec::new(12, "Amp Sustain", "Env", 0.0, 1.0, 0.70, "", false),
    ParamSpec::new(13, "Amp Release", "Env", 0.01, 5.0, 0.48, "s", false),
    ParamSpec::new(14, "Chorus Mix", "FX", 0.0, 1.0, 0.32, "", false),
    ParamSpec::new(15, "Tape Delay Mix", "FX", 0.0, 1.0, 0.24, "", false),
    ParamSpec::new(16, "Master Gain", "Out", 0.0, 1.0, 0.78, "", false),
];

#[derive(Clone, Copy)]
struct Take5Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; TAKE5_PARAM_COUNT],
}

static TAKE5_PRESETS: [Take5Preset; TAKE5_PRESET_COUNT] = [
    Take5Preset {
        name: "Take-5 Warm Poly",
        category: "Synth",
        vals: [
            0.50, 0.65, 0.0, 8.0, 0.35, 0.10, 2600.0, 0.30, 0.22, 0.50, 0.010, 0.42, 0.70, 0.48,
            0.32, 0.24, 0.78,
        ],
    },
    Take5Preset {
        name: "FM Grit Lead",
        category: "Lead",
        vals: [
            0.62, 0.85, 12.0, 4.0, 0.40, 0.52, 3400.0, 0.42, 0.48, 0.58, 0.003, 0.35, 0.75, 0.30,
            0.20, 0.28, 0.78,
        ],
    },
    Take5Preset {
        name: "Compact Analog Pad",
        category: "Pad",
        vals: [
            0.25, 0.55, 0.0, 14.0, 0.45, 0.06, 1800.0, 0.25, 0.15, 0.36, 0.220, 0.88, 0.84, 1.15,
            0.56, 0.34, 0.76,
        ],
    },
    Take5Preset {
        name: "Overdriven Bass",
        category: "Bass",
        vals: [
            0.55, 0.90, -12.0, 6.0, 0.65, 0.18, 920.0, 0.46, 0.62, 0.68, 0.002, 0.28, 0.45, 0.20,
            0.12, 0.14, 0.80,
        ],
    },
];

#[derive(Clone, Copy)]
struct Take5Voice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    vco1: BlepOsc,
    vco2: BlepOsc,
    sub: BlepOsc,
    amp_env: Adsr,
    mod_env: Adsr,
    lpf: LadderFilter,
}

impl Take5Voice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 0.0,
            age: 0,
            vco1: BlepOsc::new(),
            vco2: BlepOsc::new(),
            sub: BlepOsc::new(),
            amp_env: Adsr::new(),
            mod_env: Adsr::new(),
            lpf: LadderFilter::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.velocity = 0.0;
        self.vco1.reset(0.0);
        self.vco2.reset(0.25);
        self.sub.reset(0.0);
        self.amp_env.reset();
        self.mod_env.reset();
        self.lpf.clear();
    }
}

/// 5-voice compact analog polysynth with continuous-shape VCOs, FM, 4-pole LPF, overdrive & tape delay.
#[derive(Clone)]
pub struct SympTake5Engine {
    sr: f32,
    params: [f32; TAKE5_PARAM_COUNT],
    smooth: [Smoother; TAKE5_PARAM_COUNT],
    voices: [Take5Voice; TAKE5_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    rng: DetRng,
    chorus: Box<StereoChorus>,
    delay: Box<StereoDelay>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympTake5Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; TAKE5_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); TAKE5_PARAM_COUNT];
        for i in 0..TAKE5_PARAM_COUNT {
            params[i] = TAKE5_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [Take5Voice::new(); TAKE5_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            rng: DetRng::new(0x5441_4B45_0000_0005),
            chorus: Box::new(StereoChorus::new(sr)),
            delay: Box::new(StereoDelay::new(sr)),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
        };
        engine.load_preset(0);
        engine
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let slot = pick_voice_slot(&self.voices, |v| v.active, |v| v.age);
        self.age_counter = self.age_counter.wrapping_add(1);
        let p_seed = (self.rng.next_bipolar() * 0.5 + 0.5) * 0.25;
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        v.vco1.reset(p_seed);
        v.vco2.reset((p_seed + 0.37).rem_euclid(1.0));
        v.sub.reset(0.0);
        v.lpf.clear();
        v.amp_env.gate_on();
        v.mod_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
                v.mod_env.gate_off();
            }
        }
    }
}

impl SympInstrument for SympTake5Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.f1ve"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Fivefold"
    }

    fn category(&self) -> &'static str {
        "Analog Poly"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &TAKE5_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < TAKE5_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < TAKE5_PARAM_COUNT {
            let v = TAKE5_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        TAKE5_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(TAKE5_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: TAKE5_PRESETS[idx].name,
            category: TAKE5_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(TAKE5_PRESET_COUNT - 1);
        let vals = TAKE5_PRESETS[idx].vals;
        for i in 0..TAKE5_PARAM_COUNT {
            let v = TAKE5_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(8.0, self.sr);
        }
        self.chorus.set_sample_rate(self.sr);
        self.delay.set_sample_rate(self.sr);
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }

    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.age_counter = 0;
        self.pitch_bend_semi = 0.0;
        self.mod_wheel = 0.0;
        self.rng = DetRng::new(0x5441_4B45_0000_0005);
        self.chorus.clear();
        self.delay.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..TAKE5_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } => self.note_on(note, velocity),
                    SympEventKind::NoteOff { note } => self.note_off(note),
                    SympEventKind::PitchBend { semitones } => self.pitch_bend_semi = semitones,
                    SympEventKind::ControlChange { cc: 1, value } => {
                        self.mod_wheel = value.clamp(0.0, 1.0)
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let sh1 = self.smooth[0].next();
            let sh2 = self.smooth[1].next();
            let v2_semi = self.smooth[2].next();
            let v2_fine = self.smooth[3].next();
            let sub_lvl = self.smooth[4].next();
            let fm_amt = self.smooth[5].next();
            let base_cut = self.smooth[6].next();
            let res = self.smooth[7].next();
            let drive = self.smooth[8].next();
            let f_env_amt = self.smooth[9].next();
            let atk = self.smooth[10].next();
            let dec = self.smooth[11].next();
            let sus = self.smooth[12].next();
            let rel = self.smooth[13].next();
            let ch_mix = self.smooth[14].next();
            let del_mix = self.smooth[15].next();
            let master = self.smooth[16].next();

            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;

            for (vi, v) in self.voices.iter_mut().enumerate() {
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, self.sr);
                let menv = v.mod_env.next(atk * 0.5, dec, sus * 0.4, rel, self.sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let f0 = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(self.pitch_bend_semi);
                let o2 = v.vco2.next_morph(
                    f0 * semitones_ratio(v2_semi) * cents_ratio(v2_fine),
                    self.sr,
                    sh2,
                );
                let o1 = v
                    .vco1
                    .next_morph(f0 * (1.0 + fm_amt * 1.5 * o2), self.sr, sh1);
                let sub = v.sub.next_wave(f0 * 0.5, self.sr, 1, 0.5);
                let raw = 0.55 * o1 + 0.50 * o2 + sub_lvl * 0.45 * sub;

                let cut = (base_cut * 2.0_f32.powf(f_env_amt * 4.2 * menv + self.mod_wheel * 1.8))
                    .clamp(40.0, self.sr * 0.42);
                let filt = v.lpf.process(raw, cut, res, 2, drive, self.sr);

                let (pl, pr) = stereo_pan_gains(vi, TAKE5_VOICES, 0.45);
                let g = amp * v.velocity * 0.40;
                sum_l += filt * pl * g;
                sum_r += filt * pr * g;
            }

            let (cl, cr) = self.chorus.process(sum_l, sum_r, 0.60, 3.0, ch_mix);
            let (dl, dr) = self.delay.process(cl, cr, 230.0, 0.38, 2400.0, del_mix);
            let l = soft_limit(self.dc_l.process(self.sat_l.process(dl * master * 1.15)));
            let r = soft_limit(self.dc_r.process(self.sat_r.process(dr * master * 1.15)));
            out_l[s] = if l.is_finite() { l } else { 0.0 };
            out_r[s] = if r.is_finite() { r } else { 0.0 };
        }
    }
}

// ============================================================================
// Engine 6: SympPeak3Engine ("org.symp.pipapo" — "SYMP Pinnacle-3")
// ============================================================================

const PEAK3_VOICES: usize = 8;
pub const PEAK3_PARAM_COUNT: usize = 18;
pub const PEAK3_PRESET_COUNT: usize = 4;

static PEAK3_PARAM_SPECS: [ParamSpec; PEAK3_PARAM_COUNT] = [
    ParamSpec::new(0, "NCO1 Wave", "Osc", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(1, "NCO2 Wave", "Osc", 0.0, 1.0, 0.60, "", false),
    ParamSpec::new(2, "NCO3 Wave", "Osc", 0.0, 1.0, 0.20, "", false),
    ParamSpec::new(3, "NCO Detune", "Osc", 0.0, 45.0, 10.0, "ct", false),
    ParamSpec::new(4, "Ring Mod Mix", "Osc", 0.0, 1.0, 0.15, "", false),
    ParamSpec::new(5, "Filter Mode", "Filter", 0.0, 2.0, 0.0, "", true),
    ParamSpec::new(6, "Cutoff", "Filter", 40.0, 18000.0, 3200.0, "Hz", false),
    ParamSpec::new(7, "Resonance", "Filter", 0.0, 0.95, 0.32, "", false),
    ParamSpec::new(8, "3-Stage Drive", "Filter", 0.0, 1.0, 0.25, "", false),
    ParamSpec::new(9, "Filter Env Amt", "Filter", -1.0, 1.0, 0.46, "", false),
    ParamSpec::new(10, "Amp Attack", "Env", 0.001, 3.0, 0.012, "s", false),
    ParamSpec::new(11, "Amp Decay", "Env", 0.01, 4.0, 0.48, "s", false),
    ParamSpec::new(12, "Amp Sustain", "Env", 0.0, 1.0, 0.74, "", false),
    ParamSpec::new(13, "Amp Release", "Env", 0.01, 5.0, 0.55, "s", false),
    ParamSpec::new(14, "Chorus Mix", "FX", 0.0, 1.0, 0.34, "", false),
    ParamSpec::new(15, "Delay Mix", "FX", 0.0, 1.0, 0.22, "", false),
    ParamSpec::new(16, "Reverb Mix", "FX", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(17, "Master Gain", "Out", 0.0, 1.0, 0.76, "", false),
];

#[derive(Clone, Copy)]
struct Peak3Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; PEAK3_PARAM_COUNT],
}

static PEAK3_PRESETS: [Peak3Preset; PEAK3_PRESET_COUNT] = [
    Peak3Preset {
        name: "Summit Pad",
        category: "Pad",
        vals: [
            0.30, 0.65, 0.45, 14.0, 0.12, 0.0, 2600.0, 0.28, 0.20, 0.38, 0.220, 0.90, 0.84, 1.25,
            0.54, 0.28, 0.44, 0.76,
        ],
    },
    Peak3Preset {
        name: "3-Stage Acid Lead",
        category: "Lead",
        vals: [
            0.05, 0.15, 0.80, 8.0, 0.22, 0.0, 1400.0, 0.68, 0.72, 0.74, 0.003, 0.32, 0.55, 0.28,
            0.22, 0.26, 0.22, 0.78,
        ],
    },
    Peak3Preset {
        name: "Oxford Ring Keys",
        category: "Keys",
        vals: [
            0.45, 0.85, 0.50, 6.0, 0.48, 1.0, 2800.0, 0.36, 0.24, 0.52, 0.004, 0.55, 0.35, 0.65,
            0.36, 0.30, 0.36, 0.78,
        ],
    },
    Peak3Preset {
        name: "Hybrid Brass",
        category: "Brass",
        vals: [
            0.15, 0.35, 0.20, 12.0, 0.08, 0.0, 2400.0, 0.24, 0.32, 0.56, 0.035, 0.45, 0.76, 0.45,
            0.34, 0.18, 0.28, 0.78,
        ],
    },
];

#[derive(Clone, Copy)]
struct Peak3Voice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    nco1: BlepOsc,
    nco2: BlepOsc,
    nco3: BlepOsc,
    amp_env: Adsr,
    mod_env: Adsr,
    ota: CytomicSvf,
}

impl Peak3Voice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 0.0,
            age: 0,
            nco1: BlepOsc::new(),
            nco2: BlepOsc::new(),
            nco3: BlepOsc::new(),
            amp_env: Adsr::new(),
            mod_env: Adsr::new(),
            ota: CytomicSvf::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.velocity = 0.0;
        self.nco1.reset(0.0);
        self.nco2.reset(0.33);
        self.nco3.reset(0.67);
        self.amp_env.reset();
        self.mod_env.reset();
        self.ota.clear();
    }
}

/// 8-voice 3-NCO wavetable/VA hybrid polysynth with ring mod, OTA filter & 3-stage distortion.
#[derive(Clone)]
pub struct SympPeak3Engine {
    sr: f32,
    params: [f32; PEAK3_PARAM_COUNT],
    smooth: [Smoother; PEAK3_PARAM_COUNT],
    voices: [Peak3Voice; PEAK3_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    rng: DetRng,
    chorus: Box<StereoChorus>,
    delay: Box<StereoDelay>,
    reverb: Box<PlateReverb>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympPeak3Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; PEAK3_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); PEAK3_PARAM_COUNT];
        for i in 0..PEAK3_PARAM_COUNT {
            params[i] = PEAK3_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [Peak3Voice::new(); PEAK3_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            rng: DetRng::new(0x5045_414B_0000_0006),
            chorus: Box::new(StereoChorus::new(sr)),
            delay: Box::new(StereoDelay::new(sr)),
            reverb: Box::new(PlateReverb::new(sr)),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
        };
        engine.load_preset(0);
        engine
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let slot = pick_voice_slot(&self.voices, |v| v.active, |v| v.age);
        self.age_counter = self.age_counter.wrapping_add(1);
        let p_seed = (self.rng.next_bipolar() * 0.5 + 0.5) * 0.25;
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        v.nco1.reset(p_seed);
        v.nco2.reset((p_seed + 0.33).rem_euclid(1.0));
        v.nco3.reset((p_seed + 0.67).rem_euclid(1.0));
        v.ota.clear();
        v.amp_env.gate_on();
        v.mod_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
                v.mod_env.gate_off();
            }
        }
    }
}

impl SympInstrument for SympPeak3Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.pipapo"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Pinnacle-3"
    }

    fn category(&self) -> &'static str {
        "Hybrid Poly"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &PEAK3_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < PEAK3_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < PEAK3_PARAM_COUNT {
            let v = PEAK3_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        PEAK3_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(PEAK3_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: PEAK3_PRESETS[idx].name,
            category: PEAK3_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(PEAK3_PRESET_COUNT - 1);
        let vals = PEAK3_PRESETS[idx].vals;
        for i in 0..PEAK3_PARAM_COUNT {
            let v = PEAK3_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(8.0, self.sr);
        }
        self.chorus.set_sample_rate(self.sr);
        self.delay.set_sample_rate(self.sr);
        self.reverb.set_sample_rate(self.sr);
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }

    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.age_counter = 0;
        self.pitch_bend_semi = 0.0;
        self.mod_wheel = 0.0;
        self.rng = DetRng::new(0x5045_414B_0000_0006);
        self.chorus.clear();
        self.delay.clear();
        self.reverb.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..PEAK3_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } => self.note_on(note, velocity),
                    SympEventKind::NoteOff { note } => self.note_off(note),
                    SympEventKind::PitchBend { semitones } => self.pitch_bend_semi = semitones,
                    SympEventKind::ControlChange { cc: 1, value } => {
                        self.mod_wheel = value.clamp(0.0, 1.0)
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let w1 = self.smooth[0].next();
            let w2 = self.smooth[1].next();
            let w3 = self.smooth[2].next();
            let detune = self.smooth[3].next();
            let ring_mix = self.smooth[4].next();
            let filt_mode = self.params[5].round() as u8;
            let base_cut = self.smooth[6].next();
            let res = self.smooth[7].next();
            let drive = self.smooth[8].next();
            let f_env_amt = self.smooth[9].next();
            let atk = self.smooth[10].next();
            let dec = self.smooth[11].next();
            let sus = self.smooth[12].next();
            let rel = self.smooth[13].next();
            let ch_mix = self.smooth[14].next();
            let del_mix = self.smooth[15].next();
            let rev_mix = self.smooth[16].next();
            let master = self.smooth[17].next();

            let svf_mode = match filt_mode {
                1 => SvfMode::Bp12,
                2 => SvfMode::Hp12,
                _ => SvfMode::Lp12,
            };

            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;

            for (vi, v) in self.voices.iter_mut().enumerate() {
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, self.sr);
                let menv = v.mod_env.next(atk * 0.5, dec, sus * 0.4, rel, self.sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let f0 = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(self.pitch_bend_semi);
                let o1 = v.nco1.next_hybrid_wt(f0, self.sr, w1);
                let o2 = v.nco2.next_hybrid_wt(f0 * cents_ratio(detune), self.sr, w2);
                let o3 = v
                    .nco3
                    .next_hybrid_wt(f0 * 0.5 * cents_ratio(-detune * 0.5), self.sr, w3);
                let ring = o1 * o2;
                let pre_drv = fast_tanh_pade(
                    (0.45 * o1 + 0.42 * o2 + 0.35 * o3 + ring_mix * 0.5 * ring)
                        * (1.0 + drive * 1.4),
                );

                let cut = (base_cut * 2.0_f32.powf(f_env_amt * 4.0 * menv + self.mod_wheel * 1.8))
                    .clamp(40.0, self.sr * 0.42);
                let filt = v
                    .ota
                    .process(pre_drv, cut, 0.65 + res * 8.5, svf_mode, self.sr);
                let post_drv = fast_tanh_pade(filt * (1.0 + drive * 1.8));

                let (pl, pr) = stereo_pan_gains(vi, PEAK3_VOICES, 0.50);
                let g = amp * v.velocity * 0.36;
                sum_l += post_drv * pl * g;
                sum_r += post_drv * pr * g;
            }

            let (cl, cr) = self.chorus.process(sum_l, sum_r, 0.55, 3.2, ch_mix);
            let (dl, dr) = self.delay.process(cl, cr, 215.0, 0.36, 3800.0, del_mix);
            let (wet_l, wet_r) = self.reverb.process(dl, dr, 0.64, 0.55);
            let rl = dl + (wet_l - dl) * rev_mix;
            let rr = dr + (wet_r - dr) * rev_mix;
            let l = soft_limit(self.dc_l.process(self.sat_l.process(rl * master * 1.15)));
            let r = soft_limit(self.dc_r.process(self.sat_r.process(rr * master * 1.15)));
            out_l[s] = if l.is_finite() { l } else { 0.0 };
            out_r[s] = if r.is_finite() { r } else { 0.0 };
        }
    }
}

// ============================================================================
// Engine 7: SympEvolver4Engine ("org.symp.holymoly" — "SYMP Evolve-4")
// ============================================================================

const EVOLVER_VOICES: usize = 4;
pub const EVOLVER4_PARAM_COUNT: usize = 17;
pub const EVOLVER4_PRESET_COUNT: usize = 4;

static EVOLVER4_PARAM_SPECS: [ParamSpec; EVOLVER4_PARAM_COUNT] = [
    ParamSpec::new(0, "Analog Mix", "Osc", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(1, "Digital Wave", "Osc", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(2, "Osc Detune", "Osc", 0.0, 40.0, 9.0, "ct", false),
    ParamSpec::new(3, "Tuned FB Amt", "Osc", 0.0, 0.90, 0.35, "", false),
    ParamSpec::new(4, "Tuned FB Tune", "Osc", -24.0, 24.0, 0.0, "st", false),
    ParamSpec::new(5, "Grunge / BitHack", "Filter", 0.0, 1.0, 0.18, "", false),
    ParamSpec::new(
        6,
        "LPF Cutoff",
        "Filter",
        60.0,
        18000.0,
        3600.0,
        "Hz",
        false,
    ),
    ParamSpec::new(7, "LPF Res", "Filter", 0.0, 0.94, 0.35, "", false),
    ParamSpec::new(8, "HPF Cutoff", "Filter", 20.0, 4000.0, 65.0, "Hz", false),
    ParamSpec::new(9, "Filter Env Amt", "Filter", -1.0, 1.0, 0.50, "", false),
    ParamSpec::new(10, "Amp Attack", "Env", 0.001, 2.5, 0.008, "s", false),
    ParamSpec::new(11, "Amp Decay", "Env", 0.01, 3.5, 0.42, "s", false),
    ParamSpec::new(12, "Amp Sustain", "Env", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(13, "Amp Release", "Env", 0.01, 4.0, 0.45, "s", false),
    ParamSpec::new(14, "Delay Time", "FX", 20.0, 320.0, 185.0, "ms", false),
    ParamSpec::new(15, "Delay Mix", "FX", 0.0, 1.0, 0.28, "", false),
    ParamSpec::new(16, "Master Gain", "Out", 0.0, 1.0, 0.78, "", false),
];

#[derive(Clone, Copy)]
struct Evolver4Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; EVOLVER4_PARAM_COUNT],
}

static EVOLVER4_PRESETS: [Evolver4Preset; EVOLVER4_PRESET_COUNT] = [
    Evolver4Preset {
        name: "Evolving Comb Pad",
        category: "Pad",
        vals: [
            0.45, 0.72, 12.0, 0.62, 12.0, 0.10, 2800.0, 0.30, 80.0, 0.42, 0.180, 0.85, 0.80, 1.15,
            220.0, 0.36, 0.76,
        ],
    },
    Evolver4Preset {
        name: "Grunge Hybrid Bass",
        category: "Bass",
        vals: [
            0.75, 0.30, 8.0, 0.28, -12.0, 0.58, 1200.0, 0.48, 35.0, 0.70, 0.002, 0.28, 0.45, 0.20,
            140.0, 0.18, 0.80,
        ],
    },
    Evolver4Preset {
        name: "Digital Tuned Pluck",
        category: "Pluck",
        vals: [
            0.25, 0.88, 6.0, 0.74, 0.0, 0.14, 4200.0, 0.25, 110.0, 0.62, 0.002, 0.32, 0.20, 0.42,
            195.0, 0.34, 0.78,
        ],
    },
    Evolver4Preset {
        name: "Holy Moly Lead",
        category: "Lead",
        vals: [
            0.60, 0.60, 14.0, 0.42, 7.0, 0.35, 3400.0, 0.42, 55.0, 0.55, 0.005, 0.36, 0.74, 0.32,
            175.0, 0.28, 0.78,
        ],
    },
];

#[derive(Clone, Copy)]
struct Evolver4Voice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    ana1: BlepOsc,
    ana2: BlepOsc,
    dig1: BlepOsc,
    dig2: BlepOsc,
    amp_env: Adsr,
    mod_env: Adsr,
    lpf: LadderFilter,
    hpf: CytomicSvf,
    comb_idx: usize,
    comb_lp: f32,
}

impl Evolver4Voice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 0.0,
            age: 0,
            ana1: BlepOsc::new(),
            ana2: BlepOsc::new(),
            dig1: BlepOsc::new(),
            dig2: BlepOsc::new(),
            amp_env: Adsr::new(),
            mod_env: Adsr::new(),
            lpf: LadderFilter::new(),
            hpf: CytomicSvf::new(),
            comb_idx: 0,
            comb_lp: 0.0,
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.velocity = 0.0;
        self.ana1.reset(0.0);
        self.ana2.reset(0.25);
        self.dig1.reset(0.5);
        self.dig2.reset(0.75);
        self.amp_env.reset();
        self.mod_env.reset();
        self.lpf.clear();
        self.hpf.clear();
        self.comb_idx = 0;
        self.comb_lp = 0.0;
    }
}

/// 4-voice hybrid 2-analog + 2-digital-wavetable polysynth with tuned feedback lines & grunge.
#[derive(Clone)]
pub struct SympEvolver4Engine {
    sr: f32,
    params: [f32; EVOLVER4_PARAM_COUNT],
    smooth: [Smoother; EVOLVER4_PARAM_COUNT],
    voices: [Evolver4Voice; EVOLVER_VOICES],
    comb_bufs: Box<[[f32; COMB_BUF_LEN]; EVOLVER_VOICES]>,
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    rng: DetRng,
    delay: Box<StereoDelay>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympEvolver4Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; EVOLVER4_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); EVOLVER4_PARAM_COUNT];
        for i in 0..EVOLVER4_PARAM_COUNT {
            params[i] = EVOLVER4_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [Evolver4Voice::new(); EVOLVER_VOICES],
            comb_bufs: Box::new([[0.0; COMB_BUF_LEN]; EVOLVER_VOICES]),
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            rng: DetRng::new(0x4556_4F4C_0000_0007),
            delay: Box::new(StereoDelay::new(sr)),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
        };
        engine.load_preset(0);
        engine
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let slot = pick_voice_slot(&self.voices, |v| v.active, |v| v.age);
        self.age_counter = self.age_counter.wrapping_add(1);
        let p_seed = (self.rng.next_bipolar() * 0.5 + 0.5) * 0.2;
        self.comb_bufs[slot].fill(0.0);
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        v.ana1.reset(p_seed);
        v.ana2.reset((p_seed + 0.25).rem_euclid(1.0));
        v.dig1.reset(0.0);
        v.dig2.reset(0.5);
        v.lpf.clear();
        v.hpf.clear();
        v.comb_idx = 0;
        v.comb_lp = 0.0;
        v.amp_env.gate_on();
        v.mod_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
                v.mod_env.gate_off();
            }
        }
    }
}

impl SympInstrument for SympEvolver4Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.holymoly"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Evolve-4"
    }

    fn category(&self) -> &'static str {
        "Hybrid Poly"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &EVOLVER4_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < EVOLVER4_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < EVOLVER4_PARAM_COUNT {
            let v = EVOLVER4_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        EVOLVER4_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(EVOLVER4_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: EVOLVER4_PRESETS[idx].name,
            category: EVOLVER4_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(EVOLVER4_PRESET_COUNT - 1);
        let vals = EVOLVER4_PRESETS[idx].vals;
        for i in 0..EVOLVER4_PARAM_COUNT {
            let v = EVOLVER4_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(8.0, self.sr);
        }
        self.delay.set_sample_rate(self.sr);
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }

    fn reset(&mut self) {
        for (i, v) in self.voices.iter_mut().enumerate() {
            v.reset();
            self.comb_bufs[i].fill(0.0);
        }
        self.age_counter = 0;
        self.pitch_bend_semi = 0.0;
        self.mod_wheel = 0.0;
        self.rng = DetRng::new(0x4556_4F4C_0000_0007);
        self.delay.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..EVOLVER4_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } => self.note_on(note, velocity),
                    SympEventKind::NoteOff { note } => self.note_off(note),
                    SympEventKind::PitchBend { semitones } => self.pitch_bend_semi = semitones,
                    SympEventKind::ControlChange { cc: 1, value } => {
                        self.mod_wheel = value.clamp(0.0, 1.0)
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let ana_mix = self.smooth[0].next();
            let dig_wt = self.smooth[1].next();
            let detune = self.smooth[2].next();
            let fb_amt = self.smooth[3].next();
            let fb_tune = self.smooth[4].next();
            let grunge = self.smooth[5].next();
            let base_lpf = self.smooth[6].next();
            let lpf_res = self.smooth[7].next();
            let hpf_cut = self.smooth[8].next();
            let f_env_amt = self.smooth[9].next();
            let atk = self.smooth[10].next();
            let dec = self.smooth[11].next();
            let sus = self.smooth[12].next();
            let rel = self.smooth[13].next();
            let del_ms = self.smooth[14].next();
            let del_mix = self.smooth[15].next();
            let master = self.smooth[16].next();

            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;

            for (vi, v) in self.voices.iter_mut().enumerate() {
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, self.sr);
                let menv = v.mod_env.next(atk * 0.5, dec, sus * 0.4, rel, self.sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let f0 = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(self.pitch_bend_semi);
                let a1 = v.ana1.next_wave(f0, self.sr, 0, 0.5);
                let a2 = v.ana2.next_wave(f0 * cents_ratio(detune), self.sr, 1, 0.38);
                let d1 = v
                    .dig1
                    .next_hybrid_wt(f0 * cents_ratio(-detune * 0.5), self.sr, dig_wt);
                let d2 = v
                    .dig2
                    .next_hybrid_wt(f0 * 2.0, self.sr, (dig_wt + 0.35).min(1.0));

                let mut sig = ana_mix * 0.5 * (a1 + a2) + (1.0 - ana_mix) * 0.5 * (d1 + d2);

                // Tuned feedback comb line
                let fb_hz = (f0 * semitones_ratio(fb_tune)).clamp(30.0, self.sr * 0.25);
                let delay_samps = (self.sr / fb_hz).clamp(2.0, (COMB_BUF_LEN - 4) as f32);
                let d_int = delay_samps as usize;
                let r_idx = v.comb_idx.wrapping_sub(d_int) & COMB_BUF_MASK;
                let comb_tap = self.comb_bufs[vi][r_idx];
                v.comb_lp = 0.6 * comb_tap + 0.4 * v.comb_lp;
                let comb_in = fast_tanh_pade(sig + fb_amt * v.comb_lp);
                self.comb_bufs[vi][v.comb_idx] = comb_in;
                v.comb_idx = (v.comb_idx + 1) & COMB_BUF_MASK;
                sig = comb_in;

                // Grunge / bit-hack quantizer
                if grunge > 0.01 {
                    let levels = (16.0 - grunge * 12.0).max(3.0);
                    let q = (sig * levels).round() / levels;
                    sig = sig * (1.0 - grunge) + q * grunge;
                }

                let cut = (base_lpf * 2.0_f32.powf(f_env_amt * 4.0 * menv + self.mod_wheel * 1.8))
                    .clamp(60.0, self.sr * 0.42);
                let lp = v.lpf.process(sig, cut, lpf_res, 2, grunge * 0.4, self.sr);
                let hp = v.hpf.process(
                    lp,
                    hpf_cut.clamp(20.0, self.sr * 0.35),
                    0.707,
                    SvfMode::Hp12,
                    self.sr,
                );

                let (pl, pr) = stereo_pan_gains(vi, EVOLVER_VOICES, 0.50);
                let g = amp * v.velocity * 0.42;
                sum_l += hp * pl * g;
                sum_r += hp * pr * g;
            }

            let (dl, dr) = self
                .delay
                .process(sum_l, sum_r, del_ms, 0.40, 3500.0, del_mix);
            let l = soft_limit(self.dc_l.process(self.sat_l.process(dl * master * 1.15)));
            let r = soft_limit(self.dc_r.process(self.sat_r.process(dr * master * 1.15)));
            out_l[s] = if l.is_finite() { l } else { 0.0 };
            out_r[s] = if r.is_finite() { r } else { 0.0 };
        }
    }
}

// ============================================================================
// Engine 8: SympTrigon6Engine ("org.symp.treegone" — "SYMP Tritone-6")
// ============================================================================

const TRIGON6_VOICES: usize = 6;
pub const TRIGON6_PARAM_COUNT: usize = 16;
pub const TRIGON6_PRESET_COUNT: usize = 4;

static TRIGON6_PARAM_SPECS: [ParamSpec; TRIGON6_PARAM_COUNT] = [
    ParamSpec::new(0, "VCO1 Wave", "Osc", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(1, "VCO2 Wave", "Osc", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(2, "VCO3 Wave", "Osc", 0.0, 3.0, 1.0, "", true),
    ParamSpec::new(3, "VCO Detune", "Osc", 0.0, 45.0, 10.0, "ct", false),
    ParamSpec::new(4, "VCO3 Octave", "Osc", -2.0, 1.0, -1.0, "oct", true),
    ParamSpec::new(5, "Feedback / Drive", "Filter", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(6, "Cutoff", "Filter", 40.0, 18000.0, 2400.0, "Hz", false),
    ParamSpec::new(7, "Resonance", "Filter", 0.0, 0.95, 0.34, "", false),
    ParamSpec::new(8, "Filter Env Amt", "Filter", -1.0, 1.0, 0.52, "", false),
    ParamSpec::new(9, "Amp Attack", "Env", 0.001, 3.0, 0.012, "s", false),
    ParamSpec::new(10, "Amp Decay", "Env", 0.01, 4.0, 0.44, "s", false),
    ParamSpec::new(11, "Amp Sustain", "Env", 0.0, 1.0, 0.76, "", false),
    ParamSpec::new(12, "Amp Release", "Env", 0.01, 5.0, 0.50, "s", false),
    ParamSpec::new(13, "Chorus Mix", "FX", 0.0, 1.0, 0.34, "", false),
    ParamSpec::new(14, "Reverb Mix", "FX", 0.0, 1.0, 0.28, "", false),
    ParamSpec::new(15, "Master Gain", "Out", 0.0, 1.0, 0.78, "", false),
];

#[derive(Clone, Copy)]
struct Trigon6Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; TRIGON6_PARAM_COUNT],
}

static TRIGON6_PRESETS: [Trigon6Preset; TRIGON6_PRESET_COUNT] = [
    Trigon6Preset {
        name: "Trigon 3-VCO Brass",
        category: "Brass",
        vals: [
            0.0, 0.0, 1.0, 12.0, -1.0, 0.32, 2200.0, 0.28, 0.56, 0.038, 0.42, 0.76, 0.45, 0.36,
            0.28, 0.78,
        ],
    },
    Trigon6Preset {
        name: "Ladder Fat Bass",
        category: "Bass",
        vals: [
            0.0, 1.0, 1.0, 7.0, -1.0, 0.58, 860.0, 0.46, 0.72, 0.002, 0.28, 0.44, 0.18, 0.14, 0.12,
            0.80,
        ],
    },
    Trigon6Preset {
        name: "Six-Voice Strings",
        category: "Strings",
        vals: [
            0.0, 2.0, 0.0, 16.0, 1.0, 0.18, 3600.0, 0.22, 0.32, 0.220, 0.88, 0.86, 1.15, 0.62,
            0.44, 0.76,
        ],
    },
    Trigon6Preset {
        name: "Feedback Lead",
        category: "Lead",
        vals: [
            0.0, 0.0, 2.0, 10.0, 0.0, 0.72, 2800.0, 0.52, 0.60, 0.004, 0.34, 0.78, 0.26, 0.28,
            0.26, 0.78,
        ],
    },
];

#[derive(Clone, Copy)]
struct Trigon6Voice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    vco1: BlepOsc,
    vco2: BlepOsc,
    vco3: BlepOsc,
    amp_env: Adsr,
    mod_env: Adsr,
    ladder: LadderFilter,
}

impl Trigon6Voice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 0.0,
            age: 0,
            vco1: BlepOsc::new(),
            vco2: BlepOsc::new(),
            vco3: BlepOsc::new(),
            amp_env: Adsr::new(),
            mod_env: Adsr::new(),
            ladder: LadderFilter::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.velocity = 0.0;
        self.vco1.reset(0.0);
        self.vco2.reset(0.33);
        self.vco3.reset(0.67);
        self.amp_env.reset();
        self.mod_env.reset();
        self.ladder.clear();
    }
}

/// 6-voice 3-VCO + 3-pole (18 dB) ladder filter polysynth with feedback/drive & dual FX.
#[derive(Clone)]
pub struct SympTrigon6Engine {
    sr: f32,
    params: [f32; TRIGON6_PARAM_COUNT],
    smooth: [Smoother; TRIGON6_PARAM_COUNT],
    voices: [Trigon6Voice; TRIGON6_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    rng: DetRng,
    chorus: Box<StereoChorus>,
    reverb: Box<PlateReverb>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympTrigon6Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; TRIGON6_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); TRIGON6_PARAM_COUNT];
        for i in 0..TRIGON6_PARAM_COUNT {
            params[i] = TRIGON6_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [Trigon6Voice::new(); TRIGON6_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            rng: DetRng::new(0x5452_4947_0000_0008),
            chorus: Box::new(StereoChorus::new(sr)),
            reverb: Box::new(PlateReverb::new(sr)),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
        };
        engine.load_preset(0);
        engine
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let slot = pick_voice_slot(&self.voices, |v| v.active, |v| v.age);
        self.age_counter = self.age_counter.wrapping_add(1);
        let p_seed = (self.rng.next_bipolar() * 0.5 + 0.5) * 0.25;
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        v.vco1.reset(p_seed);
        v.vco2.reset((p_seed + 0.33).rem_euclid(1.0));
        v.vco3.reset((p_seed + 0.67).rem_euclid(1.0));
        v.ladder.clear();
        v.amp_env.gate_on();
        v.mod_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
                v.mod_env.gate_off();
            }
        }
    }
}

impl SympInstrument for SympTrigon6Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.treegone"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Tritone-6"
    }

    fn category(&self) -> &'static str {
        "Analog Poly"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &TRIGON6_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < TRIGON6_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < TRIGON6_PARAM_COUNT {
            let v = TRIGON6_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        TRIGON6_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(TRIGON6_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: TRIGON6_PRESETS[idx].name,
            category: TRIGON6_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(TRIGON6_PRESET_COUNT - 1);
        let vals = TRIGON6_PRESETS[idx].vals;
        for i in 0..TRIGON6_PARAM_COUNT {
            let v = TRIGON6_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(8.0, self.sr);
        }
        self.chorus.set_sample_rate(self.sr);
        self.reverb.set_sample_rate(self.sr);
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }

    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.age_counter = 0;
        self.pitch_bend_semi = 0.0;
        self.mod_wheel = 0.0;
        self.rng = DetRng::new(0x5452_4947_0000_0008);
        self.chorus.clear();
        self.reverb.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..TRIGON6_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } => self.note_on(note, velocity),
                    SympEventKind::NoteOff { note } => self.note_off(note),
                    SympEventKind::PitchBend { semitones } => self.pitch_bend_semi = semitones,
                    SympEventKind::ControlChange { cc: 1, value } => {
                        self.mod_wheel = value.clamp(0.0, 1.0)
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let w1 = self.params[0].round() as u8;
            let w2 = self.params[1].round() as u8;
            let w3 = self.params[2].round() as u8;
            let detune = self.smooth[3].next();
            let v3_oct = self.params[4].round();
            let fb_drive = self.smooth[5].next();
            let base_cut = self.smooth[6].next();
            let res = self.smooth[7].next();
            let f_env_amt = self.smooth[8].next();
            let atk = self.smooth[9].next();
            let dec = self.smooth[10].next();
            let sus = self.smooth[11].next();
            let rel = self.smooth[12].next();
            let ch_mix = self.smooth[13].next();
            let rev_mix = self.smooth[14].next();
            let master = self.smooth[15].next();

            let v3_mult = 2.0_f32.powf(v3_oct);
            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;

            for (vi, v) in self.voices.iter_mut().enumerate() {
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, self.sr);
                let menv = v.mod_env.next(atk * 0.5, dec, sus * 0.4, rel, self.sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let f0 = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(self.pitch_bend_semi);
                let o1 = v.vco1.next_wave(f0, self.sr, w1, 0.5);
                let o2 = v
                    .vco2
                    .next_wave(f0 * cents_ratio(detune), self.sr, w2, 0.42);
                let o3 =
                    v.vco3
                        .next_wave(f0 * v3_mult * cents_ratio(-detune * 0.6), self.sr, w3, 0.5);
                let raw = 0.42 * o1 + 0.40 * o2 + 0.38 * o3;

                let cut = (base_cut * 2.0_f32.powf(f_env_amt * 4.0 * menv + self.mod_wheel * 1.8))
                    .clamp(40.0, self.sr * 0.42);
                // 3-pole (18 dB) ladder filter
                let filt = v.ladder.process(raw, cut, res, 1, fb_drive, self.sr);

                let (pl, pr) = stereo_pan_gains(vi, TRIGON6_VOICES, 0.48);
                let g = amp * v.velocity * 0.38;
                sum_l += filt * pl * g;
                sum_r += filt * pr * g;
            }

            let (cl, cr) = self.chorus.process(sum_l, sum_r, 0.55, 3.0, ch_mix);
            let (wet_l, wet_r) = self.reverb.process(cl, cr, 0.62, 0.55);
            let rl = cl + (wet_l - cl) * rev_mix;
            let rr = cr + (wet_r - cr) * rev_mix;
            let l = soft_limit(self.dc_l.process(self.sat_l.process(rl * master * 1.15)));
            let r = soft_limit(self.dc_r.process(self.sat_r.process(rr * master * 1.15)));
            out_l[s] = if l.is_finite() { l } else { 0.0 };
            out_r[s] = if r.is_finite() { r } else { 0.0 };
        }
    }
}

// ============================================================================
// Engine 9: SympArtemisEngine ("org.symp.hartermist" — "SYMP Artemis Mist")
// ============================================================================

const ARTEMIS_VOICES: usize = 6;
pub const ARTEMIS_PARAM_COUNT: usize = 16;
pub const ARTEMIS_PRESET_COUNT: usize = 4;

static ARTEMIS_PARAM_SPECS: [ParamSpec; ARTEMIS_PARAM_COUNT] = [
    ParamSpec::new(0, "VCO1 Morph", "Osc", 0.0, 1.0, 0.40, "", false),
    ParamSpec::new(1, "VCO2 Morph", "Osc", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(2, "VCO2 Detune", "Osc", 0.0, 50.0, 11.0, "ct", false),
    ParamSpec::new(3, "Sub Level", "Osc", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(4, "Filter Slope", "Filter", 0.0, 1.0, 1.0, "", true),
    ParamSpec::new(5, "Cutoff", "Filter", 40.0, 18000.0, 2600.0, "Hz", false),
    ParamSpec::new(6, "Resonance", "Filter", 0.0, 0.95, 0.32, "", false),
    ParamSpec::new(7, "Filter Env Amt", "Filter", -1.0, 1.0, 0.50, "", false),
    ParamSpec::new(8, "Stereo Spread", "Out", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(9, "Amp Attack", "Env", 0.001, 3.0, 0.020, "s", false),
    ParamSpec::new(10, "Amp Decay", "Env", 0.01, 4.0, 0.52, "s", false),
    ParamSpec::new(11, "Amp Sustain", "Env", 0.0, 1.0, 0.75, "", false),
    ParamSpec::new(12, "Amp Release", "Env", 0.01, 5.0, 0.65, "s", false),
    ParamSpec::new(13, "Mod FX Mix", "FX", 0.0, 1.0, 0.42, "", false),
    ParamSpec::new(14, "Reverb Mix", "FX", 0.0, 1.0, 0.36, "", false),
    ParamSpec::new(15, "Master Gain", "Out", 0.0, 1.0, 0.78, "", false),
];

#[derive(Clone, Copy)]
struct ArtemisPreset {
    name: &'static str,
    category: &'static str,
    vals: [f32; ARTEMIS_PARAM_COUNT],
}

static ARTEMIS_PRESETS: [ArtemisPreset; ARTEMIS_PRESET_COUNT] = [
    ArtemisPreset {
        name: "Aegean Analog Pad",
        category: "Pad",
        vals: [
            0.35, 0.70, 15.0, 0.40, 1.0, 2200.0, 0.30, 0.40, 0.80, 0.240, 0.90, 0.84, 1.25, 0.56,
            0.46, 0.76,
        ],
    },
    ArtemisPreset {
        name: "Dread Brass",
        category: "Brass",
        vals: [
            0.50, 0.62, 10.0, 0.32, 1.0, 2600.0, 0.28, 0.56, 0.55, 0.042, 0.44, 0.76, 0.48, 0.36,
            0.30, 0.78,
        ],
    },
    ArtemisPreset {
        name: "Spread Poly Keys",
        category: "Keys",
        vals: [
            0.22, 0.80, 8.0, 0.28, 0.0, 3400.0, 0.24, 0.48, 0.75, 0.004, 0.42, 0.46, 0.52, 0.40,
            0.34, 0.78,
        ],
    },
    ArtemisPreset {
        name: "Subtle Morpher",
        category: "Synth",
        vals: [
            0.45, 0.55, 12.0, 0.45, 1.0, 1800.0, 0.38, 0.58, 0.60, 0.015, 0.50, 0.70, 0.60, 0.44,
            0.38, 0.78,
        ],
    },
];

#[derive(Clone, Copy)]
struct ArtemisVoice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    vco1: BlepOsc,
    vco2: BlepOsc,
    sub: BlepOsc,
    amp_env: Adsr,
    mod_env: Adsr,
    zdf: LadderFilter,
}

impl ArtemisVoice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 0.0,
            age: 0,
            vco1: BlepOsc::new(),
            vco2: BlepOsc::new(),
            sub: BlepOsc::new(),
            amp_env: Adsr::new(),
            mod_env: Adsr::new(),
            zdf: LadderFilter::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.velocity = 0.0;
        self.vco1.reset(0.0);
        self.vco2.reset(0.35);
        self.sub.reset(0.0);
        self.amp_env.reset();
        self.mod_env.reset();
        self.zdf.clear();
    }
}

/// 6-voice analog polysynth with 2 morphing VCOs, sub, ZDF 12/24 dB filter, spread & reverb.
#[derive(Clone)]
pub struct SympArtemisEngine {
    sr: f32,
    params: [f32; ARTEMIS_PARAM_COUNT],
    smooth: [Smoother; ARTEMIS_PARAM_COUNT],
    voices: [ArtemisVoice; ARTEMIS_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    rng: DetRng,
    chorus: Box<StereoChorus>,
    reverb: Box<PlateReverb>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympArtemisEngine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; ARTEMIS_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); ARTEMIS_PARAM_COUNT];
        for i in 0..ARTEMIS_PARAM_COUNT {
            params[i] = ARTEMIS_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [ArtemisVoice::new(); ARTEMIS_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            rng: DetRng::new(0x4152_5445_0000_0009),
            chorus: Box::new(StereoChorus::new(sr)),
            reverb: Box::new(PlateReverb::new(sr)),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
        };
        engine.load_preset(0);
        engine
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let slot = pick_voice_slot(&self.voices, |v| v.active, |v| v.age);
        self.age_counter = self.age_counter.wrapping_add(1);
        let p_seed = (self.rng.next_bipolar() * 0.5 + 0.5) * 0.25;
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        v.vco1.reset(p_seed);
        v.vco2.reset((p_seed + 0.35).rem_euclid(1.0));
        v.sub.reset(0.0);
        v.zdf.clear();
        v.amp_env.gate_on();
        v.mod_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
                v.mod_env.gate_off();
            }
        }
    }
}

impl SympInstrument for SympArtemisEngine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.hartermist"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Artemis Mist"
    }

    fn category(&self) -> &'static str {
        "Analog Poly"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &ARTEMIS_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < ARTEMIS_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < ARTEMIS_PARAM_COUNT {
            let v = ARTEMIS_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        ARTEMIS_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(ARTEMIS_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: ARTEMIS_PRESETS[idx].name,
            category: ARTEMIS_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(ARTEMIS_PRESET_COUNT - 1);
        let vals = ARTEMIS_PRESETS[idx].vals;
        for i in 0..ARTEMIS_PARAM_COUNT {
            let v = ARTEMIS_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(8.0, self.sr);
        }
        self.chorus.set_sample_rate(self.sr);
        self.reverb.set_sample_rate(self.sr);
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }

    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.age_counter = 0;
        self.pitch_bend_semi = 0.0;
        self.mod_wheel = 0.0;
        self.rng = DetRng::new(0x4152_5445_0000_0009);
        self.chorus.clear();
        self.reverb.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..ARTEMIS_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } => self.note_on(note, velocity),
                    SympEventKind::NoteOff { note } => self.note_off(note),
                    SympEventKind::PitchBend { semitones } => self.pitch_bend_semi = semitones,
                    SympEventKind::ControlChange { cc: 1, value } => {
                        self.mod_wheel = value.clamp(0.0, 1.0)
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let m1 = self.smooth[0].next();
            let m2 = self.smooth[1].next();
            let detune = self.smooth[2].next();
            let sub_lvl = self.smooth[3].next();
            let poles = if self.params[4].round() > 0.5 { 2 } else { 0 };
            let base_cut = self.smooth[5].next();
            let res = self.smooth[6].next();
            let f_env_amt = self.smooth[7].next();
            let spread = self.smooth[8].next();
            let atk = self.smooth[9].next();
            let dec = self.smooth[10].next();
            let sus = self.smooth[11].next();
            let rel = self.smooth[12].next();
            let mod_mix = self.smooth[13].next();
            let rev_mix = self.smooth[14].next();
            let master = self.smooth[15].next();

            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;

            for (vi, v) in self.voices.iter_mut().enumerate() {
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, self.sr);
                let menv = v.mod_env.next(atk * 0.5, dec, sus * 0.4, rel, self.sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let f0 = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(self.pitch_bend_semi);
                let o1 = v.vco1.next_morph(f0, self.sr, m1);
                let o2 = v.vco2.next_morph(f0 * cents_ratio(detune), self.sr, m2);
                let sub = v.sub.next_wave(f0 * 0.5, self.sr, 1, 0.5);
                let raw = 0.55 * o1 + 0.50 * o2 + sub_lvl * 0.45 * sub;

                let cut = (base_cut * 2.0_f32.powf(f_env_amt * 4.0 * menv + self.mod_wheel * 1.8))
                    .clamp(40.0, self.sr * 0.42);
                let filt = v.zdf.process(raw, cut, res, poles, 0.22, self.sr);

                let (pl, pr) = stereo_pan_gains(vi, ARTEMIS_VOICES, spread);
                let g = amp * v.velocity * 0.38;
                sum_l += filt * pl * g;
                sum_r += filt * pr * g;
            }

            let (cl, cr) = self.chorus.process(sum_l, sum_r, 0.62, 3.6, mod_mix);
            let (wet_l, wet_r) = self.reverb.process(cl, cr, 0.68, 0.50);
            let rl = cl + (wet_l - cl) * rev_mix;
            let rr = cr + (wet_r - cr) * rev_mix;
            let l = soft_limit(self.dc_l.process(self.sat_l.process(rl * master * 1.15)));
            let r = soft_limit(self.dc_r.process(self.sat_r.process(rr * master * 1.15)));
            out_l[s] = if l.is_finite() { l } else { 0.0 };
            out_r[s] = if r.is_finite() { r } else { 0.0 };
        }
    }
}

// ============================================================================
// Engine 10: SympDominoEngine ("org.symp.herrin" — "SYMP Domino")
// ============================================================================

const DOMINO_PAIRS: usize = 4; // 4 stereo-paired binaural voices = 8 voice channels total
pub const DOMINO_PARAM_COUNT: usize = 17;
pub const DOMINO_PRESET_COUNT: usize = 4;

static DOMINO_PARAM_SPECS: [ParamSpec; DOMINO_PARAM_COUNT] = [
    ParamSpec::new(0, "Layer A Morph", "Osc", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(1, "Layer B Morph", "Osc", 0.0, 1.0, 0.60, "", false),
    ParamSpec::new(2, "Binaural Detune", "Osc", 0.0, 45.0, 12.0, "ct", false),
    ParamSpec::new(3, "Layer B Octave", "Osc", -1.0, 1.0, 0.0, "oct", true),
    ParamSpec::new(4, "Sub Level", "Osc", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(5, "Cutoff", "Filter", 40.0, 18000.0, 2800.0, "Hz", false),
    ParamSpec::new(6, "Cutoff Offset", "Filter", -0.5, 0.5, 0.12, "", false),
    ParamSpec::new(7, "Resonance", "Filter", 0.0, 0.95, 0.30, "", false),
    ParamSpec::new(8, "Filter Env Amt", "Filter", -1.0, 1.0, 0.48, "", false),
    ParamSpec::new(9, "Binaural Cross", "Out", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(10, "Amp Attack", "Env", 0.001, 3.0, 0.025, "s", false),
    ParamSpec::new(11, "Amp Decay", "Env", 0.01, 4.0, 0.55, "s", false),
    ParamSpec::new(12, "Amp Sustain", "Env", 0.0, 1.0, 0.78, "", false),
    ParamSpec::new(13, "Amp Release", "Env", 0.01, 5.0, 0.70, "s", false),
    ParamSpec::new(14, "Chorus Mix", "FX", 0.0, 1.0, 0.28, "", false),
    ParamSpec::new(15, "Reverb Mix", "FX", 0.0, 1.0, 0.38, "", false),
    ParamSpec::new(16, "Master Gain", "Out", 0.0, 1.0, 0.78, "", false),
];

#[derive(Clone, Copy)]
struct DominoPreset {
    name: &'static str,
    category: &'static str,
    vals: [f32; DOMINO_PARAM_COUNT],
}

static DOMINO_PRESETS: [DominoPreset; DOMINO_PRESET_COUNT] = [
    DominoPreset {
        name: "Binaural Horizon",
        category: "Pad",
        vals: [
            0.35, 0.72, 16.0, 0.0, 0.35, 2400.0, 0.18, 0.28, 0.42, 0.30, 0.220, 0.92, 0.84, 1.30,
            0.36, 0.48, 0.76,
        ],
    },
    DominoPreset {
        name: "Domino Dual Brass",
        category: "Brass",
        vals: [
            0.50, 0.58, 10.0, 0.0, 0.30, 2600.0, 0.10, 0.30, 0.56, 0.40, 0.038, 0.44, 0.76, 0.48,
            0.24, 0.30, 0.78,
        ],
    },
    DominoPreset {
        name: "Cross-Mix Strings",
        category: "Strings",
        vals: [
            0.42, 0.84, 18.0, 1.0, 0.22, 3400.0, -0.14, 0.22, 0.34, 0.25, 0.260, 0.88, 0.86, 1.20,
            0.48, 0.46, 0.76,
        ],
    },
    DominoPreset {
        name: "Wide Morph Keys",
        category: "Keys",
        vals: [
            0.20, 0.78, 9.0, 0.0, 0.38, 3200.0, 0.16, 0.32, 0.52, 0.32, 0.004, 0.42, 0.44, 0.52,
            0.30, 0.36, 0.78,
        ],
    },
];

#[derive(Clone, Copy)]
struct DominoPairVoice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    osc_a: BlepOsc,
    osc_b: BlepOsc,
    sub_a: BlepOsc,
    sub_b: BlepOsc,
    amp_env: Adsr,
    mod_env: Adsr,
    filt_a: LadderFilter,
    filt_b: LadderFilter,
}

impl DominoPairVoice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 0.0,
            age: 0,
            osc_a: BlepOsc::new(),
            osc_b: BlepOsc::new(),
            sub_a: BlepOsc::new(),
            sub_b: BlepOsc::new(),
            amp_env: Adsr::new(),
            mod_env: Adsr::new(),
            filt_a: LadderFilter::new(),
            filt_b: LadderFilter::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.velocity = 0.0;
        self.osc_a.reset(0.0);
        self.osc_b.reset(0.25);
        self.sub_a.reset(0.0);
        self.sub_b.reset(0.5);
        self.amp_env.reset();
        self.mod_env.reset();
        self.filt_a.clear();
        self.filt_b.clear();
    }
}

/// 8-voice (4 binaural pairs) dual-module hybrid synth with wave-morphing, ZDF filters & cross-mix.
#[derive(Clone)]
pub struct SympDominoEngine {
    sr: f32,
    params: [f32; DOMINO_PARAM_COUNT],
    smooth: [Smoother; DOMINO_PARAM_COUNT],
    voices: [DominoPairVoice; DOMINO_PAIRS],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    rng: DetRng,
    chorus: Box<StereoChorus>,
    reverb: Box<PlateReverb>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympDominoEngine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; DOMINO_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); DOMINO_PARAM_COUNT];
        for i in 0..DOMINO_PARAM_COUNT {
            params[i] = DOMINO_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [DominoPairVoice::new(); DOMINO_PAIRS],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            rng: DetRng::new(0x444F_4D49_0000_000A),
            chorus: Box::new(StereoChorus::new(sr)),
            reverb: Box::new(PlateReverb::new(sr)),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
        };
        engine.load_preset(0);
        engine
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let slot = pick_voice_slot(&self.voices, |v| v.active, |v| v.age);
        self.age_counter = self.age_counter.wrapping_add(1);
        let p_seed = (self.rng.next_bipolar() * 0.5 + 0.5) * 0.25;
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        v.osc_a.reset(p_seed);
        v.osc_b.reset((p_seed + 0.37).rem_euclid(1.0));
        v.sub_a.reset(0.0);
        v.sub_b.reset(0.5);
        v.filt_a.clear();
        v.filt_b.clear();
        v.amp_env.gate_on();
        v.mod_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
                v.mod_env.gate_off();
            }
        }
    }
}

impl SympInstrument for SympDominoEngine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.herrin"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Domino"
    }

    fn category(&self) -> &'static str {
        "Hybrid Poly"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &DOMINO_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < DOMINO_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < DOMINO_PARAM_COUNT {
            let v = DOMINO_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        DOMINO_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(DOMINO_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: DOMINO_PRESETS[idx].name,
            category: DOMINO_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(DOMINO_PRESET_COUNT - 1);
        let vals = DOMINO_PRESETS[idx].vals;
        for i in 0..DOMINO_PARAM_COUNT {
            let v = DOMINO_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(8.0, self.sr);
        }
        self.chorus.set_sample_rate(self.sr);
        self.reverb.set_sample_rate(self.sr);
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }

    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.age_counter = 0;
        self.pitch_bend_semi = 0.0;
        self.mod_wheel = 0.0;
        self.rng = DetRng::new(0x444F_4D49_0000_000A);
        self.chorus.clear();
        self.reverb.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..DOMINO_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } => self.note_on(note, velocity),
                    SympEventKind::NoteOff { note } => self.note_off(note),
                    SympEventKind::PitchBend { semitones } => self.pitch_bend_semi = semitones,
                    SympEventKind::ControlChange { cc: 1, value } => {
                        self.mod_wheel = value.clamp(0.0, 1.0)
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let m_a = self.smooth[0].next();
            let m_b = self.smooth[1].next();
            let detune = self.smooth[2].next();
            let oct_b = self.params[3].round();
            let sub_lvl = self.smooth[4].next();
            let base_cut = self.smooth[5].next();
            let cut_off = self.smooth[6].next();
            let res = self.smooth[7].next();
            let f_env_amt = self.smooth[8].next();
            let cross = self.smooth[9].next();
            let atk = self.smooth[10].next();
            let dec = self.smooth[11].next();
            let sus = self.smooth[12].next();
            let rel = self.smooth[13].next();
            let ch_mix = self.smooth[14].next();
            let rev_mix = self.smooth[15].next();
            let master = self.smooth[16].next();

            let oct_b_mult = 2.0_f32.powf(oct_b);
            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;

            for v in &mut self.voices {
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, self.sr);
                let menv = v.mod_env.next(atk * 0.5, dec, sus * 0.4, rel, self.sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let f0 = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(self.pitch_bend_semi);
                let oa = v
                    .osc_a
                    .next_hybrid_wt(f0 * cents_ratio(-detune * 0.5), self.sr, m_a);
                let ob = v.osc_b.next_hybrid_wt(
                    f0 * oct_b_mult * cents_ratio(detune * 0.5),
                    self.sr,
                    m_b,
                );
                let sa = v.sub_a.next_wave(f0 * 0.5, self.sr, 1, 0.5);
                let sb = v
                    .sub_b
                    .next_wave(f0 * 0.5 * cents_ratio(3.0), self.sr, 1, 0.5);

                let raw_a = 0.72 * oa + sub_lvl * 0.42 * sa;
                let raw_b = 0.72 * ob + sub_lvl * 0.42 * sb;

                let env_mult = 2.0_f32.powf(f_env_amt * 4.0 * menv + self.mod_wheel * 1.8);
                let cut_a =
                    (base_cut * (1.0 - cut_off * 0.5) * env_mult).clamp(40.0, self.sr * 0.42);
                let cut_b =
                    (base_cut * (1.0 + cut_off * 0.5) * env_mult).clamp(40.0, self.sr * 0.42);

                let fa = v.filt_a.process(raw_a, cut_a, res, 2, 0.18, self.sr);
                let fb = v.filt_b.process(raw_b, cut_b, res, 2, 0.18, self.sr);

                let g = amp * v.velocity * 0.45;
                let c = cross.clamp(0.0, 1.0) * 0.5;
                let vl = fa * (1.0 - c) + fb * c;
                let vr = fb * (1.0 - c) + fa * c;
                sum_l += vl * g;
                sum_r += vr * g;
            }

            let (cl, cr) = self.chorus.process(sum_l, sum_r, 0.52, 2.8, ch_mix);
            let (wet_l, wet_r) = self.reverb.process(cl, cr, 0.66, 0.52);
            let rl = cl + (wet_l - cl) * rev_mix;
            let rr = cr + (wet_r - cr) * rev_mix;
            let l = soft_limit(self.dc_l.process(self.sat_l.process(rl * master * 1.15)));
            let r = soft_limit(self.dc_r.process(self.sat_r.process(rr * master * 1.15)));
            out_l[s] = if l.is_finite() { l } else { 0.0 };
            out_r[s] = if r.is_finite() { r } else { 0.0 };
        }
    }
}
