//! Project SYMP — Wave 5 Digital, Experimental & Wavetable Architectures (`swtd_wave5_digital.rs`).
//!
//! Clean-room zero-dependency, zero-allocation, zero-trademark Rust DSP engines
//! implementing `symp_model::SympInstrument`:
//! 1. `SympFrankyLabEngine`  (`"org.symp.fr4nky"`,    `"SYMP Franky Lab"`,  `"Modular"`)        — Modular monster lab combining multi-engine oscillators (SuperSaw/Wave/FM/Noise), dual-filter routing (Ladder/SVF/Formant), wavefolder, & stereo FX matrix.
//! 2. `SympVhikXEngine`      (`"org.symp.fikhst"`,    `"SYMP Vhik-X"`,      `"Spectral"`)       — Experimental multi-algorithmic spectral/granular/phase-mod drone & texture synth (9 synthesis algorithms + warp + seed + basis + stereo shimmer/reverb).
//! 3. `SympNightCity8Engine` (`"org.symp.dr34mless"`, `"SYMP Night City-8"`, `"Hybrid Poly"`)    — 8-voice dual-layer cyberpunk night-city synth (2 complete layers per voice: Dual VCO + Supersaw + Dual Filter + Chorus/Tape/Shimmer).
//! 4. `SympPulse98Engine`    (`"org.symp.schultz"`,   `"SYMP Pulse-98"`,   `"Analog Mono"`)    — Car-stereo-inspired 3-VCO analog mono synth (PWM/Sync/CrossMod + 24dB Ladder + bass boost/EQ + drive + chorus).
//! 5. `SympProphet12Engine`  (`"org.symp.problem12"`, `"SYMP Parable-12"`,  `"Hybrid Poly"`)    — 8-voice 4-oscillator hybrid polysynth (4 digital/wavetable oscs + Linear FM/AM + Tuned Feedback + Character/Girth/Air + 4-pole LPF + 2-pole HPF + stereo delay).
//! 6. `SympWaveMEngine`      (`"org.symp.unfassbar"`, `"SYMP Wave-M"`,      `"Wavetable"`)      — 8-voice classic microwave-style dual-wavetable + 24dB analog LPF + ASIC bit-reduction + stereo chorus/delay.
//! 7. `SympKyra2Engine`      (`"org.symp.kirre"`,     `"SYMP Kira-2"`,      `"Virtual Analog"`) — 8-voice dual-group VA/wavetable polysynth (2x2 osc groups + hypersaw + ring mod + hard sync + dual 12/24dB filters + stereo FX bus).
//!
//! Hard real-time & numerical invariants:
//! - Zero external crate dependencies beyond `symp-model` and internal `symp-dsp` primitives.
//! - Strict 0 heap allocations in `process()`, `set_param()`, `load_preset()`, `set_sample_rate()`, and `reset()`.
//! - Sample-rate-invariant envelopes, filters, and delay taps across 44.1 kHz, 48 kHz, and 96 kHz.
//! - Bit-deterministic (`DetRng`), finite, bounded stereo output (`soft_limit` + `SrDcBlocker`).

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

const POLY_VOICES: usize = 8;
const CHORUS_BUF_LEN: usize = 2048;
const CHORUS_BUF_MASK: usize = CHORUS_BUF_LEN - 1;
const DELAY_BUF_LEN: usize = 16384;
const DELAY_BUF_MASK: usize = DELAY_BUF_LEN - 1;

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

#[inline]
fn wavefold(x: f32, amount: f32) -> f32 {
    let drv = 1.0 + amount.clamp(0.0, 1.0) * 4.5;
    let s = x * drv;
    if amount <= 0.001 {
        x
    } else {
        (s * 1.45).sin() * 0.78 + fast_tanh_pade(s * 0.5) * 0.22
    }
}

/// Clean-room procedural wavetable evaluator (4 banks x continuous morph position 0..1).
#[inline]
fn eval_wavetable(bank: u8, pos: f32, phase: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    let t = pos.clamp(0.0, 1.0);
    let th = p * TAU;
    match bank {
        // Bank 0: Metallic / Bell harmonic morph
        0 => {
            let f1 = th.sin();
            let f2 = (2.0 * th).sin() * 0.65 + (3.0 * th).sin() * 0.45;
            let f3 = (5.0 * th).sin() * 0.55 + (7.0 * th + 0.5).sin() * 0.4;
            let f4 = (9.0 * th).sin() * 0.4 + (13.0 * th).sin() * 0.35;
            if t < 0.333 {
                let k = t * 3.0;
                f1 * (1.0 - k) + f2 * k
            } else if t < 0.666 {
                let k = (t - 0.333) * 3.0;
                f2 * (1.0 - k) + f3 * k
            } else {
                let k = (t - 0.666) * 3.0;
                f3 * (1.0 - k) + f4 * k
            }
        }
        // Bank 1: Formant / Vocal sweep
        1 => {
            let h1 = th.sin();
            let form_f = 2.0 + t * 9.0;
            let n0 = form_f.floor();
            let n1 = n0 + 1.0;
            let frac = form_f - n0;
            let v0 = (n0 * th).sin();
            let v1 = (n1 * th).sin();
            let formant = v0 * (1.0 - frac) + v1 * frac;
            let sub = (2.0 * th).sin() * 0.35;
            (h1 * 0.55 + sub * 0.3 + formant * 0.65).clamp(-1.2, 1.2)
        }
        // Bank 2: Brass / Saw-to-PWM harmonic tilt
        2 => {
            let s1 = th.sin();
            let s2 = (2.0 * th).sin() * 0.5;
            let s3 = (3.0 * th).sin() * 0.33;
            let s4 = (4.0 * th).sin() * 0.25;
            let s5 = (5.0 * th).sin() * 0.2;
            let s6 = (6.0 * th).sin() * 0.16;
            let s7 = (7.0 * th).sin() * 0.14;
            let w_even = 1.0 - t * 0.85;
            let w_odd = 0.25 + t * 0.95;
            (s1 + s2 * w_even + s3 * w_odd + s4 * w_even + s5 * w_odd + s6 * w_even + s7 * w_odd)
                * 0.62
        }
        // Bank 3: Digital / Wavefold spectrum
        _ => {
            let base = th.sin() + 0.5 * (2.0 * th).sin();
            wavefold(base * 0.7, t)
        }
    }
}

/// Band-limited PolyBLEP multi-waveform oscillator with hard-sync support.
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
    fn next_wave(&mut self, freq_hz: f32, sr: f32, wave: u8, pw: f32) -> (f32, bool) {
        let (p, dt, wrapped) = self.advance(freq_hz, sr);
        let out = match wave {
            0 => Self::eval_saw(p, dt),
            1 => Self::eval_pulse(p, dt, pw),
            2 => self.eval_tri(p, dt),
            _ => Self::eval_sine(p),
        };
        (out, wrapped)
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

/// 4-pole saturating transistor / diode ladder filter (supports 12 dB, 18 dB TB, 24 dB LP).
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

/// Zero-allocation stereo ensemble chorus with tri-phase quadrature LFO.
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
    fn read_linear(buf: &[f32; CHORUS_BUF_LEN], write_idx: usize, delay_samps: f32) -> f32 {
        let d = delay_samps.clamp(1.0, (CHORUS_BUF_LEN - 4) as f32);
        let d_int = d as usize;
        let frac = d - (d_int as f32);
        let i0 = write_idx.wrapping_sub(d_int) & CHORUS_BUF_MASK;
        let i1 = i0.wrapping_sub(1) & CHORUS_BUF_MASK;
        buf[i0] * (1.0 - frac) + buf[i1] * frac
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

/// Zero-allocation stereo ping-pong delay with HF damping.
#[derive(Clone)]
struct StereoPingPongDelay {
    buf_l: [f32; DELAY_BUF_LEN],
    buf_r: [f32; DELAY_BUF_LEN],
    idx: usize,
    lp_l: f32,
    lp_r: f32,
    sr: f32,
}

impl StereoPingPongDelay {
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
        mix: f32,
    ) -> (f32, f32) {
        let max_samps = (DELAY_BUF_LEN - 8) as f32;
        let d_l = (time_ms.clamp(20.0, 320.0) * 0.001 * self.sr).clamp(16.0, max_samps);
        let d_r = (d_l * 0.75).clamp(16.0, max_samps);

        let il = self.idx.wrapping_sub(d_l as usize) & DELAY_BUF_MASK;
        let ir = self.idx.wrapping_sub(d_r as usize) & DELAY_BUF_MASK;
        let tap_l = self.buf_l[il];
        let tap_r = self.buf_r[ir];

        let damp_a = (-TAU * 4800.0 / self.sr).exp().clamp(0.05, 0.96);
        self.lp_l = (1.0 - damp_a) * tap_l + damp_a * self.lp_l;
        self.lp_r = (1.0 - damp_a) * tap_r + damp_a * self.lp_r;

        let fb = feedback.clamp(0.0, 0.82);
        self.buf_l[self.idx] = (in_l + fb * self.lp_r).clamp(-3.0, 3.0);
        self.buf_r[self.idx] = (in_r + fb * self.lp_l).clamp(-3.0, 3.0);
        self.idx = (self.idx + 1) & DELAY_BUF_MASK;

        let m = mix.clamp(0.0, 1.0);
        (in_l + tap_l * m * 0.65, in_r + tap_r * m * 0.65)
    }
}

/// Deterministic polyphonic voice allocator helper (steals oldest idle or oldest active voice).
#[inline]
fn pick_voice_slot<T, FActive, FAge>(
    voices: &[T; POLY_VOICES],
    is_active: FActive,
    age: FAge,
) -> usize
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
fn stereo_pan_gains(voice_idx: usize, spread: f32) -> (f32, f32) {
    let norm = ((voice_idx as f32) / ((POLY_VOICES - 1) as f32)) * 2.0 - 1.0;
    let p = (norm * spread.clamp(0.0, 1.0)).clamp(-1.0, 1.0);
    let angle = (p + 1.0) * 0.25 * PI;
    (angle.cos(), angle.sin())
}

// ============================================================================
// Engine 1: SympFrankyLabEngine ("org.symp.fr4nky" — "SYMP Franky Lab")
// ============================================================================

pub const FRANKY_PARAM_COUNT: usize = 16;
pub const FRANKY_PRESET_COUNT: usize = 4;

static FRANKY_PARAM_SPECS: [ParamSpec; FRANKY_PARAM_COUNT] = [
    ParamSpec::new(0, "Osc Engine", "Osc", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(1, "Osc Shape", "Osc", 0.0, 1.0, 0.42, "", false),
    ParamSpec::new(2, "Sub/Mod Mix", "Osc", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(3, "Wavefolder", "Osc", 0.0, 1.0, 0.28, "", false),
    ParamSpec::new(4, "Filter Route", "Filter", 0.0, 2.0, 0.0, "", true),
    ParamSpec::new(
        5,
        "Filter 1 Cutoff",
        "Filter",
        40.0,
        18000.0,
        3600.0,
        "Hz",
        false,
    ),
    ParamSpec::new(6, "Filter 1 Res", "Filter", 0.0, 0.95, 0.28, "", false),
    ParamSpec::new(
        7,
        "Filter 2 Cutoff",
        "Filter",
        80.0,
        12000.0,
        1800.0,
        "Hz",
        false,
    ),
    ParamSpec::new(8, "Filter Env Amt", "Filter", -1.0, 1.0, 0.45, "", false),
    ParamSpec::new(9, "Amp Attack", "Env", 0.001, 3.0, 0.01, "s", false),
    ParamSpec::new(10, "Amp Decay", "Env", 0.01, 4.0, 0.45, "s", false),
    ParamSpec::new(11, "Amp Sustain", "Env", 0.0, 1.0, 0.72, "", false),
    ParamSpec::new(12, "Amp Release", "Env", 0.01, 5.0, 0.42, "s", false),
    ParamSpec::new(13, "LFO Rate", "Mod", 0.08, 18.0, 2.6, "Hz", false),
    ParamSpec::new(14, "LFO Depth", "Mod", 0.0, 1.0, 0.18, "", false),
    ParamSpec::new(15, "FX Matrix Mix", "FX", 0.0, 1.0, 0.38, "", false),
];

#[derive(Clone, Copy)]
struct FrankyPreset {
    name: &'static str,
    category: &'static str,
    vals: [f32; FRANKY_PARAM_COUNT],
}

static FRANKY_PRESETS: [FrankyPreset; FRANKY_PRESET_COUNT] = [
    FrankyPreset {
        name: "Monster SuperSaw Lab",
        category: "Lead",
        vals: [
            0.0, 0.55, 0.42, 0.25, 0.0, 4200.0, 0.32, 2200.0, 0.48, 0.008, 0.40, 0.78, 0.38, 3.2,
            0.16, 0.40,
        ],
    },
    FrankyPreset {
        name: "Folded Formant Bass",
        category: "Bass",
        vals: [
            1.0, 0.68, 0.50, 0.72, 2.0, 1200.0, 0.48, 920.0, 0.68, 0.003, 0.30, 0.42, 0.20, 1.8,
            0.22, 0.22,
        ],
    },
    FrankyPreset {
        name: "Tesla Coil FM Bell",
        category: "Keys",
        vals: [
            2.0, 0.62, 0.35, 0.38, 1.0, 7400.0, 0.20, 3100.0, 0.35, 0.002, 0.85, 0.24, 1.25, 1.1,
            0.14, 0.55,
        ],
    },
    FrankyPreset {
        name: "Mutant Noise Scape",
        category: "Pad",
        vals: [
            3.0, 0.48, 0.60, 0.44, 2.0, 2600.0, 0.55, 1400.0, 0.30, 0.320, 1.20, 0.82, 1.60, 0.45,
            0.40, 0.68,
        ],
    },
];

#[derive(Clone, Copy)]
struct FrankyVoice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    oscs: [BlepOsc; 5],
    sub: BlepOsc,
    amp_env: Adsr,
    mod_env: Adsr,
    ladder: LadderFilter,
    svf: CytomicSvf,
    formant: CytomicSvf,
}

impl FrankyVoice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 1.0,
            age: 0,
            oscs: [BlepOsc::new(); 5],
            sub: BlepOsc::new(),
            amp_env: Adsr::new(),
            mod_env: Adsr::new(),
            ladder: LadderFilter::new(),
            svf: CytomicSvf::new(),
            formant: CytomicSvf::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        for o in &mut self.oscs {
            o.reset(0.0);
        }
        self.sub.reset(0.0);
        self.amp_env.reset();
        self.mod_env.reset();
        self.ladder.clear();
        self.svf.clear();
        self.formant.clear();
    }
}

