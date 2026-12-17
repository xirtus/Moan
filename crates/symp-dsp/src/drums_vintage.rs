// SPDX-License-Identifier: GPL-3.0-only
//! Project SYMP — Vintage Analog & Hybrid Drum Synthesizers (`drums_vintage.rs`).
//!
//! Clean-room, zero-dependency, zero-allocation, zero-ROM implementations of three
//! classic analog/hybrid drum machine topologies:
//! 1. `SympDrums808Engine` (`org.symp.drums808` — "SYMP Rhythm 808")
//! 2. `SympDrums909Engine` (`org.symp.drums909` — "SYMP Rhythm 909")
//! 3. `SympDrums606Engine` (`org.symp.drums606` — "SYMP Rhythm 606")

#[allow(unused_imports)]
use crate::no_std_math::{F64Ext, FloatExt};
use core::f32::consts::PI;
use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument};

use crate::primitives::Adaa1Tanh;
use crate::rng::DetRng;
use crate::space::soft_limit;

// ============================================================================
// Shared Analog Drum Primitives (Bridged-T, 6-Osc Metallic Bank, Biquad BPF/HPF)
// ============================================================================

#[derive(Clone, Copy)]
struct DrumBpf {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl DrumBpf {
    const fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_bpf(&mut self, freq: f32, q: f32, sr: f32) {
        let f = freq.clamp(20.0, sr * 0.45);
        let q = q.max(0.3);
        let w0 = 2.0 * PI * f / sr;
        let (sin_w, cos_w) = (w0.sin(), w0.cos());
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_hpf(&mut self, freq: f32, q: f32, sr: f32) {
        let f = freq.clamp(20.0, sr * 0.45);
        let q = q.max(0.3);
        let w0 = 2.0 * PI * f / sr;
        let (sin_w, cos_w) = (w0.sin(), w0.cos());
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let c = (1.0 + cos_w) * 0.5;
        self.b0 = c / a0;
        self.b1 = -(1.0 + cos_w) / a0;
        self.b2 = c / a0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline(always)]
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if y.abs() < 1e-24 && self.z1.abs() < 1e-24 {
            self.z1 = 0.0;
            self.z2 = 0.0;
        }
        y
    }
}

/// 6-oscillator Schmitt-trigger metallic square bank (classic 808/606 cymbal/hat source).
#[derive(Clone, Copy)]
struct MetallicBank {
    phases: [f32; 6],
    freqs: [f32; 6],
}

impl MetallicBank {
    const fn new(freqs: [f32; 6]) -> Self {
        Self {
            phases: [0.0; 6],
            freqs,
        }
    }

    fn reset(&mut self) {
        self.phases = [0.0; 6];
    }

