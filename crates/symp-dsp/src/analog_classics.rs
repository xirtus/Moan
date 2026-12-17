// SPDX-License-Identifier: GPL-3.0-only
//! Project SYMP — Iconic Analog Classic Synthesizers (`analog_classics.rs`).
//!
//! Clean-room, zero-dependency, zero-allocation, zero-ROM implementations of four
//! iconic analog synthesizer architectures:
//! 1. `SympKorg20Engine` (`org.symp.korg20` — "SYMP K-20 Dual-Filter")
//! 2. `SympSh101Engine` (`org.symp.sh101` — "SYMP Mono-101")
//! 3. `SympProOneEngine` (`org.symp.proone` — "SYMP Mono-P1")
//! 4. `SympMatrix15Engine` (`org.symp.matrix15` — "SYMP Matrix-15")

#[allow(unused_imports)]
use crate::no_std_math::{F64Ext, FloatExt};
use core::f32::consts::PI;
use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument};

use crate::primitives::Adaa1Tanh;
use crate::rng::DetRng;
use crate::space::soft_limit;

// ============================================================================
// Shared PolyBLEP Oscillator, AdsrEnv, and Nonlinear Filter Primitives
// ============================================================================

#[inline(always)]
fn midi_to_hz(note: f32) -> f32 {
    440.0 * (2.0_f32).powf((note - 69.0) / 12.0)
}

#[inline(always)]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

#[inline(always)]
fn blep_saw(phase: f32, dt: f32) -> f32 {
    (2.0 * phase - 1.0) - poly_blep(phase, dt)
}

#[inline(always)]
fn blep_pulse(phase: f32, dt: f32, pw: f32) -> f32 {
    let pw = pw.clamp(0.05, 0.95);
    let mut y = if phase < pw { 1.0 } else { -1.0 };
    y += poly_blep(phase, dt);
    let p2 = (phase + 1.0 - pw).fract();
    y -= poly_blep(p2, dt);
    y
}

#[inline(always)]
fn tri_wave(phase: f32) -> f32 {
    1.0 - 4.0 * (phase - 0.5).abs()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EnvStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Copy)]
struct AdsrEnv {
    stage: EnvStage,
    level: f32,
}

impl AdsrEnv {
    const fn new() -> Self {
        Self {
            stage: EnvStage::Idle,
            level: 0.0,
        }
    }

    fn reset(&mut self) {
        self.stage = EnvStage::Idle;
        self.level = 0.0;
    }

    fn gate_on(&mut self) {
        self.stage = EnvStage::Attack;
    }

    fn gate_off(&mut self) {
        if self.stage != EnvStage::Idle {
            self.stage = EnvStage::Release;
        }
    }

    #[inline(always)]
    fn next(&mut self, a_s: f32, d_s: f32, s_lvl: f32, r_s: f32, sr: f32) -> f32 {
        match self.stage {
            EnvStage::Idle => 0.0,
            EnvStage::Attack => {
                let inc = 1.0 / (a_s.max(0.001) * sr);
                self.level += inc;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = EnvStage::Decay;
                }
                self.level
            }
            EnvStage::Decay => {
                let c = (-4.5 / (d_s.max(0.002) * sr)).exp();
                self.level = s_lvl + (self.level - s_lvl) * c;
                if (self.level - s_lvl).abs() < 1e-4 {
                    self.level = s_lvl;
                    self.stage = EnvStage::Sustain;
                }
                self.level
            }
            EnvStage::Sustain => {
                self.level = s_lvl;
                self.level
            }
            EnvStage::Release => {
                let c = (-4.5 / (r_s.max(0.002) * sr)).exp();
                self.level *= c;
                if self.level < 1e-5 {
                    self.level = 0.0;
                    self.stage = EnvStage::Idle;
                }
                self.level
            }
        }
    }
}

/// Korg35-style Sallen-Key resonant HPF + LPF pair with nonlinear diode feedback clipping.
#[derive(Clone, Copy)]
struct Korg35Filter {
    hp_s1: f32,
    hp_s2: f32,
    lp_s1: f32,
    lp_s2: f32,
}

impl Korg35Filter {
    const fn new() -> Self {
        Self {
            hp_s1: 0.0,
            hp_s2: 0.0,
            lp_s1: 0.0,
            lp_s2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.hp_s1 = 0.0;
        self.hp_s2 = 0.0;
        self.lp_s1 = 0.0;
        self.lp_s2 = 0.0;
    }

    #[inline(always)]
    fn tick(&mut self, x: f32, hpf_hz: f32, hp_res: f32, lpf_hz: f32, lp_res: f32, sr: f32) -> f32 {
        // Stage 1: Sallen-Key Resonant HPF
        let gh = (PI * hpf_hz.clamp(20.0, sr * 0.42) / sr).tan();
        let kh = hp_res.clamp(0.0, 1.98);
        let fb_h = (kh * (self.hp_s1 - self.hp_s2)).tanh();
        let hp_in = x + fb_h;
        let v1h = (hp_in - self.hp_s1) * (gh / (1.0 + gh));
        self.hp_s1 += 2.0 * v1h;
        let y_hp1 = hp_in - (self.hp_s1 - v1h);
        let v2h = (y_hp1 - self.hp_s2) * (gh / (1.0 + gh));
        self.hp_s2 += 2.0 * v2h;
        let hp_out = y_hp1 - (self.hp_s2 - v2h);

        // Stage 2: Sallen-Key Resonant LPF with diode-clipping scream
        let gl = (PI * lpf_hz.clamp(25.0, sr * 0.42) / sr).tan();
        let kl = lp_res.clamp(0.0, 2.05);
        let fb_l = (kl * (self.lp_s1 - self.lp_s2)).tanh();
        let lp_in = (hp_out + fb_l).tanh();
        let v1l = (lp_in - self.lp_s1) * (gl / (1.0 + gl));
        let lp1 = self.lp_s1 + v1l;
        self.lp_s1 = lp1 + v1l;
        let v2l = (lp1 - self.lp_s2) * (gl / (1.0 + gl));
        let lp2 = self.lp_s2 + v2l;
        self.lp_s2 = lp2 + v2l;
        lp2
    }
}

/// 4-Pole OTA/CEM3320/CEM3372 Nonlinear Ladder Filter with 15-mode pole mixing!
#[derive(Clone, Copy)]
struct PoleMix4Filter {
    s: [f32; 4],
}

impl PoleMix4Filter {
    const fn new() -> Self {
        Self { s: [0.0; 4] }
    }

    fn reset(&mut self) {
        self.s = [0.0; 4];
    }

    /// 15-mode CEM3372 / Xpander pole-mixing coefficients `[in, s0, s1, s2, s3]`.
    #[inline(always)]
    fn mode_weights(mode: usize) -> [f32; 5] {
        match mode % 15 {
            0 => [0.0, 0.0, 0.0, 0.0, 1.0],       // 4-pole LP (24 dB)
            1 => [0.0, 0.0, 0.0, 1.0, 0.0],       // 3-pole LP (18 dB)
            2 => [0.0, 0.0, 1.0, 0.0, 0.0],       // 2-pole LP (12 dB)
            3 => [0.0, 1.0, 0.0, 0.0, 0.0],       // 1-pole LP (6 dB)
            4 => [1.0, -3.0, 3.0, -1.0, 0.0],     // 3-pole HP
            5 => [1.0, -2.0, 1.0, 0.0, 0.0],      // 2-pole HP
            6 => [1.0, -1.0, 0.0, 0.0, 0.0],      // 1-pole HP
            7 => [0.0, 0.0, 1.0, -2.0, 1.0],      // 4-pole BP (2LP+2HP)
            8 => [0.0, 1.0, -1.0, 0.0, 0.0],      // 2-pole BP
            9 => [1.0, -2.0, 2.0, 0.0, 0.0],      // 2-pole Notch
            10 => [1.0, -3.0, 3.0, 0.0, 0.0],     // 3-pole Notch+LP
            11 => [1.0, -4.0, 6.0, -4.0, 1.0],    // 4-pole HP
            12 => [1.0, -2.0, 2.0, -2.0, 2.0],    // Phase / Allpass-like
            13 => [0.0, 1.0, -2.0, 1.0, 0.0],     // 3-pole BP
            _ => [1.0, -3.0, 4.0, -2.0, 1.0],     // 2LP + Notch
        }
    }