/// Modular monster lab combining multi-engine oscillators, dual-filter routing, wavefolder, & stereo FX matrix.
#[derive(Clone)]
pub struct SympFrankyLabEngine {
    sr: f32,
    params: [f32; FRANKY_PARAM_COUNT],
    smooth: [Smoother; FRANKY_PARAM_COUNT],
    voices: [FrankyVoice; POLY_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    lfo_phase: f32,
    rng: DetRng,
    chorus: StereoChorus,
    delay: Box<StereoPingPongDelay>,
    reverb: Box<PlateReverb>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympFrankyLabEngine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; FRANKY_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); FRANKY_PARAM_COUNT];
        for i in 0..FRANKY_PARAM_COUNT {
            params[i] = FRANKY_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [FrankyVoice::new(); POLY_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            lfo_phase: 0.0,
            rng: DetRng::new(0xF4A9_4B10_0001_0001),
            chorus: StereoChorus::new(sr),
            delay: Box::new(StereoPingPongDelay::new(sr)),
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
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        for (idx, o) in v.oscs.iter_mut().enumerate() {
            let p_seed = (self.rng.next_bipolar() * 0.5 + 0.5 + idx as f32 * 0.17).rem_euclid(1.0);
            o.reset(p_seed);
        }
        v.sub.reset(0.0);
        v.ladder.clear();
        v.svf.clear();
        v.formant.clear();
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

impl SympInstrument for SympFrankyLabEngine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.fr4nky"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Franky Lab"
    }

    fn category(&self) -> &'static str {
        "Modular"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &FRANKY_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < FRANKY_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < FRANKY_PARAM_COUNT {
            let v = FRANKY_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        FRANKY_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(FRANKY_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: FRANKY_PRESETS[idx].name,
            category: FRANKY_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(FRANKY_PRESET_COUNT - 1);
        let vals = FRANKY_PRESETS[idx].vals;
        for i in 0..FRANKY_PARAM_COUNT {
            let v = FRANKY_PARAM_SPECS[i].clamp(vals[i]);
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
        self.lfo_phase = 0.0;
        self.rng = DetRng::new(0xF4A9_4B10_0001_0001);
        self.chorus.clear();
        self.delay.clear();
        self.reverb.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..FRANKY_PARAM_COUNT {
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

            let engine_mode = self.params[0].round() as u8;
            let osc_shape = self.smooth[1].next();
            let sub_mix = self.smooth[2].next();
            let fold_amt = self.smooth[3].next();
            let filt_route = self.params[4].round() as u8;
            let cut1 = self.smooth[5].next();
            let res1 = self.smooth[6].next();
            let cut2 = self.smooth[7].next();
            let env_amt = self.smooth[8].next();
            let atk = self.smooth[9].next();
            let dec = self.smooth[10].next();
            let sus = self.smooth[11].next();
            let rel = self.smooth[12].next();
            let lfo_rate = self.smooth[13].next();
            let lfo_depth = self.smooth[14].next() + self.mod_wheel * 0.25;
            let fx_mix = self.smooth[15].next();

            self.lfo_phase += lfo_rate / self.sr;
            if self.lfo_phase >= 1.0 {
                self.lfo_phase -= 1.0;
            }
            let lfo = (self.lfo_phase * TAU).sin();
            let shape_mod = (osc_shape + lfo * lfo_depth * 0.35).clamp(0.0, 1.0);

            let mut mix_l = 0.0_f32;
            let mut mix_r = 0.0_f32;
            let sr = self.sr;
            let pb = self.pitch_bend_semi;
            let detune_offsets = [-24.0_f32, -10.5, 0.0, 11.2, 25.0];

            for i in 0..POLY_VOICES {
                let v = &mut self.voices[i];
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, sr);
                let menv = v.mod_env.next(0.004, dec * 0.85, 0.15, rel * 0.8, sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let freq = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(pb);
                let osc_sig = match engine_mode {
                    // 0: 5-voice SuperSaw
                    0 => {
                        let spread_c = shape_mod * 45.0;
                        let mut sum = 0.0;
                        for (k, &off) in detune_offsets.iter().enumerate() {
                            let f = freq * cents_ratio(off * spread_c * 0.04);
                            let (y, _) = v.oscs[k].next_wave(f, sr, 0, 0.5);
                            let w = if k == 2 { 1.0 } else { 0.72 };
                            sum += y * w;
                        }
                        sum * 0.32
                    }
                    // 1: Morphing Wavetable
                    1 => {
                        let (p1, _, _) = v.oscs[0].advance(freq, sr);
                        let (p2, _, _) = v.oscs[1].advance(freq * cents_ratio(7.0), sr);
                        let w1 = eval_wavetable(1, shape_mod, p1);
                        let w2 = eval_wavetable(2, (1.0 - shape_mod).clamp(0.0, 1.0), p2);
                        (w1 + w2) * 0.52
                    }
                    // 2: 2-Op FM
                    2 => {
                        let (mod_y, _) = v.oscs[1].next_wave(freq * 2.0, sr, 3, 0.5);
                        let (car_p, _, _) = v.oscs[0].advance(freq, sr);
                        let fm_idx = shape_mod * 3.8 * (0.35 + 0.65 * menv);
                        ((car_p + mod_y * fm_idx * 0.16) * TAU).sin() * 0.85
                    }
                    // 3: Noise / Modal Resonator
                    _ => {
                        let noise = self.rng.next_bipolar();
                        let (tonal, _) = v.oscs[0].next_wave(freq, sr, 2, 0.5);
                        noise * (0.4 + shape_mod * 0.5) + tonal * 0.55
                    }
                };

                let (sub_y, _) = v.sub.next_wave(freq * 0.5, sr, 1, 0.5);
                let pre_fold = osc_sig * (1.0 - sub_mix * 0.35) + sub_y * sub_mix * 0.55;
                let folded = wavefold(pre_fold, fold_amt);

                let env_mult =
                    2.0_f32.powf((env_amt * menv * 4.5 + lfo * lfo_depth * 1.5).clamp(-4.0, 5.0));
                let fc1 = (cut1 * env_mult).clamp(40.0, sr * 0.43);
                let fc2 = (cut2 * (0.6 + 0.8 * menv)).clamp(60.0, sr * 0.43);

                let filtered = match filt_route {
                    // 0: Serial Ladder -> SVF
                    0 => {
                        let y1 = v.ladder.process(folded, fc1, res1, 2, 0.25, sr);
                        v.svf.process(y1, fc2, 0.35, SvfMode::Lp12, sr)
                    }
                    // 1: Parallel Ladder + SVF Bandpass
                    1 => {
                        let y1 = v.ladder.process(folded, fc1, res1, 1, 0.20, sr);
                        let y2 = v.svf.process(folded, fc2, 0.55, SvfMode::Bp12, sr);
                        y1 * 0.62 + y2 * 0.48
                    }
                    // 2: Formant + Ladder
                    _ => {
                        let f1 = v.formant.process(folded, fc2, 0.72, SvfMode::Bp12, sr);
                        v.ladder
                            .process(folded * 0.45 + f1 * 0.75, fc1, res1, 2, 0.30, sr)
                    }
                };

                let (gl, gr) = stereo_pan_gains(i, 0.58);
                let voice_out = filtered * amp * v.velocity * 0.32;
                mix_l += voice_out * gl;
                mix_r += voice_out * gr;
            }

            let (cl, cr) = self.chorus.process(mix_l, mix_r, 0.65, 3.2, fx_mix * 0.75);
            let (dl, dr) = self.delay.process(cl, cr, 210.0, 0.42, fx_mix * 0.55);
            let (rl, rr) = self.reverb.process(dl, dr, 0.68, 0.28);
            let wet_l = dl * (1.0 - fx_mix * 0.35) + rl * fx_mix * 0.55;
            let wet_r = dr * (1.0 - fx_mix * 0.35) + rr * fx_mix * 0.55;

            let xl = self.sat_l.process(wet_l * 1.15);
            let xr = self.sat_r.process(wet_r * 1.15);
            out_l[s] = soft_limit(self.dc_l.process(xl));
            out_r[s] = soft_limit(self.dc_r.process(xr));
        }
    }
}

// ============================================================================
// Engine 2: SympVhikXEngine ("org.symp.fikhst" — "SYMP Vhik-X")
// ============================================================================

pub const VHIKX_PARAM_COUNT: usize = 16;
pub const VHIKX_PRESET_COUNT: usize = 4;

static VHIKX_PARAM_SPECS: [ParamSpec; VHIKX_PARAM_COUNT] = [
    ParamSpec::new(0, "Algorithm", "Synth", 0.0, 8.0, 0.0, "", true),
    ParamSpec::new(1, "Warp", "Synth", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(2, "Basis", "Synth", 0.0, 1.0, 0.38, "", false),
    ParamSpec::new(3, "Seed", "Synth", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(4, "Shimmer Detune", "Synth", 0.0, 1.0, 0.36, "", false),
    ParamSpec::new(
        5,
        "Filter Cutoff",
        "Filter",
        40.0,
        18000.0,
        5200.0,
        "Hz",
        false,
    ),
    ParamSpec::new(6, "Filter Res", "Filter", 0.0, 0.95, 0.24, "", false),
    ParamSpec::new(7, "Filter Env Amt", "Filter", -1.0, 1.0, 0.32, "", false),
    ParamSpec::new(8, "Amp Attack", "Env", 0.002, 4.0, 0.28, "s", false),
    ParamSpec::new(9, "Amp Decay", "Env", 0.02, 5.0, 1.20, "s", false),
    ParamSpec::new(10, "Amp Sustain", "Env", 0.0, 1.0, 0.82, "", false),
    ParamSpec::new(11, "Amp Release", "Env", 0.02, 6.0, 1.45, "s", false),
    ParamSpec::new(12, "Drift Rate", "Mod", 0.05, 10.0, 0.55, "Hz", false),
    ParamSpec::new(13, "Drift Depth", "Mod", 0.0, 1.0, 0.28, "", false),
    ParamSpec::new(14, "Shimmer Reverb", "FX", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(15, "Master Gain", "Out", 0.0, 1.0, 0.78, "", false),
];

#[derive(Clone, Copy)]
struct VhikXPreset {
    name: &'static str,
    category: &'static str,
    vals: [f32; VHIKX_PARAM_COUNT],
}

static VHIKX_PRESETS: [VhikXPreset; VHIKX_PRESET_COUNT] = [
    VhikXPreset {
        name: "Spectral Cathedral",
        category: "Pad",
        vals: [
            0.0, 0.52, 0.44, 0.30, 0.42, 6800.0, 0.22, 0.30, 0.45, 1.40, 0.86, 1.90, 0.38, 0.32,
            0.72, 0.78,
        ],
    },
    VhikXPreset {
        name: "Granular Cloud Drift",
        category: "Texture",
        vals: [
            1.0, 0.65, 0.58, 0.74, 0.50, 4800.0, 0.30, 0.25, 0.35, 1.10, 0.80, 1.65, 0.75, 0.45,
            0.66, 0.76,
        ],
    },
    VhikXPreset {
        name: "PM Metallic Swarm",
        category: "Keys",
        vals: [
            2.0, 0.70, 0.62, 0.48, 0.28, 8400.0, 0.18, 0.45, 0.005, 0.90, 0.34, 1.20, 1.40, 0.22,
            0.52, 0.80,
        ],
    },
    VhikXPreset {
        name: "Sub-Harmonic Monolith",
        category: "Drone",
        vals: [
            6.0, 0.40, 0.72, 0.22, 0.35, 2200.0, 0.42, 0.38, 0.60, 1.80, 0.90, 2.20, 0.25, 0.35,
            0.62, 0.80,
        ],
    },
];

#[derive(Clone, Copy)]
struct VhikXVoice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    phases: [f32; 6],
    amp_env: Adsr,
    mod_env: Adsr,
    svf: CytomicSvf,
    formant_svf: CytomicSvf,
}

impl VhikXVoice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 1.0,
            age: 0,
            phases: [0.0; 6],
            amp_env: Adsr::new(),
            mod_env: Adsr::new(),
            svf: CytomicSvf::new(),
            formant_svf: CytomicSvf::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.phases = [0.0; 6];
        self.amp_env.reset();
        self.mod_env.reset();
        self.svf.clear();
        self.formant_svf.clear();
    }
}

/// Experimental multi-algorithmic spectral/granular/phase-mod drone & texture synth.
#[derive(Clone)]
pub struct SympVhikXEngine {
    sr: f32,
    params: [f32; VHIKX_PARAM_COUNT],
    smooth: [Smoother; VHIKX_PARAM_COUNT],
    voices: [VhikXVoice; POLY_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    drift_phase: f32,
    rng: DetRng,
    chorus: StereoChorus,
    reverb: Box<PlateReverb>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympVhikXEngine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; VHIKX_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); VHIKX_PARAM_COUNT];
        for i in 0..VHIKX_PARAM_COUNT {
            params[i] = VHIKX_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [VhikXVoice::new(); POLY_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            drift_phase: 0.0,
            rng: DetRng::new(0xF1C5_7001_0002_0003),
            chorus: StereoChorus::new(sr),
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
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        for (k, p) in v.phases.iter_mut().enumerate() {
            *p = (self.rng.next_bipolar() * 0.5 + 0.5 + k as f32 * 0.13).rem_euclid(1.0);
        }
        v.svf.clear();
        v.formant_svf.clear();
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

impl SympInstrument for SympVhikXEngine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.fikhst"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Vhik-X"
    }

    fn category(&self) -> &'static str {
        "Spectral"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &VHIKX_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < VHIKX_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < VHIKX_PARAM_COUNT {
            let v = VHIKX_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        VHIKX_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(VHIKX_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: VHIKX_PRESETS[idx].name,
            category: VHIKX_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(VHIKX_PRESET_COUNT - 1);
        let vals = VHIKX_PRESETS[idx].vals;
        for i in 0..VHIKX_PARAM_COUNT {
            let v = VHIKX_PARAM_SPECS[i].clamp(vals[i]);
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
        self.drift_phase = 0.0;
        self.rng = DetRng::new(0xF1C5_7001_0002_0003);
        self.chorus.clear();
        self.reverb.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..VHIKX_PARAM_COUNT {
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

            let algo = self.params[0].round() as u8;
            let warp = self.smooth[1].next();
            let basis = self.smooth[2].next();
            let seed = self.smooth[3].next();
            let shimmer = self.smooth[4].next();
            let base_cut = self.smooth[5].next();
            let res = self.smooth[6].next();
            let env_amt = self.smooth[7].next();
            let atk = self.smooth[8].next();
            let dec = self.smooth[9].next();
            let sus = self.smooth[10].next();
            let rel = self.smooth[11].next();
            let drift_rate = self.smooth[12].next();
            let drift_depth = self.smooth[13].next() + self.mod_wheel * 0.25;
            let rev_mix = self.smooth[14].next();
            let master = self.smooth[15].next();

            self.drift_phase += drift_rate / self.sr;
            if self.drift_phase >= 1.0 {
                self.drift_phase -= 1.0;
            }
            let drift = (self.drift_phase * TAU).sin();
            let warp_mod = (warp + drift * drift_depth * 0.25).clamp(0.0, 1.0);

            let mut mix_l = 0.0_f32;
            let mut mix_r = 0.0_f32;
            let sr = self.sr;
            let pb = self.pitch_bend_semi;

            for i in 0..POLY_VOICES {
                let v = &mut self.voices[i];
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, sr);
                let menv = v.mod_env.next(0.01, dec, 0.3, rel, sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let freq = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(pb);

                // Advance 6 partial/grain phases
                for k in 0..6 {
                    let ratio = match algo {
                        0 => 1.0 + k as f32 * (0.5 + basis * 1.5),
                        1 => {
                            1.0 + (k as f32 - 2.5) * shimmer * 0.04 + seed * 0.02 * ((k & 1) as f32)
                        }
                        2 => 1.0 + k as f32 * (0.5 + seed * 2.0),
                        3 => (k as f32 + 1.0) * (1.0 + shimmer * 0.015),
                        4 => 1.0 + (k as f32) * (1.414 + seed * 1.25),
                        5 => 1.0 + (k as f32) * 0.5 * (1.0 + basis * 0.2),
                        6 => 1.0 / (1.0 + k as f32 * (0.5 + basis)),
                        7 => (k as f32 + 1.0) * if k % 2 == 0 { 1.0 } else { 0.5 },
                        _ => 1.0 + k as f32 * 0.012 * shimmer,
                    };
                    let dt = (freq * ratio / sr).clamp(1e-6, 0.45);
                    v.phases[k] = (v.phases[k] + dt).rem_euclid(1.0);
                }

                let sig = match algo {
                    // 0: Spectral Additive Harmonics
                    0 => {
                        let mut sum = 0.0;
                        for k in 0..6 {
                            let w = 1.0 / (1.0 + k as f32 * (1.2 - warp_mod * 0.8));
                            sum += ((v.phases[k] * TAU).sin()) * w;
                        }
                        sum * 0.42
                    }
                    // 1: Granular Cloud (windowed Hann-like bursts)
                    1 => {
                        let mut sum = 0.0;
                        for k in 0..6 {
                            let win =
                                0.5 - 0.5 * (v.phases[(k + 1) % 6] * TAU * (0.25 + basis)).cos();
                            sum += (v.phases[k] * TAU).sin() * win;
                        }
                        sum * 0.36
                    }
                    // 2: Phase-Modulation Swarm
                    2 => {
                        let m1 = (v.phases[1] * TAU).sin() * warp_mod * 2.4;
                        let m2 = (v.phases[2] * TAU).sin() * basis * 1.8;
                        let c1 = ((v.phases[0] + m1 * 0.18) * TAU).sin();
                        let c2 = ((v.phases[3] + m2 * 0.18) * TAU).sin();
                        (c1 + c2) * 0.55
                    }
                    // 3: Formant Choir
                    3 => {
                        let saw = 2.0 * v.phases[0] - 1.0;
                        let f_hz = (350.0 + warp_mod * 2400.0).clamp(120.0, sr * 0.4);
                        let f1 = v.formant_svf.process(saw, f_hz, 0.78, SvfMode::Bp12, sr);
                        saw * 0.3 + f1 * 0.85
                    }
                    // 4: Ring-Mod Metallic Bell
                    4 => {
                        let a = (v.phases[0] * TAU).sin();
                        let b = (v.phases[1] * TAU).sin();
                        let c = (v.phases[2] * TAU).sin();
                        (a * b * (0.5 + warp_mod * 0.5) + c * 0.4) * 0.72
                    }
                    // 5: Wavefold Fractal
                    5 => {
                        let s = (v.phases[0] * TAU).sin() + 0.4 * (v.phases[1] * TAU).sin();
                        wavefold(s * 0.7, warp_mod)
                    }
                    // 6: Sub-Harmonic Monolith
                    6 => {
                        let mut sum = 0.0;
                        for k in 0..6 {
                            sum += (v.phases[k] * TAU).sin() * (1.0 - k as f32 * 0.12);
                        }
                        sum * 0.35
                    }
                    // 7: Organ + Shimmer Octaves
                    7 => {
                        let mut sum = 0.0;
                        for k in 0..6 {
                            sum += (v.phases[k] * TAU).sin() * (0.3 + 0.7 * basis);
                        }
                        sum * 0.32
                    }
                    // 8: Filtered Noise Scape
                    _ => {
                        let nz = self.rng.next_bipolar();
                        let tone = (v.phases[0] * TAU).sin();
                        nz * (0.45 + warp_mod * 0.45) + tone * 0.4
                    }
                };

                let env_mult =
                    2.0_f32.powf((env_amt * menv * 4.0 + drift * drift_depth).clamp(-4.0, 4.5));
                let fc = (base_cut * env_mult).clamp(40.0, sr * 0.43);
                let out_v =
                    v.svf.process(sig, fc, res, SvfMode::Lp12, sr) * amp * v.velocity * 0.36;

                let (gl, gr) = stereo_pan_gains(i, 0.72);
                mix_l += out_v * gl;
                mix_r += out_v * gr;
            }

            let (cl, cr) = self
                .chorus
                .process(mix_l, mix_r, 0.42, 3.8, 0.35 + shimmer * 0.4);
            let (rl, rr) = self.reverb.process(cl, cr, 0.82, 0.22);
            let wet_l = cl * (1.0 - rev_mix * 0.35) + rl * rev_mix * 0.78;
            let wet_r = cr * (1.0 - rev_mix * 0.35) + rr * rev_mix * 0.78;

            let xl = self.sat_l.process(wet_l * master * 1.2);
            let xr = self.sat_r.process(wet_r * master * 1.2);
            out_l[s] = soft_limit(self.dc_l.process(xl));
            out_r[s] = soft_limit(self.dc_r.process(xr));
        }
    }
}

// ============================================================================
// Engine 3: SympNightCity8Engine ("org.symp.dr34mless" — "SYMP Night City-8")
// ============================================================================

pub const NIGHTCITY_PARAM_COUNT: usize = 16;
pub const NIGHTCITY_PRESET_COUNT: usize = 4;

static NIGHTCITY_PARAM_SPECS: [ParamSpec; NIGHTCITY_PARAM_COUNT] = [
    ParamSpec::new(0, "Layer Balance", "Osc", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(1, "VCO A Wave", "Osc", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(2, "VCO A Detune", "Osc", 0.0, 1.0, 0.28, "", false),
    ParamSpec::new(3, "Supersaw Detune", "Osc", 0.0, 1.0, 0.48, "", false),
    ParamSpec::new(
        4,
        "Filter A Cutoff",
        "Filter",
        40.0,
        18000.0,
        4200.0,
        "Hz",
        false,
    ),
    ParamSpec::new(
        5,
        "Filter B Cutoff",
        "Filter",
        40.0,
        18000.0,
        3200.0,
        "Hz",
        false,
    ),
    ParamSpec::new(6, "Resonance", "Filter", 0.0, 0.95, 0.25, "", false),
    ParamSpec::new(7, "Filter Env Amt", "Filter", -1.0, 1.0, 0.45, "", false),
    ParamSpec::new(8, "Amp Attack", "Env", 0.001, 3.0, 0.015, "s", false),
    ParamSpec::new(9, "Amp Decay", "Env", 0.01, 4.0, 0.55, "s", false),
    ParamSpec::new(10, "Amp Sustain", "Env", 0.0, 1.0, 0.78, "", false),
    ParamSpec::new(11, "Amp Release", "Env", 0.01, 5.0, 0.65, "s", false),
    ParamSpec::new(12, "Tape Drive", "FX", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(13, "Chorus Mix", "FX", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(14, "Shimmer Reverb", "FX", 0.0, 1.0, 0.42, "", false),
    ParamSpec::new(15, "Master Gain", "Out", 0.0, 1.0, 0.78, "", false),
];

#[derive(Clone, Copy)]
struct NightCityPreset {
    name: &'static str,
    category: &'static str,
    vals: [f32; NIGHTCITY_PARAM_COUNT],
}

static NIGHTCITY_PRESETS: [NightCityPreset; NIGHTCITY_PRESET_COUNT] = [
    NightCityPreset {
        name: "Neon Rain Pad",
        category: "Pad",
        vals: [
            0.55, 0.0, 0.34, 0.58, 3600.0, 2800.0, 0.22, 0.36, 0.240, 0.90, 0.84, 1.35, 0.32, 0.62,
            0.56, 0.78,
        ],
    },
    NightCityPreset {
        name: "Cyberpunk Brass",
        category: "Brass",
        vals: [
            0.48, 0.0, 0.26, 0.44, 2400.0, 2100.0, 0.30, 0.62, 0.035, 0.48, 0.74, 0.42, 0.45, 0.44,
            0.35, 0.80,
        ],
    },
    NightCityPreset {
        name: "Midnight Sub Lead",
        category: "Lead",
        vals: [
            0.35, 1.0, 0.20, 0.32, 5400.0, 4600.0, 0.36, 0.48, 0.005, 0.32, 0.82, 0.28, 0.52, 0.32,
            0.28, 0.80,
        ],
    },
    NightCityPreset {
        name: "Chrome Arp Keys",
        category: "Keys",
        vals: [
            0.62, 2.0, 0.18, 0.40, 4800.0, 3900.0, 0.28, 0.58, 0.003, 0.38, 0.28, 0.45, 0.24, 0.48,
            0.46, 0.78,
        ],
    },
];

#[derive(Clone, Copy)]
struct NightCityVoice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    vco_a1: BlepOsc,
    vco_a2: BlepOsc,
    saw_b: [BlepOsc; 5],
    amp_env: Adsr,
    filt_env: Adsr,
    svf_a: CytomicSvf,
    ladder_b: LadderFilter,
}

impl NightCityVoice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 1.0,
            age: 0,
            vco_a1: BlepOsc::new(),
            vco_a2: BlepOsc::new(),
            saw_b: [BlepOsc::new(); 5],
            amp_env: Adsr::new(),
            filt_env: Adsr::new(),
            svf_a: CytomicSvf::new(),
            ladder_b: LadderFilter::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.vco_a1.reset(0.0);
        self.vco_a2.reset(0.0);
        for o in &mut self.saw_b {
            o.reset(0.0);
        }
        self.amp_env.reset();
        self.filt_env.reset();
        self.svf_a.clear();
        self.ladder_b.clear();
    }
}

/// 8-voice dual-layer cyberpunk night-city synth.
#[derive(Clone)]
pub struct SympNightCity8Engine {
    sr: f32,
    params: [f32; NIGHTCITY_PARAM_COUNT],
    smooth: [Smoother; NIGHTCITY_PARAM_COUNT],
    voices: [NightCityVoice; POLY_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    rng: DetRng,
    chorus: StereoChorus,
    reverb: Box<PlateReverb>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympNightCity8Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; NIGHTCITY_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); NIGHTCITY_PARAM_COUNT];
        for i in 0..NIGHTCITY_PARAM_COUNT {
            params[i] = NIGHTCITY_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [NightCityVoice::new(); POLY_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            rng: DetRng::new(0xD34B_1E55_0008_0001),
            chorus: StereoChorus::new(sr),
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
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        let s0 = (self.rng.next_bipolar() * 0.5 + 0.5) * 0.3;
        v.vco_a1.reset(s0);
        v.vco_a2.reset((s0 + 0.41).rem_euclid(1.0));
        for (k, o) in v.saw_b.iter_mut().enumerate() {
            o.reset((s0 + k as f32 * 0.19).rem_euclid(1.0));
        }
        v.svf_a.clear();
        v.ladder_b.clear();
        v.amp_env.gate_on();
        v.filt_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
                v.filt_env.gate_off();
            }
        }
    }
}

impl SympInstrument for SympNightCity8Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.dr34mless"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Night City-8"
    }

    fn category(&self) -> &'static str {
        "Hybrid Poly"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &NIGHTCITY_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < NIGHTCITY_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < NIGHTCITY_PARAM_COUNT {
            let v = NIGHTCITY_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        NIGHTCITY_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(NIGHTCITY_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: NIGHTCITY_PRESETS[idx].name,
            category: NIGHTCITY_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(NIGHTCITY_PRESET_COUNT - 1);
        let vals = NIGHTCITY_PRESETS[idx].vals;
        for i in 0..NIGHTCITY_PARAM_COUNT {
            let v = NIGHTCITY_PARAM_SPECS[i].clamp(vals[i]);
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
        self.rng = DetRng::new(0xD34B_1E55_0008_0001);
        self.chorus.clear();
        self.reverb.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..NIGHTCITY_PARAM_COUNT {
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

            let bal = self.smooth[0].next();
            let wave_a = self.params[1].round() as u8;
            let det_a = self.smooth[2].next();
            let det_b = self.smooth[3].next();
            let cut_a = self.smooth[4].next();
            let cut_b = self.smooth[5].next();
            let res = self.smooth[6].next();
            let env_amt = self.smooth[7].next();
            let atk = self.smooth[8].next();
            let dec = self.smooth[9].next();
            let sus = self.smooth[10].next();
            let rel = self.smooth[11].next();
            let tape = self.smooth[12].next();
            let chorus_mix = self.smooth[13].next();
            let rev_mix = self.smooth[14].next();
            let master = self.smooth[15].next();

            let mut mix_l = 0.0_f32;
            let mut mix_r = 0.0_f32;
            let sr = self.sr;
            let pb = self.pitch_bend_semi;
            let saw_spread = [-26.0_f32, -11.0, 0.0, 12.0, 27.0];

            for i in 0..POLY_VOICES {
                let v = &mut self.voices[i];
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, sr);
                let fenv = v
                    .filt_env
                    .next(atk * 0.7, dec * 0.9, sus * 0.5, rel * 0.8, sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let freq = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(pb);
                // Layer A: Dual VCO + 12dB SVF
                let (a1, _) = v.vco_a1.next_wave(freq, sr, wave_a, 0.45);
                let (a2, _) =
                    v.vco_a2
                        .next_wave(freq * cents_ratio(det_a * 28.0), sr, wave_a, 0.55);
                let layer_a_raw = (a1 + a2) * 0.5;

                // Layer B: 5-osc Supersaw + 24dB Ladder
                let mut sum_b = 0.0;
                for (k, &off) in saw_spread.iter().enumerate() {
                    let f = freq * cents_ratio(off * det_b * 1.4);
                    let (y, _) = v.saw_b[k].next_wave(f, sr, 0, 0.5);
                    sum_b += y * if k == 2 { 1.0 } else { 0.72 };
                }
                let layer_b_raw = sum_b * 0.30;

                let env_mult =
                    2.0_f32.powf((env_amt * fenv * 4.5 + self.mod_wheel * 1.5).clamp(-4.0, 5.0));
                let fa = v.svf_a.process(
                    layer_a_raw,
                    (cut_a * env_mult).clamp(40.0, sr * 0.43),
                    res,
                    SvfMode::Lp12,
                    sr,
                );
                let fb = v.ladder_b.process(
                    layer_b_raw,
                    (cut_b * env_mult).clamp(40.0, sr * 0.43),
                    res,
                    2,
                    tape * 0.6,
                    sr,
                );

                let voice_sig = (fa * (1.0 - bal) + fb * bal) * amp * v.velocity * 0.38;
                let (gl, gr) = stereo_pan_gains(i, 0.65);
                mix_l += voice_sig * gl;
                mix_r += voice_sig * gr;
            }

            let tape_drv = 1.0 + tape * 1.8;
            let tl = fast_tanh_pade(mix_l * tape_drv);
            let tr = fast_tanh_pade(mix_r * tape_drv);

            let (cl, cr) = self.chorus.process(tl, tr, 0.55, 3.6, chorus_mix);
            let (rl, rr) = self.reverb.process(cl, cr, 0.76, 0.24);
            let wet_l = cl * (1.0 - rev_mix * 0.3) + rl * rev_mix * 0.65;
            let wet_r = cr * (1.0 - rev_mix * 0.3) + rr * rev_mix * 0.65;

            let xl = self.sat_l.process(wet_l * master * 1.15);
            let xr = self.sat_r.process(wet_r * master * 1.15);
            out_l[s] = soft_limit(self.dc_l.process(xl));
            out_r[s] = soft_limit(self.dc_r.process(xr));
        }
    }
}

// ============================================================================
// Engine 4: SympPulse98Engine ("org.symp.schultz" — "SYMP Pulse-98")
// ============================================================================

pub const PULSE98_PARAM_COUNT: usize = 16;
pub const PULSE98_PRESET_COUNT: usize = 4;

static PULSE98_PARAM_SPECS: [ParamSpec; PULSE98_PARAM_COUNT] = [
    ParamSpec::new(0, "Osc 1-2 Mode", "Osc", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(1, "Osc 2 Semi", "Osc", -24.0, 24.0, 0.0, "st", true),
    ParamSpec::new(2, "Osc 3 Sub/Det", "Osc", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(3, "Pulse Width", "Osc", 0.08, 0.92, 0.38, "", false),
    ParamSpec::new(4, "Glide Time", "Osc", 0.0, 0.5, 0.03, "s", false),
    ParamSpec::new(5, "Cutoff", "Filter", 35.0, 18000.0, 1800.0, "Hz", false),
    ParamSpec::new(6, "Resonance", "Filter", 0.0, 0.95, 0.34, "", false),
    ParamSpec::new(7, "Filter Env Amt", "Filter", -1.0, 1.0, 0.65, "", false),
    ParamSpec::new(8, "Amp Attack", "Env", 0.001, 2.0, 0.004, "s", false),
    ParamSpec::new(9, "Amp Decay", "Env", 0.01, 3.0, 0.35, "s", false),
    ParamSpec::new(10, "Amp Sustain", "Env", 0.0, 1.0, 0.62, "", false),
    ParamSpec::new(11, "Amp Release", "Env", 0.01, 3.0, 0.22, "s", false),
    ParamSpec::new(12, "Bass Boost", "FX", 0.0, 12.0, 4.5, "dB", false),
    ParamSpec::new(13, "Analog Drive", "FX", 0.0, 1.0, 0.42, "", false),
    ParamSpec::new(14, "Chorus Mix", "FX", 0.0, 1.0, 0.24, "", false),
    ParamSpec::new(15, "Master Gain", "Out", 0.0, 1.0, 0.80, "", false),
];

#[derive(Clone, Copy)]
struct Pulse98Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; PULSE98_PARAM_COUNT],
}

static PULSE98_PRESETS: [Pulse98Preset; PULSE98_PRESET_COUNT] = [
    Pulse98Preset {
        name: "Subwoofer 98 Bass",
        category: "Bass",
        vals: [
            0.0, -12.0, 0.68, 0.42, 0.02, 780.0, 0.38, 0.72, 0.002, 0.28, 0.54, 0.16, 7.5, 0.52,
            0.18, 0.82,
        ],
    },
    Pulse98Preset {
        name: "Sync Highway Lead",
        category: "Lead",
        vals: [
            1.0, 7.0, 0.35, 0.28, 0.05, 3600.0, 0.44, 0.55, 0.004, 0.40, 0.78, 0.25, 2.5, 0.45,
            0.32, 0.80,
        ],
    },
    Pulse98Preset {
        name: "CrossMod Acid",
        category: "Bass",
        vals: [
            2.0, 12.0, 0.40, 0.20, 0.01, 920.0, 0.74, 0.82, 0.002, 0.22, 0.32, 0.14, 4.0, 0.65,
            0.12, 0.80,
        ],
    },
    Pulse98Preset {
        name: "PWM Cruiser Pad",
        category: "Lead",
        vals: [
            0.0, 0.0, 0.55, 0.62, 0.08, 2800.0, 0.26, 0.42, 0.025, 0.60, 0.80, 0.45, 3.0, 0.25,
            0.55, 0.78,
        ],
    },
];

/// Car-stereo-inspired 3-VCO analog mono synth.
#[derive(Clone)]
pub struct SympPulse98Engine {
    sr: f32,
    params: [f32; PULSE98_PARAM_COUNT],
    smooth: [Smoother; PULSE98_PARAM_COUNT],
    active: bool,
    note: u8,
    velocity: f32,
    current_hz: f32,
    target_hz: f32,
    osc1: BlepOsc,
    osc2: BlepOsc,
    osc3: BlepOsc,
    amp_env: Adsr,
    filt_env: Adsr,
    ladder: LadderFilter,
    bass_svf: CytomicSvf,
    chorus: StereoChorus,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympPulse98Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; PULSE98_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); PULSE98_PARAM_COUNT];
        for i in 0..PULSE98_PARAM_COUNT {
            params[i] = PULSE98_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            active: false,
            note: 48,
            velocity: 1.0,
            current_hz: midi_note_to_hz(48.0),
            target_hz: midi_note_to_hz(48.0),
            osc1: BlepOsc::new(),
            osc2: BlepOsc::new(),
            osc3: BlepOsc::new(),
            amp_env: Adsr::new(),
            filt_env: Adsr::new(),
            ladder: LadderFilter::new(),
            bass_svf: CytomicSvf::new(),
            chorus: StereoChorus::new(sr),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
        };
        engine.load_preset(0);
        engine
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let was_active = self.active && self.amp_env.is_active();
        self.active = true;
        self.note = note;
        self.velocity = velocity.clamp(0.05, 1.0);
        self.target_hz = midi_note_to_hz(f32::from(note));
        if !was_active {
            self.current_hz = self.target_hz;
            self.osc1.reset(0.0);
            self.osc2.reset(0.15);
            self.osc3.reset(0.0);
            self.ladder.clear();
        }
        self.amp_env.gate_on();
        self.filt_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        if self.active && self.note == note {
            self.amp_env.gate_off();
            self.filt_env.gate_off();
        }
    }
}