    #[inline(always)]
    fn next(&mut self, sr: f32, tune_mult: f32) -> f32 {
        let mut sum = 0.0;
        let inv_sr = tune_mult / sr;
        for i in 0..6 {
            self.phases[i] += self.freqs[i] * inv_sr;
            if self.phases[i] >= 1.0 {
                self.phases[i] -= 1.0;
            }
            sum += if self.phases[i] < 0.5 { 1.0 } else { -1.0 };
        }
        sum * (1.0 / 6.0)
    }
}

#[derive(Clone, Copy)]
struct ResonatorVoice {
    phase: f32,
    freq: f32,
    pitch_env: f32,
    amp_env: f32,
    click_env: f32,
    vel: f32,
}

impl ResonatorVoice {
    const fn new() -> Self {
        Self {
            phase: 0.0,
            freq: 55.0,
            pitch_env: 0.0,
            amp_env: 0.0,
            click_env: 0.0,
            vel: 0.0,
        }
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.pitch_env = 0.0;
        self.amp_env = 0.0;
        self.click_env = 0.0;
        self.vel = 0.0;
    }
}

// ============================================================================
// Parameter Specs & Presets for Vintage Drum Machines (12 Params each)
// ============================================================================

pub const VINTAGE_DRUM_PARAM_COUNT: usize = 12;

pub const DRUM_808_PARAM_SPECS: [ParamSpec; 30] = [
    ParamSpec::new(0, "Kick Tune", "Kick", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(1, "Kick Decay", "Kick", 0.05, 1.8, 0.75, "s", false),
    ParamSpec::new(2, "Kick Tone", "Kick", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(3, "Snare Tune", "Snare", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(4, "Snare Tone", "Snare", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(5, "Snare Snappy", "Snare", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(6, "Hat Tune", "Metal", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(7, "Open Hat Decay", "Metal", 0.05, 1.5, 0.50, "s", false),
    ParamSpec::new(8, "Cymbal Decay", "Metal", 0.10, 2.5, 0.90, "s", false),
    ParamSpec::new(9, "Tom Tune", "Toms", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(10, "Analog Drive", "Master", 0.0, 1.0, 0.25, "", false),
    ParamSpec::new(11, "Master Level", "Master", 0.0, 1.5, 0.90, "", false),
    ParamSpec::new(12, "Kick Level", "Voice", 0.0, 1.5, 1.0, "", false),
    ParamSpec::new(13, "Snare Level", "Voice", 0.0, 1.5, 1.0, "", false),
    ParamSpec::new(14, "Low Tom Level", "Voice", 0.0, 1.5, 1.0, "", false),
    ParamSpec::new(15, "Mid Tom Level", "Voice", 0.0, 1.5, 1.0, "", false),
    ParamSpec::new(16, "High Tom Level", "Voice", 0.0, 1.5, 1.0, "", false),
    ParamSpec::new(17, "Rim Level", "Voice", 0.0, 1.5, 1.0, "", false),
    ParamSpec::new(18, "Clap Level", "Voice", 0.0, 1.5, 1.0, "", false),
    ParamSpec::new(19, "Cowbell Level", "Voice", 0.0, 1.5, 1.0, "", false),
    ParamSpec::new(20, "Cymbal Level", "Voice", 0.0, 1.5, 1.0, "", false),
    ParamSpec::new(21, "Open Hat Level", "Voice", 0.0, 1.5, 1.0, "", false),
    ParamSpec::new(22, "Closed Hat Level", "Voice", 0.0, 1.5, 1.0, "", false),
    ParamSpec::new(23, "Low Tom Tune", "Voice", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(24, "Mid Tom Tune", "Voice", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(25, "High Tom Tune", "Voice", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(26, "Rim Decay", "Voice", 0.003, 1.0, 0.012, "s", false),
    ParamSpec::new(27, "Clap Decay", "Voice", 0.003, 1.0, 0.11, "s", false),
    ParamSpec::new(28, "Cowbell Decay", "Voice", 0.003, 1.0, 0.18, "s", false),
    ParamSpec::new(29, "Closed Hat Decay", "Voice", 0.003, 1.0, 0.024, "s", false),
];

fn kit_808(index: usize) -> [f32; DRUM_808_PARAM_SPECS.len()] {
    let mut params=DRUM_808_PARAM_SPECS.map(|spec|spec.default);
    params[..12].copy_from_slice(&DRUM_808_PRESETS[index].2);
    params
}

const DRUM_808_PRESETS: [(&str, &str, [f32; 12]); 4] = [
    ("Classic Studio", "808", [0.0, 0.75, 0.45, 0.0, 0.55, 0.65, 0.0, 0.50, 0.90, 0.0, 0.25, 0.90]),
    ("Sub Boom", "808", [-3.0, 1.45, 0.25, -2.0, 0.45, 0.50, -2.0, 0.40, 0.80, -3.0, 0.35, 0.95]),
    ("Electro Crisp", "808", [2.0, 0.50, 0.70, 2.0, 0.70, 0.85, 3.0, 0.35, 0.70, 2.0, 0.40, 0.90]),
    ("Tape Saturated", "808", [-1.0, 0.95, 0.55, 0.0, 0.60, 0.75, -1.0, 0.65, 1.10, 0.0, 0.75, 0.88]),
];

// ============================================================================
// 1. SympDrums808Engine — Analog Bridged-T & 6-Osc Metallic Rhythm Machine
// ============================================================================

pub struct SympDrums808Engine {
    sr: f32,
    params: [f32; DRUM_808_PARAM_SPECS.len()],
    rng: DetRng,
    sat: Adaa1Tanh,
    metal: MetallicBank,
    kick: ResonatorVoice,
    snare_a: ResonatorVoice,
    snare_b: ResonatorVoice,
    snare_noise_env: f32,
    snare_hpf: DrumBpf,
    tom_lo: ResonatorVoice,
    tom_mid: ResonatorVoice,
    tom_hi: ResonatorVoice,
    clap_env: f32,
    clap_time: f32,
    clap_vel: f32,
    clap_bpf: DrumBpf,
    rim_env: f32,
    rim_phase_a: f32,
    rim_phase_b: f32,
    rim_vel: f32,
    cow_env: f32,
    cow_phase_a: f32,
    cow_phase_b: f32,
    cow_vel: f32,
    cow_bpf: DrumBpf,
    ch_env: f32,
    ch_vel: f32,
    oh_env: f32,
    oh_vel: f32,
    cym_env: f32,
    cym_vel: f32,
    hat_hpf: DrumBpf,
    cym_bpf: DrumBpf,
    maracas_env: f32,
    maracas_vel: f32,
    claves_env: f32,
    claves_phase: f32,
    claves_vel: f32,
}

impl SympDrums808Engine {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        let mut s = Self {
            sr,
            params: kit_808(0),
            rng: DetRng::new(0x8080_1980),
            sat: Adaa1Tanh::new(),
            metal: MetallicBank::new([205.3, 304.4, 369.6, 522.7, 540.0, 800.0]),
            kick: ResonatorVoice::new(),
            snare_a: ResonatorVoice::new(),
            snare_b: ResonatorVoice::new(),
            snare_noise_env: 0.0,
            snare_hpf: DrumBpf::new(),
            tom_lo: ResonatorVoice::new(),
            tom_mid: ResonatorVoice::new(),
            tom_hi: ResonatorVoice::new(),
            clap_env: 0.0,
            clap_time: 10.0,
            clap_vel: 0.0,
            clap_bpf: DrumBpf::new(),
            rim_env: 0.0,
            rim_phase_a: 0.0,
            rim_phase_b: 0.0,
            rim_vel: 0.0,
            cow_env: 0.0,
            cow_phase_a: 0.0,
            cow_phase_b: 0.0,
            cow_vel: 0.0,
            cow_bpf: DrumBpf::new(),
            ch_env: 0.0,
            ch_vel: 0.0,
            oh_env: 0.0,
            oh_vel: 0.0,
            cym_env: 0.0,
            cym_vel: 0.0,
            hat_hpf: DrumBpf::new(),
            cym_bpf: DrumBpf::new(),
            maracas_env: 0.0,
            maracas_vel: 0.0,
            claves_env: 0.0,
            claves_phase: 0.0,
            claves_vel: 0.0,
        };
        s.update_filters();
        s
    }

    fn update_filters(&mut self) {
        self.snare_hpf.set_hpf(1800.0, 0.7, self.sr);
        self.clap_bpf.set_bpf(1050.0, 1.4, self.sr);
        self.cow_bpf.set_bpf(2400.0, 2.2, self.sr);
        self.hat_hpf.set_hpf(6800.0, 0.85, self.sr);
        self.cym_bpf.set_bpf(5200.0, 0.80, self.sr);
    }

    fn trigger_note(&mut self, note: u8, vel: f32) {
        let v = vel.clamp(0.05, 1.0);
        match note {
            35 | 36 => {
                self.kick.phase = 0.0;
                self.kick.pitch_env = 1.0;
                self.kick.amp_env = 1.0;
                self.kick.click_env = 1.0;
                self.kick.vel = v;
            }
            37 => {
                self.rim_env = 1.0;
                self.rim_phase_a = 0.0;
                self.rim_phase_b = 0.0;
                self.rim_vel = v;
            }
            38 | 40 => {
                self.snare_a.phase = 0.0;
                self.snare_a.amp_env = 1.0;
                self.snare_a.vel = v;
                self.snare_b.phase = 0.0;
                self.snare_b.amp_env = 1.0;
                self.snare_b.vel = v;
                self.snare_noise_env = 1.0;
            }
            39 => {
                self.clap_env = 1.0;
                self.clap_time = 0.0;
                self.clap_vel = v;
            }
            41 | 43 | 64 => {
                self.tom_lo.phase = 0.0;
                self.tom_lo.pitch_env = 1.0;
                self.tom_lo.amp_env = 1.0;
                self.tom_lo.vel = v;
            }
            45 | 47 | 63 => {
                self.tom_mid.phase = 0.0;
                self.tom_mid.pitch_env = 1.0;
                self.tom_mid.amp_env = 1.0;
                self.tom_mid.vel = v;
            }
            48 | 50 | 62 => {
                self.tom_hi.phase = 0.0;
                self.tom_hi.pitch_env = 1.0;
                self.tom_hi.amp_env = 1.0;
                self.tom_hi.vel = v;
            }
            42 | 44 => {
                self.ch_env = 1.0;
                self.ch_vel = v;
                self.oh_env = 0.0; // Closed hat chokes open hat
            }
            46 => {
                self.oh_env = 1.0;
                self.oh_vel = v;
            }
            49 | 51 | 57 => {
                self.cym_env = 1.0;
                self.cym_vel = v;
            }
            56 => {
                self.cow_env = 1.0;
                self.cow_vel = v;
            }
            70 => {
                self.maracas_env = 1.0;
                self.maracas_vel = v;
            }
            75 => {
                self.claves_env = 1.0;
                self.claves_phase = 0.0;
                self.claves_vel = v;
            }
            _ => {}
        }
    }
}

impl SympInstrument for SympDrums808Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.drums808"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Rhythm 808"
    }
    fn category(&self) -> &'static str {
        "Drums"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &DRUM_808_PARAM_SPECS
    }
    fn get_param(&self, id: u32) -> f32 {
        self.params.get(id as usize).copied().unwrap_or(0.0)
    }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(spec) = DRUM_808_PARAM_SPECS.get(id as usize) {
            self.params[id as usize] = value.clamp(spec.min, spec.max);
        }
    }
    fn preset_count(&self) -> usize {
        DRUM_808_PRESETS.len()
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(DRUM_808_PRESETS.len() - 1);
        PresetMeta {
            index: i,
            name: DRUM_808_PRESETS[i].0,
            category: DRUM_808_PRESETS[i].1,
            author: "Project SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        let i = index.min(DRUM_808_PRESETS.len() - 1);
        self.params = kit_808(i);
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        self.update_filters();
    }
    fn reset(&mut self) {
        self.sat = Adaa1Tanh::new();
        self.metal.reset();
        self.kick.reset();
        self.snare_a.reset();
        self.snare_b.reset();
        self.snare_noise_env = 0.0;
        self.snare_hpf.reset();
        self.tom_lo.reset();
        self.tom_mid.reset();
        self.tom_hi.reset();
        self.clap_env = 0.0;
        self.clap_time = 10.0;
        self.clap_bpf.reset();
        self.rim_env = 0.0;
        self.cow_env = 0.0;
        self.cow_bpf.reset();
        self.ch_env = 0.0;
        self.oh_env = 0.0;
        self.cym_env = 0.0;
        self.hat_hpf.reset();
        self.cym_bpf.reset();
        self.maracas_env = 0.0;
        self.claves_env = 0.0;
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let sr = self.sr;
        let inv_sr = 1.0 / sr;

        let kick_tune = (2.0_f32).powf(self.params[0] / 12.0);
        let kick_dec = (-4.5 * inv_sr / self.params[1].max(0.05)).exp();
        let kick_tone = self.params[2];
        let snare_tune = (2.0_f32).powf(self.params[3] / 12.0);
        let snare_tone = self.params[4];
        let snare_snappy = self.params[5];
        let hat_tune = (2.0_f32).powf(self.params[6] / 12.0);
        let oh_dec = (-5.5 * inv_sr / self.params[7].max(0.05)).exp();
        let cym_dec = (-4.5 * inv_sr / self.params[8].max(0.1)).exp();
        let tom_tune = [23,24,25].map(|i| ((self.params[9]+self.params[i])/12.0).exp2());
        let clap_dec = (-inv_sr/self.params[27]).exp();
        let drive = 1.0 + self.params[10] * 2.5;
        let master = self.params[11];

        let pitch_dec = (-1.0 / (0.014 * sr)).exp();
        let click_dec = (-1.0 / (0.0022 * sr)).exp();
        let snare_body_dec = (-1.0 / (0.045 * sr)).exp();
        let snare_nz_dec = (-1.0 / (0.11 * sr)).exp();
        let tom_dec = (-1.0 / (0.14 * sr)).exp();
        let ch_dec = (-inv_sr/self.params[29]).exp();
        let rim_dec = (-inv_sr/self.params[26]).exp();
        let cow_dec = (-inv_sr/self.params[28]).exp();
        let mar_dec = (-1.0 / (0.015 * sr)).exp();
        let cla_dec = (-1.0 / (0.025 * sr)).exp();

        let mut ev_idx = 0;
        for i in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= i {
                if let SympEventKind::NoteOn { note, velocity } = events[ev_idx].kind {
                    if velocity > 0.0 {
                        self.trigger_note(note, velocity);
                    }
                }
                ev_idx += 1;
            }

            let noise = self.rng.next_bipolar();
            let mut mix_l = 0.0_f32;
            let mut mix_r = 0.0_f32;

            // Kick (Bridged-T + pitch sweep + click)
            if self.kick.amp_env > 1e-5 {
                let f = (48.0 + 135.0 * self.kick.pitch_env) * kick_tune;
                self.kick.phase = (self.kick.phase + f * inv_sr).fract();
                let body = (self.kick.phase * 2.0 * PI).sin();
                let sat_body = (body * (1.0 + kick_tone * 1.4)).tanh();
                let click = self.kick.click_env * (0.45 + 0.55 * kick_tone) * 0.4;
                let k_out = (sat_body * self.kick.amp_env + click) * self.kick.vel * 0.9 * self.params[12];
                mix_l += k_out;
                mix_r += k_out;
                self.kick.pitch_env *= pitch_dec;
                self.kick.amp_env *= kick_dec;
                self.kick.click_env *= click_dec;
            }

            // Snare (Dual Bridged-T + HPF noise snappy)
            if self.snare_a.amp_env > 1e-5 || self.snare_noise_env > 1e-5 {
                let fa = 180.0 * snare_tune;
                let fb = 330.0 * snare_tune;
                self.snare_a.phase = (self.snare_a.phase + fa * inv_sr).fract();
                self.snare_b.phase = (self.snare_b.phase + fb * inv_sr).fract();
                let body = (self.snare_a.phase * 2.0 * PI).sin() * (1.0 - snare_tone * 0.4)
                    + (self.snare_b.phase * 2.0 * PI).sin() * (0.4 + snare_tone * 0.6);
                let nz = self.snare_hpf.tick(noise) * self.snare_noise_env * snare_snappy;
                let s_out = (body * self.snare_a.amp_env * 0.45 + nz * 0.65) * self.snare_a.vel * self.params[13];
                mix_l += s_out;
                mix_r += s_out;
                self.snare_a.amp_env *= snare_body_dec;
                self.snare_noise_env *= snare_nz_dec;
            }

            // Clap (3-burst 10 ms sawtooth envelope + 1 kHz BPF noise tail)
            if self.clap_env > 1e-5 {
                let t = self.clap_time;
                let burst = if t < 0.030 {
                    let b = (t / 0.010).fract();
                    1.0 - b
                } else {
                    self.clap_env
                };
                let c_sig = self.clap_bpf.tick(noise) * burst * self.clap_vel * 1.4 * self.params[18];
                mix_l += c_sig;
                mix_r += c_sig;
                self.clap_time += inv_sr;
                if t >= 0.030 {
                    self.clap_env *= clap_dec;
                }
            }

            // Toms (Low 80 Hz, Mid 120 Hz, High 165 Hz)
            for (j,(tom, base_f, pan)) in [
                (&mut self.tom_lo, 80.0_f32, -0.25_f32),
                (&mut self.tom_mid, 120.0_f32, 0.0_f32),
                (&mut self.tom_hi, 165.0_f32, 0.25_f32),
            ].into_iter().enumerate() {
                if tom.amp_env > 1e-5 {
                    let f = (base_f + base_f * 0.65 * tom.pitch_env) * tom_tune[j];
                    tom.phase = (tom.phase + f * inv_sr).fract();
                    let s = (tom.phase * 2.0 * PI).sin() * tom.amp_env * tom.vel * 0.65 * self.params[14+j];
                    mix_l += s * (1.0 - pan * 0.5);
                    mix_r += s * (1.0 + pan * 0.5);
                    tom.pitch_env *= pitch_dec;
                    tom.amp_env *= tom_dec;
                }
            }

            // Rimshot & Claves
            if self.rim_env > 1e-5 {
                self.rim_phase_a = (self.rim_phase_a + 1667.0 * inv_sr).fract();
                self.rim_phase_b = (self.rim_phase_b + 455.0 * inv_sr).fract();
                let r_sig = ((self.rim_phase_a * 2.0 * PI).sin() * 0.6
                    + (self.rim_phase_b * 2.0 * PI).sin() * 0.4)
                    * self.rim_env
                    * self.rim_vel * self.params[17]
                    * 0.55;
                mix_l += r_sig;
                mix_r += r_sig;
                self.rim_env *= rim_dec;
            }
            if self.claves_env > 1e-5 {
                self.claves_phase = (self.claves_phase + 2500.0 * inv_sr).fract();
                let cl = (self.claves_phase * 2.0 * PI).sin() * self.claves_env * self.claves_vel * 0.5;
                mix_l += cl * 0.85;
                mix_r += cl * 1.15;
                self.claves_env *= cla_dec;
            }

            // Cowbell (540 Hz + 800 Hz square -> BPF)
            if self.cow_env > 1e-5 {
                self.cow_phase_a = (self.cow_phase_a + 540.0 * inv_sr).fract();
                self.cow_phase_b = (self.cow_phase_b + 800.0 * inv_sr).fract();
                let sq = (if self.cow_phase_a < 0.5 { 0.5 } else { -0.5 })
                    + (if self.cow_phase_b < 0.5 { 0.5 } else { -0.5 });
                let cw = self.cow_bpf.tick(sq) * self.cow_env * self.cow_vel * 0.7 * self.params[19];
                mix_l += cw * 1.1;
                mix_r += cw * 0.9;
                self.cow_env *= cow_dec;
            }

            // 6-Osc Metallic Bank (Closed Hat, Open Hat, Cymbal)
            if self.ch_env > 1e-5 || self.oh_env > 1e-5 || self.cym_env > 1e-5 {
                let m = self.metal.next(sr, hat_tune);
                let hat_sig = self.hat_hpf.tick(m);
                let cym_sig = self.cym_bpf.tick(m) * 0.6 + hat_sig * 0.4;
                let h_out = hat_sig * (self.ch_env * self.ch_vel * self.params[22] + self.oh_env * self.oh_vel * self.params[21]) * 0.65;
                let c_out = cym_sig * self.cym_env * self.cym_vel * 0.75 * self.params[20];
                mix_l += h_out * 0.92 + c_out * 1.08;
                mix_r += h_out * 1.08 + c_out * 0.92;
                self.ch_env *= ch_dec;
                self.oh_env *= oh_dec;
                self.cym_env *= cym_dec;
            }

            // Maracas
            if self.maracas_env > 1e-5 {
                let mr = noise * self.maracas_env * self.maracas_vel * 0.35;
                mix_l += mr * 1.1;
                mix_r += mr * 0.9;
                self.maracas_env *= mar_dec;
            }

            let l_sat = self.sat.process(mix_l * drive) / drive.sqrt();
            let r_sat = self.sat.process(mix_r * drive) / drive.sqrt();
            out_l[i] = soft_limit(l_sat * master);
            out_r[i] = soft_limit(r_sat * master);
        }
    }
}

// ============================================================================
// 2. SympDrums909Engine — Hybrid Analog + 6-Bit Procedural Metallic Rhythm
// ============================================================================

pub const DRUM_909_PARAM_SPECS: [ParamSpec; VINTAGE_DRUM_PARAM_COUNT] = [
    ParamSpec::new(0, "Kick Tune", "Kick", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(1, "Kick Attack", "Kick", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(2, "Kick Decay", "Kick", 0.08, 1.2, 0.50, "s", false),
    ParamSpec::new(3, "Snare Tune", "Snare", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(4, "Snare Tone", "Snare", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(5, "Snare Snappy", "Snare", 0.0, 1.0, 0.75, "", false),
    ParamSpec::new(6, "Hat Crunch (6-bit)", "Metal", 0.0, 1.0, 0.70, "", false),
    ParamSpec::new(7, "Open Hat Decay", "Metal", 0.05, 1.4, 0.45, "s", false),
    ParamSpec::new(8, "Cymbal Decay", "Metal", 0.15, 2.5, 1.10, "s", false),
    ParamSpec::new(9, "Tom Tune", "Toms", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(10, "Punch Drive", "Master", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(11, "Master Level", "Master", 0.0, 1.5, 0.90, "", false),
];

const DRUM_909_PRESETS: [(&str, &str, [f32; 12]); 4] = [
    ("House Classic", "909", [0.0, 0.65, 0.50, 0.0, 0.50, 0.75, 0.70, 0.45, 1.10, 0.0, 0.35, 0.90]),
    ("Techno Slam", "909", [-1.5, 0.90, 0.65, 1.0, 0.60, 0.85, 0.85, 0.55, 1.30, -1.0, 0.70, 0.92]),
    ("Tight Acid", "909", [1.5, 0.75, 0.32, 2.0, 0.65, 0.80, 0.60, 0.30, 0.80, 2.0, 0.45, 0.90]),
    ("Raw Hardware", "909", [0.0, 0.50, 0.45, -1.0, 0.45, 0.65, 0.95, 0.50, 1.20, 0.0, 0.55, 0.88]),
];

pub struct SympDrums909Engine {
    sr: f32,
    params: [f32; VINTAGE_DRUM_PARAM_COUNT],
    rng: DetRng,
    sat: Adaa1Tanh,
    metal: MetallicBank,
    kick: ResonatorVoice,
    snare_a: ResonatorVoice,
    snare_b: ResonatorVoice,
    snare_noise_env: f32,
    snare_hpf: DrumBpf,
    tom_lo: ResonatorVoice,
    tom_mid: ResonatorVoice,
    tom_hi: ResonatorVoice,
    clap_env: f32,
    clap_time: f32,
    clap_vel: f32,
    clap_bpf: DrumBpf,
    rim_env: f32,
    rim_phase: f32,
    rim_vel: f32,
    ch_env: f32,
    ch_vel: f32,
    oh_env: f32,
    oh_vel: f32,
    cym_env: f32,
    cym_vel: f32,
    hat_hpf: DrumBpf,
    cym_bpf: DrumBpf,
}

impl SympDrums909Engine {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        let mut s = Self {
            sr,
            params: DRUM_909_PRESETS[0].2,
            rng: DetRng::new(0x9090_1984),
            sat: Adaa1Tanh::new(),
            metal: MetallicBank::new([225.0, 318.0, 412.0, 567.0, 710.0, 945.0]),
            kick: ResonatorVoice::new(),
            snare_a: ResonatorVoice::new(),
            snare_b: ResonatorVoice::new(),
            snare_noise_env: 0.0,
            snare_hpf: DrumBpf::new(),
            tom_lo: ResonatorVoice::new(),
            tom_mid: ResonatorVoice::new(),
            tom_hi: ResonatorVoice::new(),
            clap_env: 0.0,
            clap_time: 10.0,
            clap_vel: 0.0,
            clap_bpf: DrumBpf::new(),
            rim_env: 0.0,
            rim_phase: 0.0,
            rim_vel: 0.0,
            ch_env: 0.0,
            ch_vel: 0.0,
            oh_env: 0.0,
            oh_vel: 0.0,
            cym_env: 0.0,
            cym_vel: 0.0,
            hat_hpf: DrumBpf::new(),
            cym_bpf: DrumBpf::new(),
        };
        s.update_filters();
        s
    }

    fn update_filters(&mut self) {
        self.snare_hpf.set_hpf(2100.0, 0.75, self.sr);
        self.clap_bpf.set_bpf(1250.0, 1.3, self.sr);
        self.hat_hpf.set_hpf(5800.0, 0.80, self.sr);
        self.cym_bpf.set_bpf(4600.0, 0.75, self.sr);
    }

    fn trigger_note(&mut self, note: u8, vel: f32) {
        let v = vel.clamp(0.05, 1.0);
        match note {
            35 | 36 => {
                self.kick.phase = 0.0;
                self.kick.pitch_env = 1.0;
                self.kick.amp_env = 1.0;
                self.kick.click_env = 1.0;
                self.kick.vel = v;
            }
            37 => {
                self.rim_env = 1.0;
                self.rim_phase = 0.0;
                self.rim_vel = v;
            }
            38 | 40 => {
                self.snare_a.phase = 0.0;
                self.snare_a.amp_env = 1.0;
                self.snare_a.vel = v;
                self.snare_b.phase = 0.0;
                self.snare_b.amp_env = 1.0;
                self.snare_b.vel = v;
                self.snare_noise_env = 1.0;
            }
            39 => {
                self.clap_env = 1.0;
                self.clap_time = 0.0;
                self.clap_vel = v;
            }
            41 | 43 => {
                self.tom_lo.phase = 0.0;
                self.tom_lo.pitch_env = 1.0;
                self.tom_lo.amp_env = 1.0;
                self.tom_lo.vel = v;
            }
            45 | 47 => {
                self.tom_mid.phase = 0.0;
                self.tom_mid.pitch_env = 1.0;
                self.tom_mid.amp_env = 1.0;
                self.tom_mid.vel = v;
            }
            48 | 50 => {
                self.tom_hi.phase = 0.0;
                self.tom_hi.pitch_env = 1.0;
                self.tom_hi.amp_env = 1.0;
                self.tom_hi.vel = v;
            }
            42 | 44 => {
                self.ch_env = 1.0;
                self.ch_vel = v;
                self.oh_env = 0.0;
            }
            46 => {
                self.oh_env = 1.0;
                self.oh_vel = v;
            }
            49 | 51 | 57 => {
                self.cym_env = 1.0;
                self.cym_vel = v;
            }
            _ => {}
        }
    }
}

impl SympInstrument for SympDrums909Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.drums909"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Rhythm 909"
    }
    fn category(&self) -> &'static str {
        "Drums"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &DRUM_909_PARAM_SPECS
    }
    fn get_param(&self, id: u32) -> f32 {
        self.params.get(id as usize).copied().unwrap_or(0.0)
    }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(spec) = DRUM_909_PARAM_SPECS.get(id as usize) {
            self.params[id as usize] = value.clamp(spec.min, spec.max);
        }
    }
    fn preset_count(&self) -> usize {
        DRUM_909_PRESETS.len()
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(DRUM_909_PRESETS.len() - 1);
        PresetMeta {
            index: i,
            name: DRUM_909_PRESETS[i].0,
            category: DRUM_909_PRESETS[i].1,
            author: "Project SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        let i = index.min(DRUM_909_PRESETS.len() - 1);
        self.params = DRUM_909_PRESETS[i].2;
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        self.update_filters();
    }
    fn reset(&mut self) {
        self.sat = Adaa1Tanh::new();
        self.metal.reset();
        self.kick.reset();
        self.snare_a.reset();
        self.snare_b.reset();
        self.snare_noise_env = 0.0;
        self.snare_hpf.reset();
        self.tom_lo.reset();
        self.tom_mid.reset();
        self.tom_hi.reset();
        self.clap_env = 0.0;
        self.clap_time = 10.0;
        self.clap_bpf.reset();
        self.rim_env = 0.0;
        self.ch_env = 0.0;
        self.oh_env = 0.0;
        self.cym_env = 0.0;
        self.hat_hpf.reset();
        self.cym_bpf.reset();
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let sr = self.sr;
        let inv_sr = 1.0 / sr;

        let kick_tune = (2.0_f32).powf(self.params[0] / 12.0);
        let kick_atk = self.params[1];
        let kick_dec = (-4.5 * inv_sr / self.params[2].max(0.08)).exp();
        let snare_tune = (2.0_f32).powf(self.params[3] / 12.0);
        let snare_tone = self.params[4];
        let snare_snappy = self.params[5];
        let crunch = self.params[6];
        let oh_dec = (-5.5 * inv_sr / self.params[7].max(0.05)).exp();
        let cym_dec = (-4.0 * inv_sr / self.params[8].max(0.15)).exp();
        let tom_tune = (2.0_f32).powf(self.params[9] / 12.0);
        let drive = 1.0 + self.params[10] * 2.8;
        let master = self.params[11];

        let pitch_dec = (-1.0 / (0.011 * sr)).exp();
        let click_dec = (-1.0 / (0.0018 * sr)).exp();
        let snare_body_dec = (-1.0 / (0.038 * sr)).exp();
        let snare_nz_dec = (-1.0 / (0.095 * sr)).exp();
        let tom_dec = (-1.0 / (0.16 * sr)).exp();
        let ch_dec = (-1.0 / (0.022 * sr)).exp();
        let rim_dec = (-1.0 / (0.010 * sr)).exp();

        let mut ev_idx = 0;
        for i in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= i {
                if let SympEventKind::NoteOn { note, velocity } = events[ev_idx].kind {
                    if velocity > 0.0 {
                        self.trigger_note(note, velocity);
                    }
                }
                ev_idx += 1;
            }

            let noise = self.rng.next_bipolar();
            let mut mix_l = 0.0_f32;
            let mut mix_r = 0.0_f32;

            // 909 Kick (Tri-core VCO + waveshaper + punchy attack click)
            if self.kick.amp_env > 1e-5 {
                let f = (52.0 + 185.0 * self.kick.pitch_env) * kick_tune;
                self.kick.phase = (self.kick.phase + f * inv_sr).fract();
                let tri = 1.0 - 4.0 * (self.kick.phase - 0.5).abs();
                let body = (tri * 1.65).tanh();
                let click = (noise * 0.35 + 0.65) * self.kick.click_env * kick_atk * 0.55;
                let k_out = (body * self.kick.amp_env + click) * self.kick.vel * 0.92;
                mix_l += k_out;
                mix_r += k_out;
                self.kick.pitch_env *= pitch_dec;
                self.kick.amp_env *= kick_dec;
                self.kick.click_env *= click_dec;
            }

            // 909 Snare
            if self.snare_a.amp_env > 1e-5 || self.snare_noise_env > 1e-5 {
                let fa = 185.0 * snare_tune;
                let fb = 340.0 * snare_tune;
                self.snare_a.phase = (self.snare_a.phase + fa * inv_sr).fract();
                self.snare_b.phase = (self.snare_b.phase + fb * inv_sr).fract();
                let body = (self.snare_a.phase * 2.0 * PI).sin() * (1.0 - snare_tone * 0.35)
                    + (self.snare_b.phase * 2.0 * PI).sin() * (0.45 + snare_tone * 0.55);
                let nz = self.snare_hpf.tick(noise) * self.snare_noise_env * snare_snappy;
                let s_out = (body * self.snare_a.amp_env * 0.45 + nz * 0.72) * self.snare_a.vel;
                mix_l += s_out;
                mix_r += s_out;
                self.snare_a.amp_env *= snare_body_dec;
                self.snare_noise_env *= snare_nz_dec;
            }

            // 909 Clap
            if self.clap_env > 1e-5 {
                let t = self.clap_time;
                let burst = if t < 0.028 {
                    1.0 - (t / 0.009).fract()
                } else {
                    self.clap_env
                };
                let c_sig = self.clap_bpf.tick(noise) * burst * self.clap_vel * 1.45;
                mix_l += c_sig;
                mix_r += c_sig;
                self.clap_time += inv_sr;
                if t >= 0.028 {
                    self.clap_env *= (-1.0 / (0.10 * sr)).exp();
                }
            }

            // 909 Toms
            for (tom, base_f, pan) in [
                (&mut self.tom_lo, 95.0_f32, -0.28_f32),
                (&mut self.tom_mid, 145.0_f32, 0.0_f32),
                (&mut self.tom_hi, 205.0_f32, 0.28_f32),
            ] {
                if tom.amp_env > 1e-5 {
                    let f = (base_f + base_f * 0.75 * tom.pitch_env) * tom_tune;
                    tom.phase = (tom.phase + f * inv_sr).fract();
                    let s = (tom.phase * 2.0 * PI).sin() * tom.amp_env * tom.vel * 0.65;
                    mix_l += s * (1.0 - pan * 0.5);
                    mix_r += s * (1.0 + pan * 0.5);
                    tom.pitch_env *= pitch_dec;
                    tom.amp_env *= tom_dec;
                }
            }

            // 909 Rimshot
            if self.rim_env > 1e-5 {
                self.rim_phase = (self.rim_phase + 1580.0 * inv_sr).fract();
                let r_sig = (self.rim_phase * 2.0 * PI).sin() * self.rim_env * self.rim_vel * 0.55;
                mix_l += r_sig;
                mix_r += r_sig;
                self.rim_env *= rim_dec;
            }

            // 6-bit Procedural Metallic Hats & Cymbal
            if self.ch_env > 1e-5 || self.oh_env > 1e-5 || self.cym_env > 1e-5 {
                let raw = self.metal.next(sr, 1.0) * 0.65 + noise * 0.35;
                // 6-bit DAC quantization crunch (64 levels)
                let q = (raw * 32.0).round() / 32.0;
                let src = raw * (1.0 - crunch) + q * crunch;
                let hat_sig = self.hat_hpf.tick(src);
                let cym_sig = self.cym_bpf.tick(src) * 0.6 + hat_sig * 0.4;
                let h_out = hat_sig * (self.ch_env * self.ch_vel + self.oh_env * self.oh_vel) * 0.70;
                let c_out = cym_sig * self.cym_env * self.cym_vel * 0.80;
                mix_l += h_out * 0.90 + c_out * 1.10;
                mix_r += h_out * 1.10 + c_out * 0.90;
                self.ch_env *= ch_dec;
                self.oh_env *= oh_dec;
                self.cym_env *= cym_dec;
            }

            let l_sat = self.sat.process(mix_l * drive) / drive.sqrt();
            let r_sat = self.sat.process(mix_r * drive) / drive.sqrt();
            out_l[i] = soft_limit(l_sat * master);
            out_r[i] = soft_limit(r_sat * master);
        }
    }
}

// ============================================================================
// 3. SympDrums606Engine — Analog Drumatix (Bridged-T + 6-Osc Metal)
// ============================================================================

pub const DRUM_606_PARAM_SPECS: [ParamSpec; VINTAGE_DRUM_PARAM_COUNT] = [
    ParamSpec::new(0, "Kick Tune", "Kick", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(1, "Kick Decay", "Kick", 0.05, 0.8, 0.25, "s", false),
    ParamSpec::new(2, "Kick Punch", "Kick", 0.0, 1.0, 0.60, "", false),
    ParamSpec::new(3, "Snare Tune", "Snare", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(4, "Snare Tone", "Snare", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(5, "Snare Snappy", "Snare", 0.0, 1.0, 0.70, "", false),
    ParamSpec::new(6, "Hat Tune", "Metal", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(7, "Open Hat Decay", "Metal", 0.05, 1.2, 0.40, "s", false),
    ParamSpec::new(8, "Cymbal Decay", "Metal", 0.10, 2.0, 0.85, "s", false),
    ParamSpec::new(9, "Tom Tune", "Toms", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(10, "Analog Drive", "Master", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(11, "Master Level", "Master", 0.0, 1.5, 0.90, "", false),
];

const DRUM_606_PRESETS: [(&str, &str, [f32; 12]); 3] = [
    ("Drumatix Standard", "606", [0.0, 0.25, 0.60, 0.0, 0.55, 0.70, 0.0, 0.40, 0.85, 0.0, 0.30, 0.90]),
    ("Acid Companion", "606", [2.0, 0.20, 0.80, 1.0, 0.65, 0.85, 2.0, 0.32, 0.70, 1.0, 0.55, 0.92]),
    ("Lo-Fi Electro", "606", [-2.0, 0.40, 0.50, -1.5, 0.45, 0.60, -2.0, 0.55, 1.05, -2.0, 0.45, 0.88]),
];

pub struct SympDrums606Engine {
    sr: f32,
    params: [f32; VINTAGE_DRUM_PARAM_COUNT],
    rng: DetRng,
    sat: Adaa1Tanh,
    metal: MetallicBank,
    kick: ResonatorVoice,
    snare_a: ResonatorVoice,
    snare_noise_env: f32,
    snare_hpf: DrumBpf,
    tom_lo: ResonatorVoice,
    tom_hi: ResonatorVoice,
    ch_env: f32,
    ch_vel: f32,
    oh_env: f32,
    oh_vel: f32,
    cym_env: f32,
    cym_vel: f32,
    hat_hpf: DrumBpf,
    cym_bpf: DrumBpf,
}

impl SympDrums606Engine {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        let mut s = Self {
            sr,
            params: DRUM_606_PRESETS[0].2,
            rng: DetRng::new(0x6060_1981),
            sat: Adaa1Tanh::new(),
            metal: MetallicBank::new([200.1, 249.2, 369.4, 522.0, 683.0, 1105.0]),
            kick: ResonatorVoice::new(),
            snare_a: ResonatorVoice::new(),
            snare_noise_env: 0.0,
            snare_hpf: DrumBpf::new(),
            tom_lo: ResonatorVoice::new(),
            tom_hi: ResonatorVoice::new(),
            ch_env: 0.0,
            ch_vel: 0.0,
            oh_env: 0.0,
            oh_vel: 0.0,
            cym_env: 0.0,
            cym_vel: 0.0,
            hat_hpf: DrumBpf::new(),
            cym_bpf: DrumBpf::new(),
        };
        s.update_filters();
        s
    }

    fn update_filters(&mut self) {
        self.snare_hpf.set_hpf(2400.0, 0.75, self.sr);
        self.hat_hpf.set_hpf(7400.0, 0.85, self.sr);
        self.cym_bpf.set_bpf(6200.0, 0.80, self.sr);
    }

    fn trigger_note(&mut self, note: u8, vel: f32) {
        let v = vel.clamp(0.05, 1.0);
        match note {
            35 | 36 => {
                self.kick.phase = 0.0;
                self.kick.pitch_env = 1.0;
                self.kick.amp_env = 1.0;
                self.kick.click_env = 1.0;
                self.kick.vel = v;
            }
            38 | 40 => {
                self.snare_a.phase = 0.0;
                self.snare_a.amp_env = 1.0;
                self.snare_a.vel = v;
                self.snare_noise_env = 1.0;
            }
            41 | 43 | 45 => {
                self.tom_lo.phase = 0.0;
                self.tom_lo.pitch_env = 1.0;
                self.tom_lo.amp_env = 1.0;
                self.tom_lo.vel = v;
            }
            47 | 48 | 50 => {
                self.tom_hi.phase = 0.0;
                self.tom_hi.pitch_env = 1.0;
                self.tom_hi.amp_env = 1.0;
                self.tom_hi.vel = v;
            }
            42 | 44 => {
                self.ch_env = 1.0;
                self.ch_vel = v;
                self.oh_env = 0.0;
            }
            46 => {
                self.oh_env = 1.0;
                self.oh_vel = v;
            }
            49 | 51 | 57 => {
                self.cym_env = 1.0;
                self.cym_vel = v;
            }
            _ => {}
        }
    }
}

impl SympInstrument for SympDrums606Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.drums606"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Rhythm 606"
    }
    fn category(&self) -> &'static str {
        "Drums"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &DRUM_606_PARAM_SPECS
    }
    fn get_param(&self, id: u32) -> f32 {
        self.params.get(id as usize).copied().unwrap_or(0.0)
    }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(spec) = DRUM_606_PARAM_SPECS.get(id as usize) {
            self.params[id as usize] = value.clamp(spec.min, spec.max);
        }
    }
    fn preset_count(&self) -> usize {
        DRUM_606_PRESETS.len()
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(DRUM_606_PRESETS.len() - 1);
        PresetMeta {
            index: i,
            name: DRUM_606_PRESETS[i].0,
            category: DRUM_606_PRESETS[i].1,
            author: "Project SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        let i = index.min(DRUM_606_PRESETS.len() - 1);
        self.params = DRUM_606_PRESETS[i].2;
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        self.update_filters();
    }
    fn reset(&mut self) {
        self.sat = Adaa1Tanh::new();
        self.metal.reset();
        self.kick.reset();
        self.snare_a.reset();
        self.snare_noise_env = 0.0;
        self.snare_hpf.reset();
        self.tom_lo.reset();
        self.tom_hi.reset();
        self.ch_env = 0.0;
        self.oh_env = 0.0;
        self.cym_env = 0.0;
        self.hat_hpf.reset();
        self.cym_bpf.reset();
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let sr = self.sr;
        let inv_sr = 1.0 / sr;

        let kick_tune = (2.0_f32).powf(self.params[0] / 12.0);
        let kick_dec = (-4.5 * inv_sr / self.params[1].max(0.05)).exp();
        let kick_punch = self.params[2];
        let snare_tune = (2.0_f32).powf(self.params[3] / 12.0);
        let snare_snappy = self.params[5];
        let hat_tune = (2.0_f32).powf(self.params[6] / 12.0);
        let oh_dec = (-5.5 * inv_sr / self.params[7].max(0.05)).exp();
        let cym_dec = (-4.5 * inv_sr / self.params[8].max(0.1)).exp();
        let tom_tune = (2.0_f32).powf(self.params[9] / 12.0);
        let drive = 1.0 + self.params[10] * 2.2;
        let master = self.params[11];

        let pitch_dec = (-1.0 / (0.010 * sr)).exp();
        let click_dec = (-1.0 / (0.0015 * sr)).exp();
        let snare_body_dec = (-1.0 / (0.032 * sr)).exp();
        let snare_nz_dec = (-1.0 / (0.075 * sr)).exp();
        let tom_dec = (-1.0 / (0.11 * sr)).exp();
        let ch_dec = (-1.0 / (0.020 * sr)).exp();

        let mut ev_idx = 0;
        for i in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= i {
                if let SympEventKind::NoteOn { note, velocity } = events[ev_idx].kind {
                    if velocity > 0.0 {
                        self.trigger_note(note, velocity);
                    }
                }
                ev_idx += 1;
            }

            let noise = self.rng.next_bipolar();
            let mut mix_l = 0.0_f32;
            let mut mix_r = 0.0_f32;

            // 606 Kick (~56 Hz bridged-T)
            if self.kick.amp_env > 1e-5 {
                let f = (56.0 + 130.0 * self.kick.pitch_env) * kick_tune;
                self.kick.phase = (self.kick.phase + f * inv_sr).fract();
                let body = ((self.kick.phase * 2.0 * PI).sin() * (1.0 + kick_punch)).tanh();
                let click = self.kick.click_env * kick_punch * 0.35;
                let k_out = (body * self.kick.amp_env + click) * self.kick.vel * 0.9;
                mix_l += k_out;
                mix_r += k_out;
                self.kick.pitch_env *= pitch_dec;
                self.kick.amp_env *= kick_dec;
                self.kick.click_env *= click_dec;
            }

            // 606 Snare (~240 Hz resonator + bright HPF noise)
            if self.snare_a.amp_env > 1e-5 || self.snare_noise_env > 1e-5 {
                self.snare_a.phase = (self.snare_a.phase + 240.0 * snare_tune * inv_sr).fract();
                let body = (self.snare_a.phase * 2.0 * PI).sin() * self.snare_a.amp_env * 0.4;
                let nz = self.snare_hpf.tick(noise) * self.snare_noise_env * snare_snappy * 0.7;
                let s_out = (body + nz) * self.snare_a.vel;
                mix_l += s_out;
                mix_r += s_out;
                self.snare_a.amp_env *= snare_body_dec;
                self.snare_noise_env *= snare_nz_dec;
            }

            // 606 Toms (LT ~165 Hz, HT ~205 Hz)
            for (tom, base_f, pan) in [
                (&mut self.tom_lo, 165.0_f32, -0.22_f32),
                (&mut self.tom_hi, 205.0_f32, 0.22_f32),
            ] {
                if tom.amp_env > 1e-5 {
                    let f = (base_f + base_f * 0.45 * tom.pitch_env) * tom_tune;
                    tom.phase = (tom.phase + f * inv_sr).fract();
                    let s = (tom.phase * 2.0 * PI).sin() * tom.amp_env * tom.vel * 0.6;
                    mix_l += s * (1.0 - pan * 0.5);
                    mix_r += s * (1.0 + pan * 0.5);
                    tom.pitch_env *= pitch_dec;
                    tom.amp_env *= tom_dec;
                }
            }

            // 606 Metallic Hats & Cymbal
            if self.ch_env > 1e-5 || self.oh_env > 1e-5 || self.cym_env > 1e-5 {
                let m = self.metal.next(sr, hat_tune);
                let hat_sig = self.hat_hpf.tick(m);
                let cym_sig = self.cym_bpf.tick(m) * 0.65 + hat_sig * 0.35;
                let h_out = hat_sig * (self.ch_env * self.ch_vel + self.oh_env * self.oh_vel) * 0.65;
                let c_out = cym_sig * self.cym_env * self.cym_vel * 0.75;
                mix_l += h_out * 0.92 + c_out * 1.08;
                mix_r += h_out * 1.08 + c_out * 0.92;
                self.ch_env *= ch_dec;
                self.oh_env *= oh_dec;
                self.cym_env *= cym_dec;
            }

            let l_sat = self.sat.process(mix_l * drive) / drive.sqrt();
            let r_sat = self.sat.process(mix_r * drive) / drive.sqrt();
            out_l[i] = soft_limit(l_sat * master);
            out_r[i] = soft_limit(r_sat * master);
        }
    }
}

// ============================================================================
// 4. SympSp12Engine — 12-Bit 26.04 kHz Companding + SSM2044 LP Drum Machine
// ============================================================================

pub const DRUM_SP12_PARAM_SPECS: [ParamSpec; VINTAGE_DRUM_PARAM_COUNT] = [
    ParamSpec::new(0, "Kick Tune", "Kick", -12.0, 12.0, -2.0, "st", false),
    ParamSpec::new(1, "Kick Crunch", "Kick", 0.0, 1.0, 0.75, "", false),
    ParamSpec::new(2, "Kick Decay", "Kick", 0.08, 1.2, 0.45, "s", false),
    ParamSpec::new(3, "Snare Tune", "Snare", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(4, "Snare Body", "Snare", 0.0, 1.0, 0.60, "", false),
    ParamSpec::new(5, "Snare Snap", "Snare", 0.0, 1.0, 0.75, "", false),
    ParamSpec::new(6, "12-Bit Grit", "DAC", 0.0, 1.0, 0.85, "", false),
    ParamSpec::new(7, "SSM2044 Cutoff", "Filter", 400.0, 16000.0, 6800.0, "Hz", false),
    ParamSpec::new(8, "Cymbal Decay", "Metal", 0.10, 2.0, 0.90, "s", false),
    ParamSpec::new(9, "Tom Tune", "Toms", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(10, "Analog Drive", "Master", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(11, "Master Level", "Master", 0.0, 1.5, 0.95, "", false),
];

const DRUM_SP12_PRESETS: [(&str, &str, [f32; 12]); 3] = [
    ("Boom Bap 12-Bit", "SP-12", [-2.0, 0.75, 0.45, 0.0, 0.60, 0.75, 0.85, 6800.0, 0.90, 0.0, 0.45, 0.95]),
    ("Dusty Vinyl Chop", "SP-12", [-4.0, 0.90, 0.55, -2.0, 0.70, 0.65, 0.95, 4200.0, 0.75, -2.0, 0.65, 0.95]),
    ("Clean 26kHz Punch", "SP-12", [0.0, 0.55, 0.35, 1.0, 0.55, 0.85, 0.60, 11000.0, 1.05, 1.0, 0.30, 0.90]),
];

pub struct SympSp12Engine {
    sr: f32,
    params: [f32; VINTAGE_DRUM_PARAM_COUNT],
    rng: DetRng,
    sat: Adaa1Tanh,
    metal: MetallicBank,
    kick: ResonatorVoice,
    snare_a: ResonatorVoice,
    snare_noise_env: f32,
    snare_hpf: DrumBpf,
    tom_lo: ResonatorVoice,
    tom_hi: ResonatorVoice,
    ch_env: f32,
    ch_vel: f32,
    oh_env: f32,
    oh_vel: f32,
    lp_z: [f32; 4],
    hold_l: f32,
    hold_r: f32,
    clock_acc: f32,
}

impl SympSp12Engine {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        let mut s = Self {
            sr,
            params: DRUM_SP12_PRESETS[0].2,
            rng: DetRng::new(0x5B12_1985),
            sat: Adaa1Tanh::new(),
            metal: MetallicBank::new([218.0, 311.0, 419.0, 581.0, 743.0, 987.0]),
            kick: ResonatorVoice::new(),
            snare_a: ResonatorVoice::new(),
            snare_noise_env: 0.0,
            snare_hpf: DrumBpf::new(),
            tom_lo: ResonatorVoice::new(),
            tom_hi: ResonatorVoice::new(),
            ch_env: 0.0,
            ch_vel: 0.0,
            oh_env: 0.0,
            oh_vel: 0.0,
            lp_z: [0.0; 4],
            hold_l: 0.0,
            hold_r: 0.0,
            clock_acc: 0.0,
        };
        s.snare_hpf.set_hpf(1700.0, 0.7, sr);
        s
    }

    fn trigger_note(&mut self, note: u8, vel: f32) {
        let v = vel.clamp(0.05, 1.0);
        match note {
            35 | 36 => {
                self.kick.phase = 0.0;
                self.kick.pitch_env = 1.0;
                self.kick.amp_env = 1.0;
                self.kick.click_env = 1.0;
                self.kick.vel = v;
            }
            38 | 40 => {
                self.snare_a.phase = 0.0;
                self.snare_a.amp_env = 1.0;
                self.snare_a.vel = v;
                self.snare_noise_env = 1.0;
            }
            41 | 43 | 45 => {
                self.tom_lo.phase = 0.0;
                self.tom_lo.pitch_env = 1.0;
                self.tom_lo.amp_env = 1.0;
                self.tom_lo.vel = v;
            }
            47 | 48 | 50 => {
                self.tom_hi.phase = 0.0;
                self.tom_hi.pitch_env = 1.0;
                self.tom_hi.amp_env = 1.0;
                self.tom_hi.vel = v;
            }
            42 | 44 => {
                self.ch_env = 1.0;
                self.ch_vel = v;
                self.oh_env = 0.0;
            }
            46 | 49 | 51 => {
                self.oh_env = 1.0;
                self.oh_vel = v;
            }
            _ => {}
        }
    }
}

impl SympInstrument for SympSp12Engine {
    fn instrument_id(&self) -> &'static str { "org.symp.sp12" }
    fn display_name(&self) -> &'static str { "SYMP SP-1200" }
    fn category(&self) -> &'static str { "Drums" }
    fn param_specs(&self) -> &'static [ParamSpec] { &DRUM_SP12_PARAM_SPECS }
    fn get_param(&self, id: u32) -> f32 { self.params.get(id as usize).copied().unwrap_or(0.0) }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(s) = DRUM_SP12_PARAM_SPECS.get(id as usize) {
            self.params[id as usize] = value.clamp(s.min, s.max);
        }
    }
    fn preset_count(&self) -> usize { DRUM_SP12_PRESETS.len() }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(DRUM_SP12_PRESETS.len() - 1);
        PresetMeta { index: i, name: DRUM_SP12_PRESETS[i].0, category: DRUM_SP12_PRESETS[i].1, author: "Project SYMP" }
    }
    fn load_preset(&mut self, index: usize) { self.params = DRUM_SP12_PRESETS[index.min(DRUM_SP12_PRESETS.len() - 1)].2; }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        self.snare_hpf.set_hpf(1700.0, 0.7, self.sr);
    }
    fn reset(&mut self) {
        self.sat = Adaa1Tanh::new();
        self.metal.reset();
        self.kick.reset();
        self.snare_a.reset();
        self.snare_noise_env = 0.0;
        self.snare_hpf.reset();
        self.tom_lo.reset();
        self.tom_hi.reset();
        self.ch_env = 0.0;
        self.oh_env = 0.0;
        self.lp_z = [0.0; 4];
        self.hold_l = 0.0;
        self.hold_r = 0.0;
        self.clock_acc = 0.0;
    }
    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let sr = self.sr;
        let inv_sr = 1.0 / sr;
        let kick_tune = (2.0_f32).powf(self.params[0] / 12.0);
        let kick_dec = (-4.5 * inv_sr / self.params[2].max(0.08)).exp();
        let snare_tune = (2.0_f32).powf(self.params[3] / 12.0);
        let grit = self.params[6];
        let lp_c = 1.0 - (-2.0 * PI * self.params[7].clamp(400.0, sr * 0.42) * inv_sr).exp();
        let oh_dec = (-4.5 * inv_sr / self.params[8].max(0.1)).exp();
        let tom_tune = (2.0_f32).powf(self.params[9] / 12.0);
        let drive = 1.0 + self.params[10] * 2.5;
        let master = self.params[11];

        let pitch_dec = (-1.0 / (0.012 * sr)).exp();
        let click_dec = (-1.0 / (0.002 * sr)).exp();
        let snare_dec = (-1.0 / (0.042 * sr)).exp();
        let nz_dec = (-1.0 / (0.10 * sr)).exp();
        let tom_dec = (-1.0 / (0.14 * sr)).exp();
        let ch_dec = (-1.0 / (0.025 * sr)).exp();
        let clock_inc = 26_040.0 * inv_sr;

        let mut ev_idx = 0;
        for i in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= i {
                if let SympEventKind::NoteOn { note, velocity } = events[ev_idx].kind {
                    if velocity > 0.0 {
                        self.trigger_note(note, velocity);
                    }
                }
                ev_idx += 1;
            }
            let noise = self.rng.next_bipolar();
            let mut ml = 0.0_f32;
            let mut mr = 0.0_f32;
            if self.kick.amp_env > 1e-5 {
                let f = (48.0 + 145.0 * self.kick.pitch_env) * kick_tune;
                self.kick.phase = (self.kick.phase + f * inv_sr).fract();
                let b = ((self.kick.phase * 2.0 * PI).sin() * (1.0 + self.params[1] * 1.5)).tanh();
                let k = (b * self.kick.amp_env + self.kick.click_env * 0.45) * self.kick.vel * 0.9;
                ml += k; mr += k;
                self.kick.pitch_env *= pitch_dec;
                self.kick.amp_env *= kick_dec;
                self.kick.click_env *= click_dec;
            }
            if self.snare_a.amp_env > 1e-5 || self.snare_noise_env > 1e-5 {
                self.snare_a.phase = (self.snare_a.phase + 195.0 * snare_tune * inv_sr).fract();
                let b = (self.snare_a.phase * 2.0 * PI).sin() * self.snare_a.amp_env * self.params[4] * 0.55;
                let nz = self.snare_hpf.tick(noise) * self.snare_noise_env * self.params[5] * 0.7;
                let s = (b + nz) * self.snare_a.vel;
                ml += s; mr += s;
                self.snare_a.amp_env *= snare_dec;
                self.snare_noise_env *= nz_dec;
            }
            for (tom, bf, pan) in [(&mut self.tom_lo, 90.0_f32, -0.25_f32), (&mut self.tom_hi, 150.0_f32, 0.25_f32)] {
                if tom.amp_env > 1e-5 {
                    let f = (bf + bf * 0.6 * tom.pitch_env) * tom_tune;
                    tom.phase = (tom.phase + f * inv_sr).fract();
                    let s = (tom.phase * 2.0 * PI).sin() * tom.amp_env * tom.vel * 0.6;
                    ml += s * (1.0 - pan * 0.5); mr += s * (1.0 + pan * 0.5);
                    tom.pitch_env *= pitch_dec;
                    tom.amp_env *= tom_dec;
                }
            }
            if self.ch_env > 1e-5 || self.oh_env > 1e-5 {
                let m = self.metal.next(sr, 1.0) * 0.6 + noise * 0.4;
                let h = m * (self.ch_env * self.ch_vel + self.oh_env * self.oh_vel) * 0.55;
                ml += h * 0.92; mr += h * 1.08;
                self.ch_env *= ch_dec;
                self.oh_env *= oh_dec;
            }

            // 26.04 kHz sample-and-hold + 12-bit quantization + 4-pole SSM2044-style LPF
            self.clock_acc += clock_inc;
            if self.clock_acc >= 1.0 {
                self.clock_acc -= 1.0;
                let ql = (ml * 2048.0).round() / 2048.0;
                let qr = (mr * 2048.0).round() / 2048.0;
                self.hold_l = ml * (1.0 - grit) + ql * grit;
                self.hold_r = mr * (1.0 - grit) + qr * grit;
            }
            self.lp_z[0] += lp_c * (self.hold_l - self.lp_z[0]);
            self.lp_z[1] += lp_c * (self.lp_z[0] - self.lp_z[1]);
            self.lp_z[2] += lp_c * (self.hold_r - self.lp_z[2]);
            self.lp_z[3] += lp_c * (self.lp_z[2] - self.lp_z[3]);
            out_l[i] = soft_limit(self.sat.process(self.lp_z[1] * drive) * master / drive.sqrt());
            out_r[i] = soft_limit(self.sat.process(self.lp_z[3] * drive) * master / drive.sqrt());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trigger_and_render(inst: &mut dyn SympInstrument, note: u8) -> f32 {
        let ev = [SympEvent {
            sample_offset: 0,
            kind: SympEventKind::NoteOn { note, velocity: 0.9 },
        }];
        let mut l = [0.0_f32; 512];
        let mut r = [0.0_f32; 512];
        inst.process(&ev, &mut l, &mut r);
        assert!(l.iter().all(|x| x.is_finite()));
        assert!(r.iter().all(|x| x.is_finite()));
        l.iter().map(|x| x.abs()).fold(0.0_f32, f32::max)
    }

    #[test]
    fn vintage_drums_808_909_606_render_all_voices() {
        let mut d808 = SympDrums808Engine::new(48_000.0);
        let mut d909 = SympDrums909Engine::new(48_000.0);
        let mut d606 = SympDrums606Engine::new(48_000.0);
        for note in [36, 38, 39, 41, 42, 46, 49, 56] {
            assert!(trigger_and_render(&mut d808, note) > 0.01, "808 note {note}");
        }
        for note in [36, 38, 39, 41, 42, 46, 49] {
            assert!(trigger_and_render(&mut d909, note) > 0.01, "909 note {note}");
        }
        for note in [36, 38, 41, 42, 46, 49] {
            assert!(trigger_and_render(&mut d606, note) > 0.01, "606 note {note}");
        }
    }
}

#[test]
fn dense_808_levels_isolate_each_voice() {
    for (i, note) in [36, 38, 41, 45, 48, 37, 39, 56, 49, 46, 42].into_iter().enumerate() {
        let mut engine = SympDrums808Engine::new(48000.);
        let id = 12 + i as u32;
        for muted in [true, false] {
            engine.reset();
            engine.load_preset(0);
            if muted { engine.set_param(id, 0.); }
            let mut l = [0.; 4096];
            let mut r = [0.; 4096];
            engine.process(&[SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOn { note, velocity: 1. },
            }], &mut l, &mut r);
            assert!(l.iter().chain(&r).all(|s| s.is_finite()));
            let peak = l.iter().chain(&r).fold(0f32, |p, s| p.max(s.abs()));
            assert_eq!(peak < 1e-6, muted, "note {note} peak {peak}");
        }
    }
}