    #[inline(always)]
    fn tick(&mut self, x: f32, cutoff_hz: f32, res: f32, mode: usize, sr: f32) -> f32 {
        let g = (PI * cutoff_hz.clamp(20.0, sr * 0.42) / sr).tan();
        let k = res.clamp(0.0, 3.92);
        let g1 = g / (1.0 + g);
        let g2 = g1 * g1;
        let g3 = g2 * g1;
        let g4 = g3 * g1;

        let s_sum = g3 * self.s[0] + g2 * self.s[1] + g1 * self.s[2] + self.s[3];
        let u = (x - k * s_sum) / (1.0 + k * g4);
        let u_sat = u.tanh();

        let mut v = (u_sat - self.s[0]) * g1;
        let y0 = v + self.s[0];
        self.s[0] = y0 + v;

        v = (y0 - self.s[1]) * g1;
        let y1 = v + self.s[1];
        self.s[1] = y1 + v;

        v = (y1 - self.s[2]) * g1;
        let y2 = v + self.s[2];
        self.s[2] = y2 + v;

        v = (y2 - self.s[3]) * g1;
        let y3 = v + self.s[3];
        self.s[3] = y3 + v;

        let w = Self::mode_weights(mode);
        w[0] * u_sat + w[1] * y0 + w[2] * y1 + w[3] * y2 + w[4] * y3
    }
}

// ============================================================================
// 1. SympKorg20Engine — Dual VCO + RingMod + Dual Korg35 Sallen-Key HPF/LPF
// ============================================================================

pub const KORG20_PARAM_COUNT: usize = 16;

pub const KORG20_PARAM_SPECS: [ParamSpec; KORG20_PARAM_COUNT] = [
    ParamSpec::new(0, "VCO 1 Wave", "Osc", 0.0, 2.0, 1.0, "", true),
    ParamSpec::new(1, "VCO 2 Wave", "Osc", 0.0, 2.0, 1.0, "", true),
    ParamSpec::new(2, "VCO 2 Detune", "Osc", -24.0, 24.0, 0.12, "st", false),
    ParamSpec::new(3, "Ring Mod", "Osc", 0.0, 1.0, 0.0, "", false),
    ParamSpec::new(4, "Noise Level", "Osc", 0.0, 1.0, 0.05, "", false),
    ParamSpec::new(5, "HPF Cutoff", "Filter", 20.0, 8000.0, 90.0, "Hz", false),
    ParamSpec::new(6, "HPF Peak", "Filter", 0.0, 1.9, 0.45, "", false),
    ParamSpec::new(7, "LPF Cutoff", "Filter", 30.0, 18000.0, 2400.0, "Hz", false),
    ParamSpec::new(8, "LPF Peak", "Filter", 0.0, 1.95, 0.75, "", false),
    ParamSpec::new(9, "Env -> Filter", "Filter", 0.0, 1.0, 0.60, "", false),
    ParamSpec::new(10, "Attack", "Env", 0.001, 2.0, 0.01, "s", false),
    ParamSpec::new(11, "Decay", "Env", 0.01, 3.0, 0.35, "s", false),
    ParamSpec::new(12, "Sustain", "Env", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(13, "Release", "Env", 0.005, 3.0, 0.18, "s", false),
    ParamSpec::new(14, "MG Rate", "LFO", 0.1, 25.0, 3.5, "Hz", false),
    ParamSpec::new(15, "MG -> Filter", "LFO", 0.0, 1.0, 0.10, "", false),
];

const KORG20_PRESETS: [(&str, &str, [f32; 16]); 4] = [
    ("Screaming K-20 Lead", "Lead", [1.0, 1.0, 0.12, 0.0, 0.05, 90.0, 0.45, 2400.0, 0.75, 0.60, 0.01, 0.35, 0.50, 0.18, 3.5, 0.10]),
    ("Sub-HPF Acid Bass", "Bass", [1.0, 2.0, -12.0, 0.0, 0.0, 65.0, 1.35, 950.0, 1.25, 0.75, 0.002, 0.24, 0.20, 0.08, 4.0, 0.05]),
    ("Ring-Mod Bell", "FX", [0.0, 1.0, 7.05, 0.85, 0.0, 220.0, 0.90, 4200.0, 1.10, 0.50, 0.002, 0.65, 0.10, 0.45, 6.0, 0.25]),
    ("Aggressive Brass", "Brass", [1.0, 1.0, 0.08, 0.0, 0.08, 120.0, 0.30, 1800.0, 0.55, 0.80, 0.04, 0.40, 0.65, 0.22, 5.2, 0.08]),
];

pub struct SympKorg20Engine {
    sr: f32,
    params: [f32; KORG20_PARAM_COUNT],
    rng: DetRng,
    sat: Adaa1Tanh,
    filter: Korg35Filter,
    env: AdsrEnv,
    p1: f32,
    p2: f32,
    lfo_p: f32,
    note: u8,
    vel: f32,
    gate: bool,
}

impl SympKorg20Engine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sr: sample_rate.max(8000.0),
            params: KORG20_PRESETS[0].2,
            rng: DetRng::new(0x4B20_1978),
            sat: Adaa1Tanh::new(),
            filter: Korg35Filter::new(),
            env: AdsrEnv::new(),
            p1: 0.0,
            p2: 0.0,
            lfo_p: 0.0,
            note: 60,
            vel: 0.0,
            gate: false,
        }
    }
}

impl SympInstrument for SympKorg20Engine {
    fn instrument_id(&self) -> &'static str { "org.symp.korg20" }
    fn display_name(&self) -> &'static str { "SYMP K-20 Dual-Filter" }
    fn category(&self) -> &'static str { "Synth" }
    fn param_specs(&self) -> &'static [ParamSpec] { &KORG20_PARAM_SPECS }
    fn get_param(&self, id: u32) -> f32 { self.params.get(id as usize).copied().unwrap_or(0.0) }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(s) = KORG20_PARAM_SPECS.get(id as usize) {
            self.params[id as usize] = value.clamp(s.min, s.max);
        }
    }
    fn preset_count(&self) -> usize { KORG20_PRESETS.len() }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(KORG20_PRESETS.len() - 1);
        PresetMeta { index: i, name: KORG20_PRESETS[i].0, category: KORG20_PRESETS[i].1, author: "Project SYMP" }
    }
    fn load_preset(&mut self, index: usize) { self.params = KORG20_PRESETS[index.min(KORG20_PRESETS.len() - 1)].2; }
    fn set_sample_rate(&mut self, sr: f32) { self.sr = sr.max(8000.0); }
    fn reset(&mut self) {
        self.sat = Adaa1Tanh::new();
        self.filter.reset();
        self.env.reset();
        self.p1 = 0.0;
        self.p2 = 0.0;
        self.lfo_p = 0.0;
        self.gate = false;
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let sr = self.sr;
        let inv_sr = 1.0 / sr;
        let mut ev_idx = 0;

        for i in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= i {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } if velocity > 0.0 => {
                        self.note = note;
                        self.vel = velocity;
                        self.gate = true;
                        self.env.gate_on();
                    }
                    SympEventKind::NoteOff { note } | SympEventKind::NoteOn { note, .. } => {
                        if note == self.note {
                            self.gate = false;
                            self.env.gate_off();
                        }
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let e = self.env.next(self.params[10], self.params[11], self.params[12], self.params[13], sr);
            if e <= 1e-6 && !self.gate {
                out_l[i] = 0.0;
                out_r[i] = 0.0;
                continue;
            }

            let f1 = midi_to_hz(self.note as f32);
            let f2 = midi_to_hz(self.note as f32 + self.params[2]);
            let dt1 = (f1 * inv_sr).clamp(1e-5, 0.45);
            let dt2 = (f2 * inv_sr).clamp(1e-5, 0.45);
            self.p1 = (self.p1 + dt1).fract();
            self.p2 = (self.p2 + dt2).fract();
            self.lfo_p = (self.lfo_p + self.params[14] * inv_sr).fract();
            let lfo = (self.lfo_p * 2.0 * PI).sin();

            let o1 = match self.params[0].round() as usize {
                0 => tri_wave(self.p1),
                1 => blep_saw(self.p1, dt1),
                _ => blep_pulse(self.p1, dt1, 0.5),
            };
            let o2 = match self.params[1].round() as usize {
                0 => tri_wave(self.p2),
                1 => blep_saw(self.p2, dt2),
                _ => blep_pulse(self.p2, dt2, 0.5),
            };
            let ring = o1 * o2 * self.params[3];
            let nz = self.rng.next_bipolar() * self.params[4];
            let sig = (o1 * 0.45 + o2 * 0.45 + ring * 0.65 + nz) * 0.8;

            let mod_oct = (e * self.params[9] * 4.5 + lfo * self.params[15] * 2.0).clamp(-4.0, 5.0);
            let mult = (2.0_f32).powf(mod_oct);
            let f_out = self.filter.tick(
                sig,
                self.params[5] * (1.0 + lfo * self.params[15] * 0.5),
                self.params[6],
                self.params[7] * mult,
                self.params[8],
                sr,
            );
            let out = soft_limit(self.sat.process(f_out * e * self.vel * 1.1));
            out_l[i] = out;
            out_r[i] = out;
        }
    }
}