impl SympInstrument for SympPulse98Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.schultz"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Pulse-98"
    }

    fn category(&self) -> &'static str {
        "Analog Mono"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &PULSE98_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < PULSE98_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < PULSE98_PARAM_COUNT {
            let v = PULSE98_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        PULSE98_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(PULSE98_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: PULSE98_PRESETS[idx].name,
            category: PULSE98_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(PULSE98_PRESET_COUNT - 1);
        let vals = PULSE98_PRESETS[idx].vals;
        for i in 0..PULSE98_PARAM_COUNT {
            let v = PULSE98_PARAM_SPECS[i].clamp(vals[i]);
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
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }

    fn reset(&mut self) {
        self.active = false;
        self.osc1.reset(0.0);
        self.osc2.reset(0.0);
        self.osc3.reset(0.0);
        self.amp_env.reset();
        self.filt_env.reset();
        self.ladder.clear();
        self.bass_svf.clear();
        self.chorus.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..PULSE98_PARAM_COUNT {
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
                    SympEventKind::PitchBend { semitones } => {
                        self.target_hz =
                            midi_note_to_hz(f32::from(self.note)) * semitones_ratio(semitones);
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let mode = self.params[0].round() as u8;
            let osc2_semi = self.params[1].round();
            let osc3_mix = self.smooth[2].next();
            let pw = self.smooth[3].next();
            let glide_s = self.smooth[4].next();
            let base_cut = self.smooth[5].next();
            let res = self.smooth[6].next();
            let env_amt = self.smooth[7].next();
            let atk = self.smooth[8].next();
            let dec = self.smooth[9].next();
            let sus = self.smooth[10].next();
            let rel = self.smooth[11].next();
            let bass_db = self.smooth[12].next();
            let drive = self.smooth[13].next();
            let chorus_mix = self.smooth[14].next();
            let master = self.smooth[15].next();

            let amp = self.amp_env.next(atk, dec, sus, rel, self.sr);
            let fenv = self
                .filt_env
                .next(atk * 0.5, dec * 0.85, sus * 0.4, rel * 0.7, self.sr);
            if !self.amp_env.is_active() {
                self.active = false;
            }

            let mut mono = 0.0_f32;
            if self.active {
                let g_c = if glide_s <= 0.001 {
                    1.0
                } else {
                    exp_coeff(glide_s * 0.35, self.sr)
                };
                self.current_hz += g_c * (self.target_hz - self.current_hz);
                let f1 = self.current_hz;
                let f2 = f1 * semitones_ratio(osc2_semi) * cents_ratio(6.5);
                let f3 = f1 * 0.5;

                let (y1, wrapped1) = self.osc1.next_wave(f1, self.sr, 1, pw);
                let (mut y2, _) = self.osc2.next_wave(f2, self.sr, 0, 0.5);
                if (mode == 1 || mode == 3) && wrapped1 {
                    self.osc2.reset(0.0);
                }
                if mode == 2 || mode == 3 {
                    y2 = (y2 + y1 * 0.65).clamp(-1.5, 1.5);
                }
                let (y3, _) = self.osc3.next_wave(f3, self.sr, 1, 0.5);

                let osc_mix = y1 * 0.45 + y2 * 0.45 + y3 * osc3_mix * 0.55;
                let env_mult = 2.0_f32.powf((env_amt * fenv * 5.0).clamp(-4.0, 5.5));
                let fc = (base_cut * env_mult).clamp(35.0, self.sr * 0.43);
                let filtered = self.ladder.process(osc_mix, fc, res, 2, drive, self.sr);

                let low_shelf =
                    self.bass_svf
                        .process(filtered, 110.0, 0.707, SvfMode::Lp12, self.sr);
                let bass_gain = 10.0_f32.powf(bass_db * 0.05) - 1.0;
                mono = (filtered + low_shelf * bass_gain * 0.55) * amp * self.velocity * 0.65;
            }

            let (cl, cr) = self.chorus.process(mono, mono, 0.75, 2.8, chorus_mix);
            let xl = self.sat_l.process(cl * master * 1.15);
            let xr = self.sat_r.process(cr * master * 1.15);
            out_l[s] = soft_limit(self.dc_l.process(xl));
            out_r[s] = soft_limit(self.dc_r.process(xr));
        }
    }
}

// ============================================================================
// Engine 5: SympProphet12Engine ("org.symp.problem12" — "SYMP Parable-12")
// ============================================================================

pub const PROPHET12_PARAM_COUNT: usize = 17;
pub const PROPHET12_PRESET_COUNT: usize = 4;

static PROPHET12_PARAM_SPECS: [ParamSpec; PROPHET12_PARAM_COUNT] = [
    ParamSpec::new(0, "Osc 1-2 Wave", "Osc", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(1, "Osc 3-4 Wave", "Osc", 0.0, 3.0, 1.0, "", true),
    ParamSpec::new(2, "Linear FM", "Osc", 0.0, 1.0, 0.22, "", false),
    ParamSpec::new(3, "AM / Ring", "Osc", 0.0, 1.0, 0.15, "", false),
    ParamSpec::new(4, "Tuned Feedback", "Osc", 0.0, 0.92, 0.28, "", false),
    ParamSpec::new(5, "Character", "Tone", -1.0, 1.0, 0.15, "", false),
    ParamSpec::new(
        6,
        "LPF Cutoff",
        "Filter",
        40.0,
        18000.0,
        4400.0,
        "Hz",
        false,
    ),
    ParamSpec::new(7, "LPF Res", "Filter", 0.0, 0.95, 0.28, "", false),
    ParamSpec::new(8, "HPF Cutoff", "Filter", 20.0, 4000.0, 80.0, "Hz", false),
    ParamSpec::new(9, "Filter Env Amt", "Filter", -1.0, 1.0, 0.45, "", false),
    ParamSpec::new(10, "Amp Attack", "Env", 0.001, 3.0, 0.012, "s", false),
    ParamSpec::new(11, "Amp Decay", "Env", 0.01, 4.0, 0.55, "s", false),
    ParamSpec::new(12, "Amp Sustain", "Env", 0.0, 1.0, 0.72, "", false),
    ParamSpec::new(13, "Amp Release", "Env", 0.01, 5.0, 0.60, "s", false),
    ParamSpec::new(14, "Delay Time", "FX", 20.0, 320.0, 195.0, "ms", false),
    ParamSpec::new(15, "Delay Mix", "FX", 0.0, 1.0, 0.32, "", false),
    ParamSpec::new(16, "Master Gain", "Out", 0.0, 1.0, 0.78, "", false),
];

#[derive(Clone, Copy)]
struct Prophet12Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; PROPHET12_PARAM_COUNT],
}

static PROPHET12_PRESETS: [Prophet12Preset; PROPHET12_PRESET_COUNT] = [
    Prophet12Preset {
        name: "Hybrid Girth Brass",
        category: "Brass",
        vals: [
            0.0, 2.0, 0.18, 0.12, 0.34, -0.45, 2800.0, 0.30, 65.0, 0.58, 0.035, 0.48, 0.74, 0.42,
            180.0, 0.28, 0.80,
        ],
    },
    Prophet12Preset {
        name: "Airy FM Pluck",
        category: "Pluck",
        vals: [
            3.0, 0.0, 0.52, 0.25, 0.15, 0.65, 5800.0, 0.22, 160.0, 0.62, 0.002, 0.36, 0.22, 0.45,
            240.0, 0.44, 0.78,
        ],
    },
    Prophet12Preset {
        name: "Tuned Feedback Pad",
        category: "Pad",
        vals: [
            1.0, 3.0, 0.24, 0.30, 0.64, 0.20, 3400.0, 0.38, 110.0, 0.32, 0.280, 1.10, 0.82, 1.35,
            275.0, 0.48, 0.76,
        ],
    },
    Prophet12Preset {
        name: "4-Osc Analog Lead",
        category: "Lead",
        vals: [
            0.0, 0.0, 0.10, 0.08, 0.22, -0.25, 4800.0, 0.34, 90.0, 0.48, 0.005, 0.30, 0.80, 0.25,
            160.0, 0.26, 0.80,
        ],
    },
];

#[derive(Clone, Copy)]
struct Prophet12Voice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    oscs: [BlepOsc; 4],
    fb_sample: f32,
    amp_env: Adsr,
    filt_env: Adsr,
    lpf: LadderFilter,
    hpf: CytomicSvf,
    char_svf: CytomicSvf,
}