// ============================================================================
// 2. SympSh101Engine — Single VCO + Sub + IR3109 4-Pole OTA LPF
// ============================================================================

pub const SH101_PARAM_COUNT: usize = 14;

pub const SH101_PARAM_SPECS: [ParamSpec; SH101_PARAM_COUNT] = [
    ParamSpec::new(0, "Saw Level", "Osc", 0.0, 1.0, 0.75, "", false),
    ParamSpec::new(1, "Pulse Level", "Osc", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(2, "Pulse Width", "Osc", 0.08, 0.92, 0.50, "", false),
    ParamSpec::new(3, "Sub Level", "Osc", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(4, "Sub Mode (-1/-2)", "Osc", 0.0, 1.0, 0.0, "", true),
    ParamSpec::new(5, "Noise Level", "Osc", 0.0, 1.0, 0.05, "", false),
    ParamSpec::new(6, "Cutoff", "Filter", 30.0, 18000.0, 1200.0, "Hz", false),
    ParamSpec::new(7, "Resonance", "Filter", 0.0, 3.85, 1.80, "", false),
    ParamSpec::new(8, "Env -> Filter", "Filter", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(9, "Attack", "Env", 0.001, 2.0, 0.004, "s", false),
    ParamSpec::new(10, "Decay", "Env", 0.01, 3.0, 0.28, "s", false),
    ParamSpec::new(11, "Sustain", "Env", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(12, "Release", "Env", 0.005, 3.0, 0.14, "s", false),
    ParamSpec::new(13, "LFO Rate", "LFO", 0.1, 20.0, 4.5, "Hz", false),
];

const SH101_PRESETS: [(&str, &str, [f32; 14]); 3] = [
    ("101 Acid Bass", "Bass", [0.85, 0.35, 0.35, 0.70, 0.0, 0.02, 750.0, 2.60, 0.80, 0.002, 0.22, 0.15, 0.08, 4.5]),
    ("Boards Lead", "Lead", [0.60, 0.70, 0.50, 0.30, 0.0, 0.08, 2200.0, 1.20, 0.45, 0.015, 0.45, 0.65, 0.35, 5.8]),
    ("Sub Square Pluck", "Bass", [0.20, 0.85, 0.50, 0.90, 1.0, 0.0, 1100.0, 1.90, 0.70, 0.001, 0.18, 0.10, 0.10, 3.2]),
];

pub struct SympSh101Engine {
    sr: f32,
    params: [f32; SH101_PARAM_COUNT],
    rng: DetRng,
    sat: Adaa1Tanh,
    filter: PoleMix4Filter,
    env: AdsrEnv,
    p: f32,
    sub_p: f32,
    lfo_p: f32,
    note: u8,
    vel: f32,
    gate: bool,
}

impl SympSh101Engine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sr: sample_rate.max(8000.0),
            params: SH101_PRESETS[0].2,
            rng: DetRng::new(0x0101_1982),
            sat: Adaa1Tanh::new(),
            filter: PoleMix4Filter::new(),
            env: AdsrEnv::new(),
            p: 0.0,
            sub_p: 0.0,
            lfo_p: 0.0,
            note: 48,
            vel: 0.0,
            gate: false,
        }
    }
}

impl SympInstrument for SympSh101Engine {
    fn instrument_id(&self) -> &'static str { "org.symp.sh101" }
    fn display_name(&self) -> &'static str { "SYMP Mono-101" }
    fn category(&self) -> &'static str { "Synth" }
    fn param_specs(&self) -> &'static [ParamSpec] { &SH101_PARAM_SPECS }
    fn get_param(&self, id: u32) -> f32 { self.params.get(id as usize).copied().unwrap_or(0.0) }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(s) = SH101_PARAM_SPECS.get(id as usize) {
            self.params[id as usize] = value.clamp(s.min, s.max);
        }
    }
    fn preset_count(&self) -> usize { SH101_PRESETS.len() }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(SH101_PRESETS.len() - 1);
        PresetMeta { index: i, name: SH101_PRESETS[i].0, category: SH101_PRESETS[i].1, author: "Project SYMP" }
    }
    fn load_preset(&mut self, index: usize) { self.params = SH101_PRESETS[index.min(SH101_PRESETS.len() - 1)].2; }
    fn set_sample_rate(&mut self, sr: f32) { self.sr = sr.max(8000.0); }
    fn reset(&mut self) {
        self.sat = Adaa1Tanh::new();
        self.filter.reset();
        self.env.reset();
        self.p = 0.0;
        self.sub_p = 0.0;
        self.lfo_p = 0.0;
        self.gate = false;
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let sr = self.sr;
        let inv_sr = 1.0 / sr;
        let mut ev_idx = 0;

        for i in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= i {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } if velocity > 0.0 => {
                        self.note = note;
                        self.vel = velocity;
                        self.gate = true;
                        self.env.gate_on();
                    }
                    SympEventKind::NoteOff { note } | SympEventKind::NoteOn { note, .. } => {
                        if note == self.note {
                            self.gate = false;
                            self.env.gate_off();
                        }
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let e = self.env.next(self.params[9], self.params[10], self.params[11], self.params[12], sr);
            if e <= 1e-6 && !self.gate {
                out_l[i] = 0.0;
                out_r[i] = 0.0;
                continue;
            }

            let f = midi_to_hz(self.note as f32);
            let dt = (f * inv_sr).clamp(1e-5, 0.45);
            let sub_div = if self.params[4] >= 0.5 { 0.25 } else { 0.5 };
            self.p = (self.p + dt).fract();
            self.sub_p = (self.sub_p + dt * sub_div).fract();
            self.lfo_p = (self.lfo_p + self.params[13] * inv_sr).fract();

            let saw = blep_saw(self.p, dt) * self.params[0];
            let pulse = blep_pulse(self.p, dt, self.params[2]) * self.params[1];
            let sub = blep_pulse(self.sub_p, dt * sub_div, 0.5) * self.params[3];
            let nz = self.rng.next_bipolar() * self.params[5];
            let sig = (saw + pulse + sub + nz) * 0.45;

            let cutoff = (self.params[6] * (2.0_f32).powf(e * self.params[8] * 4.5)).clamp(30.0, sr * 0.42);
            let f_out = self.filter.tick(sig, cutoff, self.params[7], 0, sr);
            let out = soft_limit(self.sat.process(f_out * e * self.vel * 1.25));
            out_l[i] = out;
            out_r[i] = out;
        }
    }
}