impl Prophet12Voice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 1.0,
            age: 0,
            oscs: [BlepOsc::new(); 4],
            fb_sample: 0.0,
            amp_env: Adsr::new(),
            filt_env: Adsr::new(),
            lpf: LadderFilter::new(),
            hpf: CytomicSvf::new(),
            char_svf: CytomicSvf::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        for o in &mut self.oscs {
            o.reset(0.0);
        }
        self.fb_sample = 0.0;
        self.amp_env.reset();
        self.filt_env.reset();
        self.lpf.clear();
        self.hpf.clear();
        self.char_svf.clear();
    }
}

/// 8-voice 4-oscillator hybrid polysynth.
#[derive(Clone)]
pub struct SympProphet12Engine {
    sr: f32,
    params: [f32; PROPHET12_PARAM_COUNT],
    smooth: [Smoother; PROPHET12_PARAM_COUNT],
    voices: [Prophet12Voice; POLY_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    rng: DetRng,
    delay: Box<StereoPingPongDelay>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympProphet12Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; PROPHET12_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); PROPHET12_PARAM_COUNT];
        for i in 0..PROPHET12_PARAM_COUNT {
            params[i] = PROPHET12_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [Prophet12Voice::new(); POLY_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            rng: DetRng::new(0x1212_9876_0005_0001),
            delay: Box::new(StereoPingPongDelay::new(sr)),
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
        for (k, o) in v.oscs.iter_mut().enumerate() {
            let p = (self.rng.next_bipolar() * 0.5 + 0.5 + k as f32 * 0.23).rem_euclid(1.0);
            o.reset(p);
        }
        v.fb_sample = 0.0;
        v.lpf.clear();
        v.hpf.clear();
        v.char_svf.clear();
        v.amp_env.gate_on();
        v.filt_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
                v.filt_env.gate_off();
            }
        }
    }
}