// ============================================================================
// 3. SympProOneEngine — Dual CEM3340 VCO + Poly-Mod + CEM3320 4-Pole LPF
// ============================================================================

pub const PROONE_PARAM_COUNT: usize = 15;

pub const PROONE_PARAM_SPECS: [ParamSpec; PROONE_PARAM_COUNT] = [
    ParamSpec::new(0, "VCO A Saw", "Osc", 0.0, 1.0, 0.70, "", false),
    ParamSpec::new(1, "VCO A Pulse", "Osc", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(2, "VCO B Detune", "Osc", -24.0, 24.0, 0.10, "st", false),
    ParamSpec::new(3, "Hard Sync", "Osc", 0.0, 1.0, 0.0, "", true),
    ParamSpec::new(4, "PolyMod Env->A", "PolyMod", -1.0, 1.0, 0.0, "", false),
    ParamSpec::new(5, "PolyMod B->Filter", "PolyMod", 0.0, 1.0, 0.15, "", false),
    ParamSpec::new(6, "Cutoff", "Filter", 30.0, 18000.0, 1400.0, "Hz", false),
    ParamSpec::new(7, "Resonance", "Filter", 0.0, 3.85, 1.60, "", false),
    ParamSpec::new(8, "Env -> Filter", "Filter", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(9, "F.Attack", "FilterEnv", 0.001, 2.0, 0.005, "s", false),
    ParamSpec::new(10, "F.Decay", "FilterEnv", 0.01, 3.0, 0.32, "s", false),
    ParamSpec::new(11, "F.Sustain", "FilterEnv", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(12, "A.Attack", "AmpEnv", 0.001, 2.0, 0.003, "s", false),
    ParamSpec::new(13, "A.Decay", "AmpEnv", 0.01, 3.0, 0.40, "s", false),
    ParamSpec::new(14, "A.Release", "AmpEnv", 0.005, 3.0, 0.15, "s", false),
];

const PROONE_PRESETS: [(&str, &str, [f32; 15]); 3] = [
    ("Pro-One Funk Bass", "Bass", [0.80, 0.40, 0.08, 0.0, 0.0, 0.15, 900.0, 2.10, 0.75, 0.002, 0.22, 0.15, 0.002, 0.35, 0.10]),
    ("Sync Screamer", "Lead", [0.85, 0.20, 7.0, 1.0, 0.65, 0.10, 2200.0, 1.60, 0.60, 0.01, 0.45, 0.40, 0.005, 0.50, 0.22]),
    ("Poly-Mod Growl", "FX", [0.65, 0.65, -12.0, 0.0, 0.25, 0.55, 1100.0, 2.50, 0.70, 0.005, 0.38, 0.25, 0.004, 0.45, 0.18]),
];

pub struct SympProOneEngine {
    sr: f32,
    params: [f32; PROONE_PARAM_COUNT],
    sat: Adaa1Tanh,
    filter: PoleMix4Filter,
    f_env: AdsrEnv,
    a_env: AdsrEnv,
    pa: f32,
    pb: f32,
    note: u8,
    vel: f32,
    gate: bool,
}

impl SympProOneEngine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sr: sample_rate.max(8000.0),
            params: PROONE_PRESETS[0].2,
            sat: Adaa1Tanh::new(),
            filter: PoleMix4Filter::new(),
            f_env: AdsrEnv::new(),
            a_env: AdsrEnv::new(),
            pa: 0.0,
            pb: 0.0,
            note: 48,
            vel: 0.0,
            gate: false,
        }
    }
}

impl SympInstrument for SympProOneEngine {
    fn instrument_id(&self) -> &'static str { "org.symp.proone" }
    fn display_name(&self) -> &'static str { "SYMP Mono-P1" }
    fn category(&self) -> &'static str { "Synth" }
    fn param_specs(&self) -> &'static [ParamSpec] { &PROONE_PARAM_SPECS }
    fn get_param(&self, id: u32) -> f32 { self.params.get(id as usize).copied().unwrap_or(0.0) }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(s) = PROONE_PARAM_SPECS.get(id as usize) {
            self.params[id as usize] = value.clamp(s.min, s.max);
        }
    }
    fn preset_count(&self) -> usize { PROONE_PRESETS.len() }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(PROONE_PRESETS.len() - 1);
        PresetMeta { index: i, name: PROONE_PRESETS[i].0, category: PROONE_PRESETS[i].1, author: "Project SYMP" }
    }
    fn load_preset(&mut self, index: usize) { self.params = PROONE_PRESETS[index.min(PROONE_PRESETS.len() - 1)].2; }
    fn set_sample_rate(&mut self, sr: f32) { self.sr = sr.max(8000.0); }
    fn reset(&mut self) {
        self.sat = Adaa1Tanh::new();
        self.filter.reset();
        self.f_env.reset();
        self.a_env.reset();
        self.pa = 0.0;
        self.pb = 0.0;
        self.gate = false;
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let sr = self.sr;
        let inv_sr = 1.0 / sr;
        let mut ev_idx = 0;

        for i in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= i {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } if velocity > 0.0 => {
                        self.note = note;
                        self.vel = velocity;
                        self.gate = true;
                        self.f_env.gate_on();
                        self.a_env.gate_on();
                    }
                    SympEventKind::NoteOff { note } | SympEventKind::NoteOn { note, .. } => {
                        if note == self.note {
                            self.gate = false;
                            self.f_env.gate_off();
                            self.a_env.gate_off();
                        }
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let fe = self.f_env.next(self.params[9], self.params[10], self.params[11], self.params[14], sr);
            let ae = self.a_env.next(self.params[12], self.params[13], 0.75, self.params[14], sr);
            if ae <= 1e-6 && !self.gate {
                out_l[i] = 0.0;
                out_r[i] = 0.0;
                continue;
            }

            let fa = midi_to_hz(self.note as f32 + fe * self.params[4] * 24.0);
            let fb = midi_to_hz(self.note as f32 + self.params[2]);
            let dta = (fa * inv_sr).clamp(1e-5, 0.45);
            let dtb = (fb * inv_sr).clamp(1e-5, 0.45);
            let prev_pb = self.pb;
            self.pb = (self.pb + dtb).fract();
            if self.params[3] >= 0.5 && self.pb < prev_pb {
                self.pa = 0.0;
            } else {
                self.pa = (self.pa + dta).fract();
            }

            let oa = blep_saw(self.pa, dta) * self.params[0] + blep_pulse(self.pa, dta, 0.5) * self.params[1];
            let ob = blep_saw(self.pb, dtb) * 0.65;
            let sig = (oa * 0.6 + ob * 0.5) * 0.7;

            let cutoff = (self.params[6] * (2.0_f32).powf(fe * self.params[8] * 4.5 + ob * self.params[5] * 2.0)).clamp(30.0, sr * 0.42);
            let f_out = self.filter.tick(sig, cutoff, self.params[7], 0, sr);
            let out = soft_limit(self.sat.process(f_out * ae * self.vel * 1.25));
            out_l[i] = out;
            out_r[i] = out;
        }
    }
}

// ============================================================================
// 4. SympMatrix15Engine — 6-Voice Polyphonic CEM3374 + 15-Mode CEM3372 Filter
// ============================================================================

pub const MATRIX15_PARAM_COUNT: usize = 14;
const MATRIX_VOICES: usize = 6;