impl SympInstrument for SympProphet12Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.problem12"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Parable-12"
    }

    fn category(&self) -> &'static str {
        "Hybrid Poly"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &PROPHET12_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < PROPHET12_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < PROPHET12_PARAM_COUNT {
            let v = PROPHET12_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        PROPHET12_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(PROPHET12_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: PROPHET12_PRESETS[idx].name,
            category: PROPHET12_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(PROPHET12_PRESET_COUNT - 1);
        let vals = PROPHET12_PRESETS[idx].vals;
        for i in 0..PROPHET12_PARAM_COUNT {
            let v = PROPHET12_PARAM_SPECS[i].clamp(vals[i]);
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
        self.rng = DetRng::new(0x1212_9876_0005_0001);
        self.delay.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..PROPHET12_PARAM_COUNT {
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

            let w12 = self.params[0].round() as u8;
            let w34 = self.params[1].round() as u8;
            let fm_amt = self.smooth[2].next();
            let am_amt = self.smooth[3].next();
            let fb_amt = self.smooth[4].next();
            let char_val = self.smooth[5].next();
            let lpf_cut = self.smooth[6].next();
            let lpf_res = self.smooth[7].next();
            let hpf_cut = self.smooth[8].next();
            let env_amt = self.smooth[9].next();
            let atk = self.smooth[10].next();
            let dec = self.smooth[11].next();
            let sus = self.smooth[12].next();
            let rel = self.smooth[13].next();
            let dly_ms = self.smooth[14].next();
            let dly_mix = self.smooth[15].next();
            let master = self.smooth[16].next();

            let mut mix_l = 0.0_f32;
            let mut mix_r = 0.0_f32;
            let sr = self.sr;
            let pb = self.pitch_bend_semi;

            for i in 0..POLY_VOICES {
                let v = &mut self.voices[i];
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, sr);
                let fenv = v
                    .filt_env
                    .next(atk * 0.6, dec * 0.9, sus * 0.45, rel * 0.8, sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let freq = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(pb);
                let (y3, _) = v.oscs[2].next_wave(freq * 2.0 * cents_ratio(5.0), sr, w34, 0.5);
                let (y4, _) = v.oscs[3].next_wave(freq * 0.5 * cents_ratio(-6.0), sr, w34, 0.45);
                let fm_freq1 = (freq * (1.0 + y3 * fm_amt * 1.4)).clamp(20.0, sr * 0.44);
                let fm_freq2 =
                    (freq * cents_ratio(9.0) * (1.0 + y4 * fm_amt * 1.1)).clamp(20.0, sr * 0.44);
                let (y1, _) = v.oscs[0].next_wave(fm_freq1, sr, w12, 0.48);
                let (y2, _) = v.oscs[1].next_wave(fm_freq2, sr, w12, 0.52);

                let ring = y1 * y3;
                let osc_sum = (y1 + y2 + y3 * 0.7 + y4 * 0.7) * 0.28 * (1.0 - am_amt * 0.45)
                    + ring * am_amt * 0.55;
                let with_fb = fast_tanh_pade(osc_sum + v.fb_sample * fb_amt * 0.75);

                // Character: <0 Girth (low-end saturation), >0 Air (high-shelf exciter)
                let shaped = if char_val < 0.0 {
                    let g = -char_val;
                    let lo = v.char_svf.process(with_fb, 260.0, 0.5, SvfMode::Lp12, sr);
                    with_fb + fast_tanh_pade(lo * (1.0 + g * 2.0)) * g * 0.5
                } else {
                    let hi = v.char_svf.process(with_fb, 3400.0, 0.5, SvfMode::Hp12, sr);
                    with_fb + hi * char_val * 0.75
                };

                let env_mult =
                    2.0_f32.powf((env_amt * fenv * 4.5 + self.mod_wheel * 1.4).clamp(-4.0, 5.0));
                let fc = (lpf_cut * env_mult).clamp(40.0, sr * 0.43);
                let lp = v.lpf.process(shaped, fc, lpf_res, 2, 0.18, sr);
                let hp = v.hpf.process(lp, hpf_cut, 0.55, SvfMode::Hp12, sr);
                v.fb_sample = hp.clamp(-1.5, 1.5);

                let voice_out = hp * amp * v.velocity * 0.40;
                let (gl, gr) = stereo_pan_gains(i, 0.60);
                mix_l += voice_out * gl;
                mix_r += voice_out * gr;
            }

            let (dl, dr) = self.delay.process(mix_l, mix_r, dly_ms, 0.46, dly_mix);
            let xl = self.sat_l.process(dl * master * 1.15);
            let xr = self.sat_r.process(dr * master * 1.15);
            out_l[s] = soft_limit(self.dc_l.process(xl));
            out_r[s] = soft_limit(self.dc_r.process(xr));
        }
    }
}

// ============================================================================
// Engine 6: SympWaveMEngine ("org.symp.unfassbar" — "SYMP Wave-M")
// ============================================================================

pub const WAVEM_PARAM_COUNT: usize = 16;
pub const WAVEM_PRESET_COUNT: usize = 4;

static WAVEM_PARAM_SPECS: [ParamSpec; WAVEM_PARAM_COUNT] = [
    ParamSpec::new(0, "Wavetable 1", "Osc", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(1, "Wave 1 Pos", "Osc", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(2, "Wavetable 2", "Osc", 0.0, 3.0, 2.0, "", true),
    ParamSpec::new(3, "Wave 2 Pos", "Osc", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(4, "Wave Env -> Pos", "Osc", 0.0, 1.0, 0.42, "", false),
    ParamSpec::new(5, "ASIC Bit-Crush", "Tone", 0.0, 1.0, 0.18, "", false),
    ParamSpec::new(
        6,
        "LPF Cutoff",
        "Filter",
        40.0,
        18000.0,
        3800.0,
        "Hz",
        false,
    ),
    ParamSpec::new(7, "LPF Resonance", "Filter", 0.0, 0.95, 0.30, "", false),
    ParamSpec::new(8, "Filter Env Amt", "Filter", -1.0, 1.0, 0.48, "", false),
    ParamSpec::new(9, "Amp Attack", "Env", 0.001, 3.0, 0.01, "s", false),
    ParamSpec::new(10, "Amp Decay", "Env", 0.01, 4.0, 0.65, "s", false),
    ParamSpec::new(11, "Amp Sustain", "Env", 0.0, 1.0, 0.68, "", false),
    ParamSpec::new(12, "Amp Release", "Env", 0.01, 5.0, 0.55, "s", false),
    ParamSpec::new(13, "Chorus Mix", "FX", 0.0, 1.0, 0.36, "", false),
    ParamSpec::new(14, "Delay Mix", "FX", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(15, "Master Gain", "Out", 0.0, 1.0, 0.78, "", false),
];

#[derive(Clone, Copy)]
struct WaveMPreset {
    name: &'static str,
    category: &'static str,
    vals: [f32; WAVEM_PARAM_COUNT],
}

static WAVEM_PRESETS: [WaveMPreset; WAVEM_PRESET_COUNT] = [
    WaveMPreset {
        name: "Microwave Glass Choir",
        category: "Pad",
        vals: [
            1.0, 0.25, 0.0, 0.60, 0.55, 0.22, 4200.0, 0.28, 0.42, 0.180, 0.95, 0.78, 1.15, 0.52,
            0.38, 0.78,
        ],
    },
    WaveMPreset {
        name: "ASIC 8-Bit Bass",
        category: "Bass",
        vals: [
            2.0, 0.45, 3.0, 0.52, 0.62, 0.55, 1100.0, 0.44, 0.72, 0.002, 0.28, 0.46, 0.18, 0.16,
            0.14, 0.82,
        ],
    },
    WaveMPreset {
        name: "PPG Metallic Bell",
        category: "Keys",
        vals: [
            0.0, 0.15, 1.0, 0.42, 0.75, 0.25, 6800.0, 0.20, 0.48, 0.002, 0.85, 0.22, 1.10, 0.38,
            0.42, 0.78,
        ],
    },
    WaveMPreset {
        name: "Digital Horizon Sweeper",
        category: "Lead",
        vals: [
            3.0, 0.30, 2.0, 0.48, 0.68, 0.15, 3200.0, 0.36, 0.58, 0.006, 0.42, 0.74, 0.36, 0.42,
            0.32, 0.80,
        ],
    },
];

#[derive(Clone, Copy)]
struct WaveMVoice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    osc1: BlepOsc,
    osc2: BlepOsc,
    amp_env: Adsr,
    wave_env: Adsr,
    lpf: LadderFilter,
}

impl WaveMVoice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 1.0,
            age: 0,
            osc1: BlepOsc::new(),
            osc2: BlepOsc::new(),
            amp_env: Adsr::new(),
            wave_env: Adsr::new(),
            lpf: LadderFilter::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.osc1.reset(0.0);
        self.osc2.reset(0.0);
        self.amp_env.reset();
        self.wave_env.reset();
        self.lpf.clear();
    }
}

/// 8-voice classic microwave-style dual-wavetable + 24dB analog LPF + ASIC bit-reduction.
#[derive(Clone)]
pub struct SympWaveMEngine {
    sr: f32,
    params: [f32; WAVEM_PARAM_COUNT],
    smooth: [Smoother; WAVEM_PARAM_COUNT],
    voices: [WaveMVoice; POLY_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    rng: DetRng,
    chorus: StereoChorus,
    delay: Box<StereoPingPongDelay>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympWaveMEngine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; WAVEM_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); WAVEM_PARAM_COUNT];
        for i in 0..WAVEM_PARAM_COUNT {
            params[i] = WAVEM_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [WaveMVoice::new(); POLY_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            rng: DetRng::new(0x09FA_55BA_0006_0001),
            chorus: StereoChorus::new(sr),
            delay: Box::new(StereoPingPongDelay::new(sr)),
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
        let s = (self.rng.next_bipolar() * 0.5 + 0.5) * 0.25;
        v.osc1.reset(s);
        v.osc2.reset((s + 0.33).rem_euclid(1.0));
        v.lpf.clear();
        v.amp_env.gate_on();
        v.wave_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
                v.wave_env.gate_off();
            }
        }
    }
}