pub const MATRIX15_PARAM_SPECS: [ParamSpec; MATRIX15_PARAM_COUNT] = [
    ParamSpec::new(0, "Filter Mode (15)", "Filter", 0.0, 14.0, 0.0, "", true),
    ParamSpec::new(1, "Cutoff", "Filter", 30.0, 18000.0, 1600.0, "Hz", false),
    ParamSpec::new(2, "Resonance", "Filter", 0.0, 3.85, 1.40, "", false),
    ParamSpec::new(3, "Env -> Filter", "Filter", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(4, "Osc 2 Detune", "Osc", -12.0, 12.0, 0.10, "st", false),
    ParamSpec::new(5, "Pulse Width", "Osc", 0.10, 0.90, 0.45, "", false),
    ParamSpec::new(6, "Osc Mix", "Osc", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(7, "Stereo Spread", "Master", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(8, "Attack", "Env", 0.002, 2.0, 0.025, "s", false),
    ParamSpec::new(9, "Decay", "Env", 0.02, 3.0, 0.55, "s", false),
    ParamSpec::new(10, "Sustain", "Env", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(11, "Release", "Env", 0.01, 4.0, 0.45, "s", false),
    ParamSpec::new(12, "LFO Rate", "LFO", 0.05, 15.0, 1.8, "Hz", false),
    ParamSpec::new(13, "LFO -> Cutoff", "LFO", 0.0, 1.0, 0.15, "", false),
];

const MATRIX15_PRESETS: [(&str, &str, [f32; 14]); 4] = [
    ("Xpander Brass 4LP", "Brass", [0.0, 1400.0, 1.40, 0.65, 0.10, 0.45, 0.50, 0.65, 0.03, 0.50, 0.70, 0.35, 1.8, 0.10]),
    ("Matrix Notch Pad", "Pad", [9.0, 2200.0, 2.40, 0.45, 0.14, 0.35, 0.55, 0.85, 0.18, 0.90, 0.75, 0.85, 0.7, 0.45]),
    ("Phase-12 Shimmer", "Pad", [12.0, 1800.0, 2.10, 0.50, 0.08, 0.50, 0.45, 0.80, 0.12, 0.80, 0.80, 0.75, 1.2, 0.35]),
    ("3-Pole HPF String", "Strings", [4.0, 650.0, 1.75, 0.40, 0.12, 0.40, 0.50, 0.70, 0.15, 0.70, 0.85, 0.65, 2.5, 0.15]),
];

#[derive(Clone, Copy)]
struct MatrixVoice {
    active: bool,
    gate: bool,
    note: u8,
    vel: f32,
    p1: f32,
    p2: f32,
    env: AdsrEnv,
    filter: PoleMix4Filter,
}

impl MatrixVoice {
    const fn new() -> Self {
        Self {
            active: false,
            gate: false,
            note: 60,
            vel: 0.0,
            p1: 0.0,
            p2: 0.0,
            env: AdsrEnv::new(),
            filter: PoleMix4Filter::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.gate = false;
        self.p1 = 0.0;
        self.p2 = 0.0;
        self.env.reset();
        self.filter.reset();
    }
}

pub struct SympMatrix15Engine {
    sr: f32,
    params: [f32; MATRIX15_PARAM_COUNT],
    sat: Adaa1Tanh,
    voices: [MatrixVoice; MATRIX_VOICES],
    next_voice: usize,
    lfo_p: f32,
}

impl SympMatrix15Engine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sr: sample_rate.max(8000.0),
            params: MATRIX15_PRESETS[0].2,
            sat: Adaa1Tanh::new(),
            voices: [MatrixVoice::new(); MATRIX_VOICES],
            next_voice: 0,
            lfo_p: 0.0,
        }
    }

    fn alloc_voice(&mut self, note: u8, vel: f32) {
        for v in &mut self.voices {
            if v.active && v.note == note {
                v.vel = vel;
                v.gate = true;
                v.env.gate_on();
                return;
            }
        }
        for v in &mut self.voices {
            if !v.active {
                v.active = true;
                v.gate = true;
                v.note = note;
                v.vel = vel;
                v.env.gate_on();
                return;
            }
        }
        let idx = self.next_voice % MATRIX_VOICES;
        self.next_voice = (idx + 1) % MATRIX_VOICES;
        let v = &mut self.voices[idx];
        v.active = true;
        v.gate = true;
        v.note = note;
        v.vel = vel;
        v.env.gate_on();
    }
}

impl SympInstrument for SympMatrix15Engine {
    fn instrument_id(&self) -> &'static str { "org.symp.matrix15" }
    fn display_name(&self) -> &'static str { "SYMP Matrix-15" }
    fn category(&self) -> &'static str { "Synth" }
    fn param_specs(&self) -> &'static [ParamSpec] { &MATRIX15_PARAM_SPECS }
    fn get_param(&self, id: u32) -> f32 { self.params.get(id as usize).copied().unwrap_or(0.0) }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(s) = MATRIX15_PARAM_SPECS.get(id as usize) {
            self.params[id as usize] = value.clamp(s.min, s.max);
        }
    }
    fn preset_count(&self) -> usize { MATRIX15_PRESETS.len() }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(MATRIX15_PRESETS.len() - 1);
        PresetMeta { index: i, name: MATRIX15_PRESETS[i].0, category: MATRIX15_PRESETS[i].1, author: "Project SYMP" }
    }
    fn load_preset(&mut self, index: usize) { self.params = MATRIX15_PRESETS[index.min(MATRIX15_PRESETS.len() - 1)].2; }
    fn set_sample_rate(&mut self, sr: f32) { self.sr = sr.max(8000.0); }
    fn reset(&mut self) {
        self.sat = Adaa1Tanh::new();
        for v in &mut self.voices {
            v.reset();
        }
        self.lfo_p = 0.0;
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let sr = self.sr;
        let inv_sr = 1.0 / sr;
        let mode = self.params[0].round().clamp(0.0, 14.0) as usize;
        let spread = self.params[7];
        let mut ev_idx = 0;

        for i in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= i {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } if velocity > 0.0 => {
                        self.alloc_voice(note, velocity);
                    }
                    SympEventKind::NoteOff { note } | SympEventKind::NoteOn { note, .. } => {
                        for v in &mut self.voices {
                            if v.active && v.note == note {
                                v.gate = false;
                                v.env.gate_off();
                            }
                        }
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            self.lfo_p = (self.lfo_p + self.params[12] * inv_sr).fract();
            let lfo = (self.lfo_p * 2.0 * PI).sin();

            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;
            for (v_idx, v) in self.voices.iter_mut().enumerate() {
                if !v.active {
                    continue;
                }
                let e = v.env.next(self.params[8], self.params[9], self.params[10], self.params[11], sr);
                if e <= 1e-6 && !v.gate {
                    v.active = false;
                    continue;
                }
                let f1 = midi_to_hz(v.note as f32);
                let f2 = midi_to_hz(v.note as f32 + self.params[4]);
                let dt1 = (f1 * inv_sr).clamp(1e-5, 0.45);
                let dt2 = (f2 * inv_sr).clamp(1e-5, 0.45);
                v.p1 = (v.p1 + dt1).fract();
                v.p2 = (v.p2 + dt2).fract();

                let o1 = blep_saw(v.p1, dt1);
                let o2 = blep_pulse(v.p2, dt2, self.params[5]);
                let sig = (o1 * (1.0 - self.params[6]) + o2 * self.params[6]) * 0.55;

                let cutoff = (self.params[1] * (2.0_f32).powf(e * self.params[3] * 3.5 + lfo * self.params[13] * 2.0)).clamp(30.0, sr * 0.42);
                let fout = v.filter.tick(sig, cutoff, self.params[2], mode, sr) * e * v.vel;
                let pan = ((v_idx as f32 / (MATRIX_VOICES - 1) as f32) * 2.0 - 1.0) * spread * 0.5;
                sum_l += fout * (0.5 - pan * 0.5);
                sum_r += fout * (0.5 + pan * 0.5);
            }

            out_l[i] = soft_limit(self.sat.process(sum_l * 1.4));
            out_r[i] = soft_limit(self.sat.process(sum_r * 1.4));
        }
    }
}

// ============================================================================
// 5. SympBassStationEngine — Dual DCO + 12/24 dB Switchable Acid Filter
// ============================================================================