impl SympInstrument for SympWaveMEngine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.unfassbar"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Wave-M"
    }

    fn category(&self) -> &'static str {
        "Wavetable"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &WAVEM_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < WAVEM_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < WAVEM_PARAM_COUNT {
            let v = WAVEM_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        WAVEM_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(WAVEM_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: WAVEM_PRESETS[idx].name,
            category: WAVEM_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(WAVEM_PRESET_COUNT - 1);
        let vals = WAVEM_PRESETS[idx].vals;
        for i in 0..WAVEM_PARAM_COUNT {
            let v = WAVEM_PARAM_SPECS[i].clamp(vals[i]);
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
        self.rng = DetRng::new(0x09FA_55BA_0006_0001);
        self.chorus.clear();
        self.delay.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..WAVEM_PARAM_COUNT {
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

            let wt1 = self.params[0].round() as u8;
            let pos1 = self.smooth[1].next();
            let wt2 = self.params[2].round() as u8;
            let pos2 = self.smooth[3].next();
            let w_env_amt = self.smooth[4].next();
            let crush = self.smooth[5].next();
            let lpf_cut = self.smooth[6].next();
            let lpf_res = self.smooth[7].next();
            let env_amt = self.smooth[8].next();
            let atk = self.smooth[9].next();
            let dec = self.smooth[10].next();
            let sus = self.smooth[11].next();
            let rel = self.smooth[12].next();
            let chorus_mix = self.smooth[13].next();
            let delay_mix = self.smooth[14].next();
            let master = self.smooth[15].next();

            let mut mix_l = 0.0_f32;
            let mut mix_r = 0.0_f32;
            let sr = self.sr;
            let pb = self.pitch_bend_semi;
            let quant_steps = 256.0 * (1.0 - crush * 0.92).max(0.06);

            for i in 0..POLY_VOICES {
                let v = &mut self.voices[i];
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, sr);
                let wenv = v
                    .wave_env
                    .next(atk * 0.7, dec * 1.1, sus * 0.4, rel * 0.8, sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let freq = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(pb);
                let (p1, _, _) = v.osc1.advance(freq, sr);
                let (p2, _, _) = v.osc2.advance(freq * cents_ratio(8.0), sr);

                let mpos1 = (pos1 + wenv * w_env_amt * 0.65 + self.mod_wheel * 0.2).clamp(0.0, 1.0);
                let mpos2 = (pos2 + wenv * w_env_amt * 0.55).clamp(0.0, 1.0);
                let raw_wt =
                    (eval_wavetable(wt1, mpos1, p1) + eval_wavetable(wt2, mpos2, p2)) * 0.5;

                // ASIC bit-reduction / quantization
                let crushed = if crush > 0.01 {
                    (raw_wt * quant_steps).round() / quant_steps
                } else {
                    raw_wt
                };

                let env_mult = 2.0_f32.powf((env_amt * wenv * 4.5).clamp(-4.0, 5.0));
                let fc = (lpf_cut * env_mult).clamp(40.0, sr * 0.43);
                let filtered = v.lpf.process(crushed, fc, lpf_res, 2, 0.22, sr);

                let voice_out = filtered * amp * v.velocity * 0.40;
                let (gl, gr) = stereo_pan_gains(i, 0.60);
                mix_l += voice_out * gl;
                mix_r += voice_out * gr;
            }

            let (cl, cr) = self.chorus.process(mix_l, mix_r, 0.60, 3.0, chorus_mix);
            let (dl, dr) = self.delay.process(cl, cr, 225.0, 0.44, delay_mix);

            let xl = self.sat_l.process(dl * master * 1.15);
            let xr = self.sat_r.process(dr * master * 1.15);
            out_l[s] = soft_limit(self.dc_l.process(xl));
            out_r[s] = soft_limit(self.dc_r.process(xr));
        }
    }
}

// ============================================================================
// Engine 7: SympKyra2Engine ("org.symp.kirre" — "SYMP Kira-2")
// ============================================================================

pub const KYRA2_PARAM_COUNT: usize = 16;
pub const KYRA2_PRESET_COUNT: usize = 4;

static KYRA2_PARAM_SPECS: [ParamSpec; KYRA2_PARAM_COUNT] = [
    ParamSpec::new(0, "Group A Mode", "Osc", 0.0, 3.0, 1.0, "", true),
    ParamSpec::new(1, "Group B Mode", "Osc", 0.0, 3.0, 2.0, "", true),
    ParamSpec::new(2, "Group Mix", "Osc", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(3, "Detune Spread", "Osc", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(4, "Filter Mode", "Filter", 0.0, 2.0, 2.0, "", true),
    ParamSpec::new(5, "Cutoff", "Filter", 40.0, 18000.0, 4200.0, "Hz", false),
    ParamSpec::new(6, "Resonance", "Filter", 0.0, 0.95, 0.28, "", false),
    ParamSpec::new(7, "Filter Env Amt", "Filter", -1.0, 1.0, 0.45, "", false),
    ParamSpec::new(8, "Amp Attack", "Env", 0.001, 3.0, 0.01, "s", false),
    ParamSpec::new(9, "Amp Decay", "Env", 0.01, 4.0, 0.48, "s", false),
    ParamSpec::new(10, "Amp Sustain", "Env", 0.0, 1.0, 0.76, "", false),
    ParamSpec::new(11, "Amp Release", "Env", 0.01, 5.0, 0.55, "s", false),
    ParamSpec::new(12, "LFO Rate", "Mod", 0.08, 16.0, 2.2, "Hz", false),
    ParamSpec::new(13, "LFO Depth", "Mod", 0.0, 1.0, 0.16, "", false),
    ParamSpec::new(14, "Stereo FX Bus", "FX", 0.0, 1.0, 0.44, "", false),
    ParamSpec::new(15, "Master Gain", "Out", 0.0, 1.0, 0.78, "", false),
];

#[derive(Clone, Copy)]
struct Kyra2Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; KYRA2_PARAM_COUNT],
}

static KYRA2_PRESETS: [Kyra2Preset; KYRA2_PRESET_COUNT] = [
    Kyra2Preset {
        name: "Hypersaw Trance Wall",
        category: "Lead",
        vals: [
            1.0, 0.0, 0.35, 0.62, 2.0, 5600.0, 0.32, 0.50, 0.004, 0.38, 0.80, 0.35, 2.8, 0.14,
            0.52, 0.80,
        ],
    },
    Kyra2Preset {
        name: "Dual-Group Bell Pad",
        category: "Pad",
        vals: [
            2.0, 3.0, 0.52, 0.40, 0.0, 4400.0, 0.24, 0.35, 0.240, 0.95, 0.82, 1.35, 0.65, 0.26,
            0.64, 0.76,
        ],
    },
    Kyra2Preset {
        name: "Hard Sync Bassline",
        category: "Bass",
        vals: [
            3.0, 0.0, 0.40, 0.22, 1.0, 1250.0, 0.44, 0.74, 0.002, 0.26, 0.44, 0.16, 1.4, 0.08,
            0.20, 0.82,
        ],
    },
    Kyra2Preset {
        name: "Ring-Mod Crystal Keys",
        category: "Keys",
        vals: [
            0.0, 3.0, 0.55, 0.32, 2.0, 6200.0, 0.22, 0.46, 0.003, 0.65, 0.34, 0.75, 1.8, 0.18,
            0.48, 0.78,
        ],
    },
];

#[derive(Clone, Copy)]
struct Kyra2Voice {
    active: bool,
    note: u8,
    velocity: f32,
    age: u64,
    grp_a: [BlepOsc; 4],
    grp_b: [BlepOsc; 2],
    amp_env: Adsr,
    filt_env: Adsr,
    svf: CytomicSvf,
    ladder: LadderFilter,
}

impl Kyra2Voice {
    const fn new() -> Self {
        Self {
            active: false,
            note: 60,
            velocity: 1.0,
            age: 0,
            grp_a: [BlepOsc::new(); 4],
            grp_b: [BlepOsc::new(); 2],
            amp_env: Adsr::new(),
            filt_env: Adsr::new(),
            svf: CytomicSvf::new(),
            ladder: LadderFilter::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        for o in &mut self.grp_a {
            o.reset(0.0);
        }
        for o in &mut self.grp_b {
            o.reset(0.0);
        }
        self.amp_env.reset();
        self.filt_env.reset();
        self.svf.clear();
        self.ladder.clear();
    }
}

/// 8-voice dual-group VA/wavetable polysynth.
#[derive(Clone)]
pub struct SympKyra2Engine {
    sr: f32,
    params: [f32; KYRA2_PARAM_COUNT],
    smooth: [Smoother; KYRA2_PARAM_COUNT],
    voices: [Kyra2Voice; POLY_VOICES],
    age_counter: u64,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    lfo_phase: f32,
    rng: DetRng,
    chorus: StereoChorus,
    delay: Box<StereoPingPongDelay>,
    reverb: Box<PlateReverb>,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
}

impl SympKyra2Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; KYRA2_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 8.0, sr); KYRA2_PARAM_COUNT];
        for i in 0..KYRA2_PARAM_COUNT {
            params[i] = KYRA2_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 8.0, sr);
        }
        let mut engine = Self {
            sr,
            params,
            smooth,
            voices: [Kyra2Voice::new(); POLY_VOICES],
            age_counter: 0,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            lfo_phase: 0.0,
            rng: DetRng::new(0x41AA_2002_0007_0001),
            chorus: StereoChorus::new(sr),
            delay: Box::new(StereoPingPongDelay::new(sr)),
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
        let v = &mut self.voices[slot];
        v.active = true;
        v.note = note;
        v.velocity = velocity.clamp(0.05, 1.0);
        v.age = self.age_counter;
        let s = (self.rng.next_bipolar() * 0.5 + 0.5) * 0.25;
        for (k, o) in v.grp_a.iter_mut().enumerate() {
            o.reset((s + k as f32 * 0.21).rem_euclid(1.0));
        }
        for (k, o) in v.grp_b.iter_mut().enumerate() {
            o.reset((s + k as f32 * 0.37).rem_euclid(1.0));
        }
        v.svf.clear();
        v.ladder.clear();
        v.amp_env.gate_on();
        v.filt_env.gate_on();
    }

    fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.amp_env.gate_off();
                v.filt_env.gate_off();
            }
        }
    }
}

impl SympInstrument for SympKyra2Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.kirre"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Kira-2"
    }

    fn category(&self) -> &'static str {
        "Virtual Analog"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &KYRA2_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < KYRA2_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < KYRA2_PARAM_COUNT {
            let v = KYRA2_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }

    fn preset_count(&self) -> usize {
        KYRA2_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(KYRA2_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: KYRA2_PRESETS[idx].name,
            category: KYRA2_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(KYRA2_PRESET_COUNT - 1);
        let vals = KYRA2_PRESETS[idx].vals;
        for i in 0..KYRA2_PARAM_COUNT {
            let v = KYRA2_PARAM_SPECS[i].clamp(vals[i]);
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
        self.lfo_phase = 0.0;
        self.rng = DetRng::new(0x41AA_2002_0007_0001);
        self.chorus.clear();
        self.delay.clear();
        self.reverb.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        for i in 0..KYRA2_PARAM_COUNT {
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

            let mode_a = self.params[0].round() as u8;
            let mode_b = self.params[1].round() as u8;
            let grp_mix = self.smooth[2].next();
            let detune = self.smooth[3].next();
            let filt_mode = self.params[4].round() as u8;
            let base_cut = self.smooth[5].next();
            let res = self.smooth[6].next();
            let env_amt = self.smooth[7].next();
            let atk = self.smooth[8].next();
            let dec = self.smooth[9].next();
            let sus = self.smooth[10].next();
            let rel = self.smooth[11].next();
            let lfo_rate = self.smooth[12].next();
            let lfo_depth = self.smooth[13].next() + self.mod_wheel * 0.25;
            let fx_bus = self.smooth[14].next();
            let master = self.smooth[15].next();

            self.lfo_phase += lfo_rate / self.sr;
            if self.lfo_phase >= 1.0 {
                self.lfo_phase -= 1.0;
            }
            let lfo = (self.lfo_phase * TAU).sin();

            let mut mix_l = 0.0_f32;
            let mut mix_r = 0.0_f32;
            let sr = self.sr;
            let pb = self.pitch_bend_semi;
            let hyper_c = [-22.0_f32, -8.0, 9.0, 23.0];

            for i in 0..POLY_VOICES {
                let v = &mut self.voices[i];
                if !v.active {
                    continue;
                }
                let amp = v.amp_env.next(atk, dec, sus, rel, sr);
                let fenv = v
                    .filt_env
                    .next(atk * 0.6, dec * 0.9, sus * 0.45, rel * 0.8, sr);
                if !v.amp_env.is_active() {
                    v.active = false;
                    continue;
                }

                let freq = midi_note_to_hz(f32::from(v.note)) * semitones_ratio(pb);

                // Group A
                let sig_a = match mode_a {
                    0 => {
                        let (y0, _) = v.grp_a[0].next_wave(freq, sr, 0, 0.5);
                        let (y1, _) = v.grp_a[1].next_wave(
                            freq * cents_ratio(detune * 18.0),
                            sr,
                            1,
                            0.4 + 0.2 * lfo,
                        );
                        (y0 + y1) * 0.5
                    }
                    1 => {
                        let mut sum = 0.0;
                        for (k, &c) in hyper_c.iter().enumerate() {
                            let (y, _) = v.grp_a[k].next_wave(
                                freq * cents_ratio(c * detune * 1.4),
                                sr,
                                0,
                                0.5,
                            );
                            sum += y;
                        }
                        sum * 0.34
                    }
                    2 => {
                        let (p0, _, _) = v.grp_a[0].advance(freq, sr);
                        let (p1, _, _) = v.grp_a[1].advance(freq * cents_ratio(detune * 12.0), sr);
                        (eval_wavetable(0, (0.4 + 0.3 * lfo).clamp(0.0, 1.0), p0)
                            + eval_wavetable(2, 0.55, p1))
                            * 0.5
                    }
                    _ => {
                        let (_, wrapped) = v.grp_a[0].next_wave(freq, sr, 0, 0.5);
                        if wrapped {
                            v.grp_a[1].reset(0.0);
                        }
                        let (y1, _) = v.grp_a[1].next_wave(freq * (1.8 + detune * 2.2), sr, 0, 0.5);
                        y1 * 0.78
                    }
                };

                // Group B
                let sig_b = match mode_b {
                    0 => {
                        let (y0, _) = v.grp_b[0].next_wave(freq * 0.5, sr, 1, 0.5);
                        let (y1, _) =
                            v.grp_b[1].next_wave(freq * cents_ratio(-detune * 14.0), sr, 0, 0.5);
                        (y0 + y1) * 0.5
                    }
                    1 => {
                        let (y0, _) =
                            v.grp_b[0].next_wave(freq * cents_ratio(-12.0 * detune), sr, 0, 0.5);
                        let (y1, _) =
                            v.grp_b[1].next_wave(freq * cents_ratio(15.0 * detune), sr, 0, 0.5);
                        (y0 + y1) * 0.55
                    }
                    2 => {
                        let (p0, _, _) = v.grp_b[0].advance(freq * 2.0, sr);
                        eval_wavetable(1, (0.5 + 0.25 * lfo).clamp(0.0, 1.0), p0) * 0.75
                    }
                    _ => {
                        let (y0, _) = v.grp_b[0].next_wave(freq, sr, 3, 0.5);
                        let (y1, _) = v.grp_b[1].next_wave(freq * 1.498, sr, 3, 0.5);
                        y0 * y1 * 0.9
                    }
                };

                let pre = sig_a * (1.0 - grp_mix) + sig_b * grp_mix;
                let env_mult =
                    2.0_f32.powf((env_amt * fenv * 4.5 + lfo * lfo_depth * 1.6).clamp(-4.0, 5.0));
                let fc = (base_cut * env_mult).clamp(40.0, sr * 0.43);

                let filtered = match filt_mode {
                    0 => v.svf.process(pre, fc, res, SvfMode::Lp12, sr),
                    1 => v.ladder.process(pre, fc, res, 2, 0.20, sr),
                    _ => {
                        let y1 = v.svf.process(pre, fc * 1.15, res * 0.6, SvfMode::Lp12, sr);
                        v.ladder.process(y1, fc, res, 2, 0.18, sr)
                    }
                };

                let voice_out = filtered * amp * v.velocity * 0.38;
                let (gl, gr) = stereo_pan_gains(i, 0.64);
                mix_l += voice_out * gl;
                mix_r += voice_out * gr;
            }

            let (cl, cr) = self.chorus.process(mix_l, mix_r, 0.60, 3.2, fx_bus * 0.75);
            let (dl, dr) = self.delay.process(cl, cr, 200.0, 0.42, fx_bus * 0.55);
            let (rl, rr) = self.reverb.process(dl, dr, 0.74, 0.26);
            let wet_l = dl * (1.0 - fx_bus * 0.3) + rl * fx_bus * 0.55;
            let wet_r = dr * (1.0 - fx_bus * 0.3) + rr * fx_bus * 0.55;

            let xl = self.sat_l.process(wet_l * master * 1.15);
            let xr = self.sat_r.process(wet_r * master * 1.15);
            out_l[s] = soft_limit(self.dc_l.process(xl));
            out_r[s] = soft_limit(self.dc_r.process(xr));
        }
    }
}