pub const BSRACK_PARAM_COUNT: usize = 12;

pub const BSRACK_PARAM_SPECS: [ParamSpec; BSRACK_PARAM_COUNT] = [
    ParamSpec::new(0, "DCO 1 Wave", "Osc", 0.0, 2.0, 1.0, "", true),
    ParamSpec::new(1, "DCO 2 Detune", "Osc", -12.0, 12.0, 0.08, "st", false),
    ParamSpec::new(2, "Sub Level", "Osc", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(3, "Filter Slope (12/24)", "Filter", 0.0, 1.0, 1.0, "", true),
    ParamSpec::new(4, "Cutoff", "Filter", 30.0, 18000.0, 1100.0, "Hz", false),
    ParamSpec::new(5, "Resonance", "Filter", 0.0, 3.85, 2.10, "", false),
    ParamSpec::new(6, "Overdrive", "Filter", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(7, "Env -> Filter", "Filter", 0.0, 1.0, 0.70, "", false),
    ParamSpec::new(8, "Attack", "Env", 0.001, 1.5, 0.003, "s", false),
    ParamSpec::new(9, "Decay", "Env", 0.01, 2.5, 0.25, "s", false),
    ParamSpec::new(10, "Sustain", "Env", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(11, "Release", "Env", 0.005, 2.5, 0.12, "s", false),
];

const BSRACK_PRESETS: [(&str, &str, [f32; 12]); 3] = [
    ("Bass Station Acid", "Bass", [1.0, 0.08, 0.50, 1.0, 720.0, 2.55, 0.45, 0.75, 0.002, 0.22, 0.20, 0.09]),
    ("12dB Growl Sub", "Bass", [2.0, -12.0, 0.85, 0.0, 980.0, 1.85, 0.55, 0.65, 0.003, 0.30, 0.35, 0.12]),
    ("Sync Hoover", "Lead", [1.0, 7.05, 0.25, 1.0, 2100.0, 1.40, 0.35, 0.60, 0.01, 0.45, 0.55, 0.22]),
];

pub struct SympBassStationEngine {
    sr: f32,
    params: [f32; BSRACK_PARAM_COUNT],
    sat: Adaa1Tanh,
    filter: PoleMix4Filter,
    env: AdsrEnv,
    p1: f32,
    p2: f32,
    psub: f32,
    note: u8,
    vel: f32,
    gate: bool,
}

impl SympBassStationEngine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sr: sample_rate.max(8000.0),
            params: BSRACK_PRESETS[0].2,
            sat: Adaa1Tanh::new(),
            filter: PoleMix4Filter::new(),
            env: AdsrEnv::new(),
            p1: 0.0,
            p2: 0.0,
            psub: 0.0,
            note: 48,
            vel: 0.0,
            gate: false,
        }
    }
}

impl SympInstrument for SympBassStationEngine {
    fn instrument_id(&self) -> &'static str { "org.symp.bsrack" }
    fn display_name(&self) -> &'static str { "SYMP Bass Station" }
    fn category(&self) -> &'static str { "Synth" }
    fn param_specs(&self) -> &'static [ParamSpec] { &BSRACK_PARAM_SPECS }
    fn get_param(&self, id: u32) -> f32 { self.params.get(id as usize).copied().unwrap_or(0.0) }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(s) = BSRACK_PARAM_SPECS.get(id as usize) {
            self.params[id as usize] = value.clamp(s.min, s.max);
        }
    }
    fn preset_count(&self) -> usize { BSRACK_PRESETS.len() }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(BSRACK_PRESETS.len() - 1);
        PresetMeta { index: i, name: BSRACK_PRESETS[i].0, category: BSRACK_PRESETS[i].1, author: "Project SYMP" }
    }
    fn load_preset(&mut self, index: usize) { self.params = BSRACK_PRESETS[index.min(BSRACK_PRESETS.len() - 1)].2; }
    fn set_sample_rate(&mut self, sr: f32) { self.sr = sr.max(8000.0); }
    fn reset(&mut self) {
        self.sat = Adaa1Tanh::new();
        self.filter.reset();
        self.env.reset();
        self.p1 = 0.0;
        self.p2 = 0.0;
        self.psub = 0.0;
        self.gate = false;
    }
    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let sr = self.sr;
        let inv_sr = 1.0 / sr;
        let mut ev_idx = 0;
        for i in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= i {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } if velocity > 0.0 => {
                        self.note = note;
                        self.vel = velocity;
                        self.gate = true;
                        self.env.gate_on();
                    }
                    SympEventKind::NoteOff { note } | SympEventKind::NoteOn { note, .. } => {
                        if note == self.note {
                            self.gate = false;
                            self.env.gate_off();
                        }
                    }
                    _ => {}
                }
                ev_idx += 1;
            }
            let e = self.env.next(self.params[8], self.params[9], self.params[10], self.params[11], sr);
            if e <= 1e-6 && !self.gate {
                out_l[i] = 0.0;
                out_r[i] = 0.0;
                continue;
            }
            let f1 = midi_to_hz(self.note as f32);
            let f2 = midi_to_hz(self.note as f32 + self.params[1]);
            let dt1 = (f1 * inv_sr).clamp(1e-5, 0.45);
            let dt2 = (f2 * inv_sr).clamp(1e-5, 0.45);
            self.p1 = (self.p1 + dt1).fract();
            self.p2 = (self.p2 + dt2).fract();
            self.psub = (self.psub + dt1 * 0.5).fract();
            let o1 = match self.params[0].round() as usize {
                0 => tri_wave(self.p1),
                1 => blep_saw(self.p1, dt1),
                _ => blep_pulse(self.p1, dt1, 0.5),
            };
            let o2 = blep_saw(self.p2, dt2);
            let sub = blep_pulse(self.psub, dt1 * 0.5, 0.5) * self.params[2];
            let sig = ((o1 * 0.5 + o2 * 0.4 + sub * 0.6) * (1.0 + self.params[6] * 2.5)).tanh();
            let fmode = if self.params[3] >= 0.5 { 0 } else { 2 };
            let cutoff = (self.params[4] * (2.0_f32).powf(e * self.params[7] * 4.2)).clamp(30.0, sr * 0.42);
            let f_out = self.filter.tick(sig, cutoff, self.params[5], fmode, sr);
            let out = soft_limit(self.sat.process(f_out * e * self.vel * 1.25));
            out_l[i] = out;
            out_r[i] = out;
        }
    }
}

// ============================================================================
// 6. SympVirusVEngine — HyperSaw + 3-Op FM + Dual Multimode Filters
// ============================================================================

pub const VIRUSV_PARAM_COUNT: usize = 39;

pub const VIRUSV_PARAM_SPECS: [ParamSpec; VIRUSV_PARAM_COUNT] = [
    ParamSpec::new(0, "HyperSaw Detune", "Osc", 0.0, 1.0, 0.42, "", false),
    ParamSpec::new(1, "FM Amount", "Osc", 0.0, 1.0, 0.20, "", false),
    ParamSpec::new(2, "Sub Osc", "Osc", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(3, "Cutoff", "Filter", 30.0, 18000.0, 2200.0, "Hz", false),
    ParamSpec::new(4, "Resonance", "Filter", 0.0, 3.8, 1.35, "", false),
    ParamSpec::new(5, "Filter Mode", "Filter", 0.0, 14.0, 0.0, "", true),
    ParamSpec::new(6, "Env -> Filter", "Filter", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(7, "Stereo Spread", "Master", 0.0, 1.0, 0.70, "", false),
    ParamSpec::new(8, "Attack", "Env", 0.002, 2.0, 0.012, "s", false),
    ParamSpec::new(9, "Decay", "Env", 0.02, 3.0, 0.55, "s", false),
    ParamSpec::new(10, "Sustain", "Env", 0.0, 1.0, 0.70, "", false),
    ParamSpec::new(11, "Release", "Env", 0.01, 4.0, 0.45, "s", false),
    ParamSpec::new(12, "Wave 1", "Osc", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(13, "Semi 1", "Osc", -24.0, 24.0, 0.0, "st", true),
    ParamSpec::new(14, "Fine 1", "Osc", -50.0, 50.0, 0.0, "ct", false),
    ParamSpec::new(15, "Width 1", "Osc", 0.05, 0.95, 0.5, "", false),
    ParamSpec::new(16, "Wave 2", "Osc", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(17, "Semi 2", "Osc", -24.0, 24.0, 0.0, "st", true),
    ParamSpec::new(18, "Width 2", "Osc", 0.05, 0.95, 0.5, "", false),
    ParamSpec::new(19, "Sync", "Osc", 0.0, 1.0, 0.0, "", true),
    ParamSpec::new(20, "Level 1", "Osc", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(21, "Level 2", "Osc", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(22, "LFO 1 Rate", "LFO", 0.1, 15.0, 3.0, "Hz", false),
    ParamSpec::new(23, "LFO 1 Amount", "LFO", 0.0, 1.0, 0.0, "", false),
    ParamSpec::new(24, "LFO 2 Rate", "LFO", 0.1, 15.0, 5.0, "Hz", false),
    ParamSpec::new(25, "LFO 2 Amount", "LFO", 0.0, 1.0, 0.0, "", false),
    ParamSpec::new(26, "Filter Attack", "Filter", 0.002, 2.0, 0.012, "s", false),
    ParamSpec::new(27, "Filter Decay", "Filter", 0.02, 3.0, 0.55, "s", false),
    ParamSpec::new(28, "Filter Sustain", "Filter", 0.0, 1.0, 0.7, "", false),
    ParamSpec::new(29, "Filter Release", "Filter", 0.01, 4.0, 0.45, "s", false),
    ParamSpec::new(30, "Key Tracking", "Filter", -1.0, 1.0, 0.0, "", false),
    ParamSpec::new(31, "LFO 1 to Pitch", "Mod", -1.0, 1.0, 0.0, "", false),
    ParamSpec::new(32, "LFO 2 to Cutoff", "Mod", -1.0, 1.0, 0.0, "", false),
    ParamSpec::new(33, "FX Mix", "FX", 0.0, 1.0, 0.0, "", false),
    ParamSpec::new(34, "FX Time", "FX", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(35, "FX Type", "FX", 0.0, 3.0, 0.0, "", true),
    ParamSpec::new(36, "Split Envelope", "Mod", 0.0, 1.0, 0.0, "", true),
    ParamSpec::new(37, "Invert 1", "Mod", 0.0, 1.0, 0.0, "", true),
    ParamSpec::new(38, "Invert 2", "Mod", 0.0, 1.0, 0.0, "", true),
];

// Preserve the first twelve automation slots and the original preset tables.
fn virus_patch(index: usize) -> [f32; VIRUSV_PARAM_COUNT] {
    let mut values = VIRUSV_PARAM_SPECS.map(|spec| spec.default);
    values[..12].copy_from_slice(&VIRUSV_PRESETS[index.min(VIRUSV_PRESETS.len()-1)].2);
    values
}

fn virus_wave(mode: f32, phase: f32, step: f32, width: f32) -> f32 {
    match mode as u8 {
        1 => blep_pulse(phase, step, width),
        2 => tri_wave(phase),
        3 => (phase * 2.0 * PI).sin(),
        _ => blep_saw(phase, step),
    }
}

const VIRUSV_PRESETS: [(&str, &str, [f32; 12]); 3] = [
    ("HyperSaw Trance", "Lead", [0.55, 0.10, 0.40, 2600.0, 1.35, 0.0, 0.60, 0.80, 0.008, 0.50, 0.75, 0.35]),
    ("FM Glass Pad", "Pad", [0.25, 0.65, 0.20, 1800.0, 1.60, 9.0, 0.45, 0.85, 0.18, 0.90, 0.80, 0.90]),
    ("Acid Reese", "Bass", [0.75, 0.30, 0.70, 900.0, 2.40, 0.0, 0.70, 0.65, 0.004, 0.35, 0.55, 0.18]),
];

// One stereo delay line serves both chorus and echo. Allocate only at construction.
struct VirusFx {
    line: alloc::boxed::Box<[[f32; 2]]>,
    cursor: usize,
    phase: f32,
    allpass: [[f32; 4]; 2],
    plate: crate::primitives::PlateReverb,
}
impl VirusFx {
    fn new(sr: f32) -> Self {
        Self {
            line: alloc::vec![[0.; 2]; 65536].into_boxed_slice(),
            cursor: 0,
            phase: 0.,
            allpass: [[0.; 4]; 2],
            plate: crate::primitives::PlateReverb::new(sr),
        }
    }
    fn clear(&mut self) {
        self.line.fill([0.; 2]);
        self.cursor = 0;
        self.phase = 0.;
        self.allpass = [[0.; 4]; 2];
        self.plate.clear();
    }
    fn process(&mut self, dry: [f32; 2], sr: f32, p: &[f32]) -> [f32; 2] {
        let mix = p[33];
        if mix == 0. { return dry; }
        let time = p[34];
        let mode = p[35] as usize;
        let mut wet = dry;
        if mode == 3 {
            let (l,r) = self.plate.process(dry[0],dry[1],time,0.42);
            wet = [l,r];
        } else {
            self.phase = (self.phase + (0.1 + 2. * time) / sr).fract();
            let sweep = (2. * PI * self.phase).sin();
            for ch in 0..2 {
                let lfo = if ch == 0 { sweep } else { -sweep };
                if mode == 1 {
                    let a = 0.64 + 0.28 * lfo;
                    for z in &mut self.allpass[ch] {
                        let y = *z - a * wet[ch];
                        *z = wet[ch] + a * y;
                        wet[ch] = y;
                    }
                } else {
                    let seconds = if mode == 0 { 0.014 + 0.004 * lfo } else { 0.04 + 0.56 * time };
                    let d = (seconds * sr).clamp(1.,65534.);
                    let i = self.cursor.wrapping_sub(d as usize) & 65535;
                    let s = self.line[i][ch];
                    wet[ch] = s + (self.line[i.wrapping_sub(1) & 65535][ch] - s) * d.fract();
                    self.line[self.cursor][ch] = dry[ch] + if mode == 2 { wet[ch] * 0.42 } else { 0. };
                }
            }
            self.cursor = (self.cursor + 1) & 65535;
        }
        [0,1].map(|ch| dry[ch] + mix * (wet[ch] - dry[ch]))
    }
}

pub struct SympVirusVEngine {
    fx: VirusFx,
    sub_phase: [f32; MATRIX_VOICES],
    sr: f32,
    params: [f32; VIRUSV_PARAM_COUNT],
    sat: Adaa1Tanh,
    lfo: [f32; 2],
    filter_env: [AdsrEnv; MATRIX_VOICES],
    voices: [MatrixVoice; MATRIX_VOICES],
    next_voice: usize,
}

impl SympVirusVEngine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sr: sample_rate.max(8000.0),
            params: virus_patch(0),
            fx: VirusFx::new(sample_rate),
            sub_phase: [0.; MATRIX_VOICES],
            lfo: [0.0;2],
            filter_env: [AdsrEnv::new(); MATRIX_VOICES],
            sat: Adaa1Tanh::new(),
            voices: [MatrixVoice::new(); MATRIX_VOICES],
            next_voice: 0,
        }
    }

    fn alloc_voice(&mut self, note: u8, vel: f32) {
        for (idx,v) in self.voices.iter_mut().enumerate() {
            if v.active && v.note == note {
                v.vel = vel;
                v.gate = true;
                v.env.gate_on(); self.filter_env[idx].gate_on();
                return;
            }
        }
        for (idx,v) in self.voices.iter_mut().enumerate() {
            if !v.active {
                v.active = true;
                v.gate = true;
                v.note = note;
                v.vel = vel;
                v.env.gate_on(); self.filter_env[idx].gate_on();
                return;
            }
        }
        let idx = self.next_voice % MATRIX_VOICES;
        self.next_voice = (idx + 1) % MATRIX_VOICES;
        let v = &mut self.voices[idx];
        v.active = true;
        v.gate = true;
        v.note = note;
        v.vel = vel;
        v.env.gate_on(); self.filter_env[idx].gate_on();
    }
}

impl SympInstrument for SympVirusVEngine {
    fn instrument_id(&self) -> &'static str { "org.symp.virusv" }
    fn display_name(&self) -> &'static str { "SYMP Virus-V" }
    fn category(&self) -> &'static str { "Synth" }
    fn param_specs(&self) -> &'static [ParamSpec] { &VIRUSV_PARAM_SPECS }
    fn get_param(&self, id: u32) -> f32 { self.params.get(id as usize).copied().unwrap_or(0.0) }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(s) = VIRUSV_PARAM_SPECS.get(id as usize) {
            self.params[id as usize] = s.clamp(value);
        }
    }
    fn preset_count(&self) -> usize { VIRUSV_PRESETS.len() }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(VIRUSV_PRESETS.len() - 1);
        PresetMeta { index: i, name: VIRUSV_PRESETS[i].0, category: VIRUSV_PRESETS[i].1, author: "Project SYMP" }
    }
    fn load_preset(&mut self, index: usize) { self.params = virus_patch(index); }
    fn set_sample_rate(&mut self, sr: f32) { self.sr = sr.max(8000.0); self.fx.plate.set_sample_rate(self.sr); }
    fn reset(&mut self) {
        self.sat = Adaa1Tanh::new();
        self.lfo = [0.0;2];
        self.fx.clear();
        self.sub_phase.fill(0.);
        self.next_voice = 0;
        self.filter_env.fill(AdsrEnv::new());
        for v in &mut self.voices { v.reset(); }
    }
    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let sr = self.sr;
        let inv_sr = 1.0 / sr;
        let fmode = self.params[5].round().clamp(0.0, 14.0) as usize;
        let spread = self.params[7];
        let p = self.params;
        let ratio1 = ((p[13] + p[14] * 0.01) / 12.0).exp2();
        let ratio2 = (p[17] / 12.0).exp2();
        let mut ev_idx = 0;

        for i in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= i {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } if velocity > 0.0 => self.alloc_voice(note, velocity),
                    SympEventKind::NoteOff { note } | SympEventKind::NoteOn { note, .. } => {
                        for (idx,v) in self.voices.iter_mut().enumerate() {
                            if v.active && v.note == note {
                                v.gate = false;
                                v.env.gate_off(); self.filter_env[idx].gate_off();
                            }
                        }
                    }
                    _ => {}
                }
                ev_idx += 1;
            }
            self.lfo[0] = (self.lfo[0]+p[22]*inv_sr).fract();
            self.lfo[1] = (self.lfo[1]+p[24]*inv_sr).fract();
            let l1 = (self.lfo[0]*2.0*PI).sin()*(1.0-2.0*p[37]);
            let l2 = (self.lfo[1]*2.0*PI).sin()*(1.0-2.0*p[38]);
            let pitch = (l1*p[31]).exp2();
            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;
            for (v_idx, v) in self.voices.iter_mut().enumerate() {
                if !v.active { continue; }
                let e = v.env.next(self.params[8], self.params[9], self.params[10], self.params[11], sr);
                if e <= 1e-6 && !v.gate {
                    v.active = false;
                    continue;
                }
                let f = midi_to_hz(v.note as f32);
                let dt = (f * inv_sr * ratio1 * pitch).clamp(1e-5,0.45);
                let dt_det = (f*(1.0+p[0]*0.025)*inv_sr*ratio2*pitch).clamp(1e-5,0.45);
                v.p1 = (v.p1 + dt).fract();
                v.p2 = if p[19]>0.5 && v.p1<dt { 0.0 } else { (v.p2+dt_det).fract() };
                let fm = (v.p2*2.0*PI).sin()*p[1]*0.25;
                let s1 = virus_wave(p[12], (v.p1+fm).rem_euclid(1.0),dt,p[15]);
                let s2 = virus_wave(p[16], v.p2,dt_det,p[18]);
                self.sub_phase[v_idx] = (self.sub_phase[v_idx]+dt*0.5).fract();
                let sub = blep_pulse(self.sub_phase[v_idx],dt*0.5,0.5)*p[2];
                let sig = (s1*p[20]+s2*p[21]+sub*0.4)*0.65;
                let fe = self.filter_env[v_idx].next(p[26],p[27],p[28],p[29],sr);
                let env = if p[36]>0.5 {fe} else {e};
                let octaves = env*p[6]*3.8 + (v.note as f32-60.0)*p[30]/12.0
                    + l1*p[23]*2.0 + l2*p[32]*2.0;
                let cutoff = (p[3]*octaves.exp2()).clamp(30.0,sr*0.42);
                let fout = v.filter.tick(sig, cutoff, self.params[4], fmode, sr) * e * v.vel * (1.0-p[25]*(0.5+0.5*l2));
                let pan = ((v_idx as f32 / (MATRIX_VOICES - 1) as f32) * 2.0 - 1.0) * spread * 0.5;
                sum_l += fout * (0.5 - pan * 0.5);
                sum_r += fout * (0.5 + pan * 0.5);
            }
            let [l, r] = self.fx.process([sum_l, sum_r], sr, &p);
            out_l[i] = soft_limit(self.sat.process(l * 1.4));
            out_r[i] = soft_limit(self.sat.process(r * 1.4));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_synth(inst: &mut dyn SympInstrument, note: u8) {
        let ev = [SympEvent {
            sample_offset: 0,
            kind: SympEventKind::NoteOn { note, velocity: 0.85 },
        }];
        let mut l = [0.0_f32; 512];
        let mut r = [0.0_f32; 512];
        inst.process(&ev, &mut l, &mut r);
        assert!(l.iter().all(|x| x.is_finite()));
        assert!(r.iter().all(|x| x.is_finite()));
        let peak = l.iter().map(|x| x.abs()).fold(0.0_f32, f32::max);
        assert!(peak > 0.01, "{} produced silence", inst.display_name());
    }

    #[test]
    fn all_four_analog_classics_render_cleanly() {
        let mut k20 = SympKorg20Engine::new(48_000.0);
        let mut sh101 = SympSh101Engine::new(48_000.0);
        let mut proone = SympProOneEngine::new(48_000.0);
        let mut matrix15 = SympMatrix15Engine::new(48_000.0);

        test_synth(&mut k20, 48);
        test_synth(&mut sh101, 40);
        test_synth(&mut proone, 45);
        for m in 0..15 {
            matrix15.set_param(0, m as f32);
            test_synth(&mut matrix15, 60);
        }
    }
}

#[test]
fn dense_virus_controls_change_audio_and_presets_reset_extensions() {
    let render = |params: &[(u32, f32)]| {
        let mut engine = SympVirusVEngine::new(48000.);
        for &(id, value) in params {
            engine.set_param(id, value);
        }
        let mut l = [0.; 4096];
        engine.process(&[SympEvent {
            sample_offset: 0,
            kind: SympEventKind::NoteOn { note: 60, velocity: 1. },
        }], &mut l, &mut [0.; 4096]);
        assert!(l.iter().all(|v| v.is_finite()));
        engine.load_preset(0);
        assert_eq!(engine.params, virus_patch(0));
        l
    };
    let base = render(&[]);
    for id in [12, 13, 16, 17, 19, 20, 21, 23, 25, 31, 32, 33] {
        assert_ne!(render(&[(id, 1.)]), base, "parameter {id}");
    }
    for mode in 0..4 {
        assert_ne!(render(&[(33, 0.5), (35, mode as f32)]), base);
    }
    assert_ne!(render(&[(36, 1.), (26, 1.)]), base);
}
