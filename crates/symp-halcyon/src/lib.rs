//! # SYMP Halcyon
//!
//! A six-voice, two-DCO polysynth in pure Rust: DCO cross-mod and two sync
//! modes, a non-resonant high-pass, a 24 dB/oct resonant ladder, two RC
//! envelopes with key follow, a delayed LFO and a two-mode stereo chorus.
//! Poly, unison and solo assign modes, portamento.
//!
//! Halcyon is a clean-room design: it is modelled on the behaviour of mid-80s
//! two-DCO polysynths as described in public manuals and MIDI specs. It
//! contains no code, data or artwork from any other synth or plugin. It reads
//! and writes the 59-byte tone SysEx layout, so tone banks people own can be
//! loaded at runtime (see [`tone::parse_sysex`]).
//!
//! Licence: GPL-3.0-only (part of Moan).



pub mod dsp;
pub mod presets;
pub mod tone;

use dsp::{Adsr, Chorus, Dco, Ladder, OnePoleHp, Rng, Stage};
use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument};
pub use tone::{Tone, TONE_PARAMS};

pub const VOICES: usize = 6;
pub const NUM_PARAMS: usize = 50;

pub mod pid {
    pub const DCO1_RANGE: usize = 0;
    pub const DCO1_WAVE: usize = 1;
    pub const DCO1_TUNE: usize = 2;
    pub const DCO1_LFO: usize = 3;
    pub const DCO1_ENV: usize = 4;
    pub const DCO2_RANGE: usize = 5;
    pub const DCO2_WAVE: usize = 6;
    pub const DCO2_XMOD: usize = 7;
    pub const DCO2_TUNE: usize = 8;
    pub const DCO2_FINE: usize = 9;
    pub const DCO2_LFO: usize = 10;
    pub const DCO2_ENV: usize = 11;
    pub const DCO_DYN: usize = 12;
    pub const DCO_ENV_MODE: usize = 13;
    pub const MIX_DCO1: usize = 14;
    pub const MIX_DCO2: usize = 15;
    pub const MIX_ENV: usize = 16;
    pub const MIX_DYN: usize = 17;
    pub const MIX_ENV_MODE: usize = 18;
    pub const HPF: usize = 19;
    pub const VCF_CUTOFF: usize = 20;
    pub const VCF_RES: usize = 21;
    pub const VCF_LFO: usize = 22;
    pub const VCF_ENV: usize = 23;
    pub const VCF_KEY: usize = 24;
    pub const VCF_DYN: usize = 25;
    pub const VCF_ENV_MODE: usize = 26;
    pub const VCA_LEVEL: usize = 27;
    pub const VCA_DYN: usize = 28;
    pub const VCA_MODE: usize = 29;
    pub const CHORUS: usize = 30;
    pub const LFO_WAVE: usize = 31;
    pub const LFO_DELAY: usize = 32;
    pub const LFO_RATE: usize = 33;
    pub const ENV1_A: usize = 34;
    pub const ENV1_D: usize = 35;
    pub const ENV1_S: usize = 36;
    pub const ENV1_R: usize = 37;
    pub const ENV1_KEY: usize = 38;
    pub const ENV2_A: usize = 39;
    pub const ENV2_D: usize = 40;
    pub const ENV2_S: usize = 41;
    pub const ENV2_R: usize = 42;
    pub const ENV2_KEY: usize = 43;
    pub const ASSIGN: usize = 44;
    pub const PORTA: usize = 45;
    pub const BEND_RANGE: usize = 46;
    pub const UNISON_DETUNE: usize = 47;
    pub const VOLUME: usize = 48;
    pub const AFTERTOUCH_VIB: usize = 49;
}

const fn p(id: u32, name: &'static str, group: &'static str, min: f32, max: f32, def: f32, unit: &'static str, st: bool) -> ParamSpec {
    ParamSpec::new(id, name, group, min, max, def, unit, st)
}

pub static PARAMS: [ParamSpec; NUM_PARAMS] = [
    p(0, "DCO1 Range", "DCO1", 0.0, 3.0, 1.0, "16/8/4/2", true),
    p(1, "DCO1 Wave", "DCO1", 0.0, 3.0, 3.0, "noise/sq/pulse/saw", true),
    p(2, "DCO1 Tune", "DCO1", -12.0, 12.0, 0.0, "st", true),
    p(3, "DCO1 LFO", "DCO1", 0.0, 127.0, 0.0, "", false),
    p(4, "DCO1 Env", "DCO1", 0.0, 127.0, 0.0, "", false),
    p(5, "DCO2 Range", "DCO2", 0.0, 3.0, 1.0, "16/8/4/2", true),
    p(6, "DCO2 Wave", "DCO2", 0.0, 3.0, 3.0, "noise/sq/pulse/saw", true),
    p(7, "DCO2 Cross Mod", "DCO2", 0.0, 3.0, 0.0, "off/sync1/sync2/xmod", true),
    p(8, "DCO2 Tune", "DCO2", -12.0, 12.0, 0.0, "st", true),
    p(9, "DCO2 Fine", "DCO2", -50.0, 50.0, 6.0, "ct", false),
    p(10, "DCO2 LFO", "DCO2", 0.0, 127.0, 0.0, "", false),
    p(11, "DCO2 Env", "DCO2", 0.0, 127.0, 0.0, "", false),
    p(12, "DCO Dynamics", "DCO", 0.0, 3.0, 0.0, "", true),
    p(13, "DCO Env Mode", "DCO", 0.0, 3.0, 3.0, "-E2/E2/-E1/E1", true),
    p(14, "Mix DCO1", "Mixer", 0.0, 127.0, 110.0, "", false),
    p(15, "Mix DCO2", "Mixer", 0.0, 127.0, 100.0, "", false),
    p(16, "Mix Env", "Mixer", 0.0, 127.0, 0.0, "", false),
    p(17, "Mix Dynamics", "Mixer", 0.0, 3.0, 0.0, "", true),
    p(18, "Mix Env Mode", "Mixer", 0.0, 3.0, 3.0, "-E2/E2/-E1/E1", true),
    p(19, "HPF", "Filter", 0.0, 3.0, 0.0, "", true),
    p(20, "VCF Cutoff", "Filter", 0.0, 127.0, 70.0, "", false),
    p(21, "VCF Resonance", "Filter", 0.0, 127.0, 20.0, "", false),
    p(22, "VCF LFO", "Filter", 0.0, 127.0, 0.0, "", false),
    p(23, "VCF Env", "Filter", 0.0, 127.0, 50.0, "", false),
    p(24, "VCF Key Follow", "Filter", 0.0, 127.0, 64.0, "", false),
    p(25, "VCF Dynamics", "Filter", 0.0, 3.0, 1.0, "", true),
    p(26, "VCF Env Mode", "Filter", 0.0, 3.0, 3.0, "-E2/E2/-E1/E1", true),
    p(27, "VCA Level", "Amp", 0.0, 127.0, 110.0, "", false),
    p(28, "VCA Dynamics", "Amp", 0.0, 3.0, 1.0, "", true),
    p(29, "VCA Env Mode", "Amp", 0.0, 1.0, 1.0, "gate/E2", true),
    p(30, "Chorus", "Chorus", 0.0, 2.0, 1.0, "off/I/II", true),
    p(31, "LFO Wave", "LFO", 0.0, 2.0, 2.0, "rand/sq/tri", true),
    p(32, "LFO Delay", "LFO", 0.0, 127.0, 0.0, "", false),
    p(33, "LFO Rate", "LFO", 0.0, 127.0, 70.0, "", false),
    p(34, "ENV1 Attack", "ENV1", 0.0, 127.0, 0.0, "", false),
    p(35, "ENV1 Decay", "ENV1", 0.0, 127.0, 60.0, "", false),
    p(36, "ENV1 Sustain", "ENV1", 0.0, 127.0, 40.0, "", false),
    p(37, "ENV1 Release", "ENV1", 0.0, 127.0, 50.0, "", false),
    p(38, "ENV1 Key Follow", "ENV1", 0.0, 3.0, 0.0, "", true),
    p(39, "ENV2 Attack", "ENV2", 0.0, 127.0, 0.0, "", false),
    p(40, "ENV2 Decay", "ENV2", 0.0, 127.0, 60.0, "", false),
    p(41, "ENV2 Sustain", "ENV2", 0.0, 127.0, 100.0, "", false),
    p(42, "ENV2 Release", "ENV2", 0.0, 127.0, 50.0, "", false),
    p(43, "ENV2 Key Follow", "ENV2", 0.0, 3.0, 0.0, "", true),
    p(44, "Assign Mode", "Perform", 0.0, 2.0, 0.0, "poly/unison/solo", true),
    p(45, "Portamento", "Perform", 0.0, 127.0, 0.0, "", false),
    p(46, "Bend Range", "Perform", 0.0, 12.0, 2.0, "st", true),
    p(47, "Unison Detune", "Perform", 0.0, 127.0, 30.0, "", false),
    p(48, "Volume", "Perform", 0.0, 127.0, 100.0, "", false),
    p(49, "Aftertouch Vibrato", "Perform", 0.0, 127.0, 40.0, "", false),
];

#[inline]
fn n(v: f32) -> f32 { (v / 127.0).clamp(0.0, 1.0) }
#[inline]
fn st(v: f32) -> usize { v.round().max(0.0) as usize }
#[inline]
fn env_time(v: f32, max_decades: f32) -> f32 { 0.001 * 10f32.powf(n(v) * max_decades) }
#[inline]
fn dyn_scale(step: usize, vel: f32) -> f32 {
    let d = step.min(3) as f32 / 3.0;
    1.0 - d + d * vel
}
#[inline]
fn env_select(mode: usize, e1: f32, e2: f32) -> f32 {
    match mode.min(3) {
        0 => -e2,
        1 => e2,
        2 => -e1,
        _ => e1,
    }
}

#[derive(Clone, Copy)]
struct Voice {
    note: u8,
    gate: bool,
    held_by_pedal: bool,
    vel: f32,
    age: u64,
    pitch: f32,        // current (gliding) MIDI pitch
    target: f32,       // destination pitch
    detune: f32,       // unison spread in semitones
    dco1: Dco,
    dco2: Dco,
    env1: Adsr,
    env2: Adsr,
    gate_env: f32,
    lfo_fade: f32,
    lfo_timer: f32,
    hpf: OnePoleHp,
    vcf: Ladder,
    rng: Rng,
}

impl Voice {
    fn new(seed: u32) -> Self {
        Self {
            note: 0, gate: false, held_by_pedal: false, vel: 0.0, age: 0,
            pitch: 60.0, target: 60.0, detune: 0.0,
            dco1: Dco::new((seed % 97) as f32 / 97.0),
            dco2: Dco::new((seed % 61) as f32 / 61.0),
            env1: Adsr::new(), env2: Adsr::new(), gate_env: 0.0,
            lfo_fade: 0.0, lfo_timer: 0.0,
            hpf: OnePoleHp::default(), vcf: Ladder::default(),
            rng: Rng(0x9E37_79B9 ^ seed.wrapping_mul(2_654_435_761)),
        }
    }
    fn active(&self) -> bool {
        self.gate || self.env2.stage != Stage::Idle || self.env1.stage != Stage::Idle || self.gate_env > 1.0e-4
    }
}

pub struct SympHalcyonEngine {
    sr: f32,
    params: [f32; NUM_PARAMS],
    voices: [Voice; VOICES],
    chorus: std::boxed::Box<Chorus>,
    lfo_phase: f32,
    lfo_rand: f32,
    lfo_rng: Rng,
    bend: f32,
    mod_wheel: f32,
    pressure: f32,
    sustain: bool,
    age: u64,
    stack: [u8; 16],
    stack_len: usize,
    current_preset: usize,
    user_bank: std::vec::Vec<Tone>,
}

impl SympHalcyonEngine {
    pub fn new(sample_rate: f32) -> Self {
        let mut params = [0.0; NUM_PARAMS];
        for s in PARAMS.iter() {
            params[s.id as usize] = s.default;
        }
        let mut e = Self {
            sr: sample_rate.max(8000.0),
            params,
            voices: core::array::from_fn(|i| Voice::new(i as u32 * 7919 + 13)),
            chorus: std::boxed::Box::new(Chorus::new()),
            lfo_phase: 0.0,
            lfo_rand: 0.0,
            lfo_rng: Rng(0xC0FF_EE11),
            bend: 0.0,
            mod_wheel: 0.0,
            pressure: 0.0,
            sustain: false,
            age: 0,
            stack: [0; 16],
            stack_len: 0,
            current_preset: 0,
            user_bank: std::vec::Vec::new(),
        };
        e.load_preset(0);
        e
    }

    /// Apply a tone's 44 sound parameters (performance settings are kept). RT-safe.
    pub fn apply_tone(&mut self, t: &Tone) {
        self.params[..TONE_PARAMS].copy_from_slice(&t.params);
    }

    /// Current sound as a tone with `name`.
    pub fn current_tone(&self, name: &str) -> Tone {
        let mut nm = [b' '; 10];
        for (i, c) in name.bytes().filter(|c| (0x20..0x7f).contains(c)).take(10).enumerate() {
            nm[i] = c;
        }
        let mut params = [0.0; TONE_PARAMS];
        params.copy_from_slice(&self.params[..TONE_PARAMS]);
        Tone { name: nm, params }
    }

    /// Load every tone found in a SysEx file into the user bank, which follows
    /// the factory presets in the preset list. Allocates: call off the audio thread.
    pub fn import_sysex(&mut self, bytes: &[u8]) -> usize {
        let tones = tone::parse_sysex(bytes);
        let n = tones.len();
        self.user_bank.extend(tones);
        n
    }

    pub fn user_bank(&self) -> &[Tone] { &self.user_bank }

    /// Per-voice loudness (0..1) for voice meters.
    pub fn voice_levels(&self) -> [f32; VOICES] {
        let vca_env2 = self.params[pid::VCA_MODE] >= 0.5;
        core::array::from_fn(|i| {
            let v = &self.voices[i];
            if vca_env2 { v.env2.value.clamp(0.0, 1.0) } else { v.gate_env.clamp(0.0, 1.0) }
        })
    }

    /// Display name of preset `index` (factory or imported).
    pub fn preset_name(&self, index: usize) -> &str {
        if index < presets::FACTORY.len() {
            presets::FACTORY[index].name
        } else {
            self.user_bank.get(index - presets::FACTORY.len()).map_or("", |t| t.name_str())
        }
    }

    pub fn current_preset(&self) -> usize { self.current_preset }

    fn note_on(&mut self, note: u8, vel: f32) {
        let assign = st(self.params[pid::ASSIGN]).min(2);
        self.age += 1;
        if self.stack_len < self.stack.len() {
            self.stack[self.stack_len] = note;
            self.stack_len += 1;
        }
        let porta = self.params[pid::PORTA] > 0.5;
        match assign {
            0 => {
                // re-use a voice already on this note, else a free one, else the oldest
                let idx = self
                    .voices
                    .iter()
                    .position(|v| v.note == note && v.active())
                    .or_else(|| self.voices.iter().position(|v| !v.active()))
                    .unwrap_or_else(|| {
                        let mut best = 0;
                        for (i, v) in self.voices.iter().enumerate() {
                            let b = &self.voices[best];
                            let rank = |v: &Voice| (v.gate as u8, v.age);
                            if rank(v) < rank(b) { best = i; }
                        }
                        best
                    });
                let last = self.voices.iter().max_by_key(|v| v.age).map(|v| v.pitch).unwrap_or(note as f32);
                self.trigger(idx, note, vel, 0.0, porta, last, true);
            }
            1 => {
                let spread = n(self.params[pid::UNISON_DETUNE]) * 0.35;
                let legato = self.voices.iter().any(|v| v.gate);
                for i in 0..VOICES {
                    let d = (i as f32 - (VOICES as f32 - 1.0) * 0.5) / ((VOICES as f32 - 1.0) * 0.5) * spread;
                    let from = self.voices[i].pitch;
                    self.trigger(i, note, vel, d, porta || legato, from, !legato);
                }
            }
            _ => {
                let legato = self.voices[0].gate;
                let from = self.voices[0].pitch;
                self.trigger(0, note, vel, 0.0, porta || legato, from, !legato);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger(&mut self, i: usize, note: u8, vel: f32, detune: f32, glide: bool, from: f32, retrig: bool) {
        let age = self.age;
        let v = &mut self.voices[i];
        v.note = note;
        v.gate = true;
        v.held_by_pedal = false;
        v.vel = vel.clamp(0.0, 1.0);
        v.age = age;
        v.target = note as f32;
        v.detune = detune;
        v.pitch = if glide { from } else { note as f32 };
        if retrig || v.env2.stage == Stage::Idle {
            v.env1.gate_on();
            v.env2.gate_on();
            v.lfo_timer = 0.0;
            v.lfo_fade = 0.0;
        }
    }

    fn note_off(&mut self, note: u8) {
        if let Some(pos) = self.stack[..self.stack_len].iter().rposition(|&n| n == note) {
            self.stack.copy_within(pos + 1..self.stack_len, pos);
            self.stack_len -= 1;
        }
        let assign = st(self.params[pid::ASSIGN]).min(2);
        if assign != 0 && self.stack_len > 0 {
            // fall back to the previous held note (last-note priority), legato
            let prev = self.stack[self.stack_len - 1];
            let range = if assign == 1 { 0..VOICES } else { 0..1 };
            for i in range {
                let v = &mut self.voices[i];
                if v.gate && v.note == note {
                    v.note = prev;
                    v.target = prev as f32;
                    if self.params[pid::PORTA] < 0.5 { v.pitch = prev as f32; }
                }
            }
            return;
        }
        let sustain = self.sustain;
        for v in self.voices.iter_mut().filter(|v| v.gate && v.note == note) {
            if sustain {
                v.held_by_pedal = true;
            } else {
                v.gate = false;
                v.env1.gate_off();
                v.env2.gate_off();
            }
        }
    }

    fn release_pedal(&mut self) {
        for v in self.voices.iter_mut().filter(|v| v.held_by_pedal) {
            v.held_by_pedal = false;
            v.gate = false;
            v.env1.gate_off();
            v.env2.gate_off();
        }
    }

    fn handle(&mut self, ev: &SympEventKind) {
        match *ev {
            SympEventKind::NoteOn { note, velocity } => {
                if velocity <= 0.0 { self.note_off(note) } else { self.note_on(note, velocity) }
            }
            SympEventKind::NoteOff { note } => self.note_off(note),
            SympEventKind::PitchBend { semitones } => {
                let r = self.params[pid::BEND_RANGE].max(0.0);
                // hosts send +-2 st by default; rescale to our range
                self.bend = (semitones / 2.0).clamp(-1.0, 1.0) * r;
            }
            SympEventKind::ControlChange { cc, value } => match cc {
                1 => self.mod_wheel = value.clamp(0.0, 1.0),
                64 => {
                    let on = value >= 0.5;
                    if self.sustain && !on { self.release_pedal(); }
                    self.sustain = on;
                }
                120 | 123 => {
                    for v in self.voices.iter_mut() {
                        v.gate = false;
                        v.env1.gate_off();
                        v.env2.gate_off();
                    }
                    self.stack_len = 0;
                }
                _ => {}
            },
            SympEventKind::ChannelPressure { pressure } => self.pressure = pressure.clamp(0.0, 1.0),
            SympEventKind::ParamSet { .. } => {}
            _ => {}
        }
    }

    fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let sr = self.sr;
        let pr = self.params;
        // ---- block-rate derived values
        let lfo_hz = 0.06 * 2f32.powf(n(pr[pid::LFO_RATE]) * 9.0);
        let lfo_wave = st(pr[pid::LFO_WAVE]).min(2);
        let lfo_delay = n(pr[pid::LFO_DELAY]).powi(2) * 4.0;
        let r1 = st(pr[pid::DCO1_RANGE]).min(3) as f32 - 1.0;
        let r2 = st(pr[pid::DCO2_RANGE]).min(3) as f32 - 1.0;
        let w1 = st(pr[pid::DCO1_WAVE]).min(3) as u8;
        let w2 = st(pr[pid::DCO2_WAVE]).min(3) as u8;
        let xmod = st(pr[pid::DCO2_XMOD]).min(3);
        let off1 = r1 * 12.0 + pr[pid::DCO1_TUNE].round();
        let off2 = r2 * 12.0 + pr[pid::DCO2_TUNE].round() + pr[pid::DCO2_FINE] / 100.0;
        let lfo1 = n(pr[pid::DCO1_LFO]).powi(2) * 7.0;
        let lfo2 = n(pr[pid::DCO2_LFO]).powi(2) * 7.0;
        let envp1 = n(pr[pid::DCO1_ENV]).powi(2) * 24.0;
        let envp2 = n(pr[pid::DCO2_ENV]).powi(2) * 24.0;
        let vib = self.mod_wheel * 0.6 + self.pressure * n(pr[pid::AFTERTOUCH_VIB]) * 0.8;
        let mix1 = n(pr[pid::MIX_DCO1]);
        let mix2 = n(pr[pid::MIX_DCO2]);
        let mix_env = n(pr[pid::MIX_ENV]);
        let hpf_hz = [0.0, 110.0, 280.0, 650.0][st(pr[pid::HPF]).min(3)];
        let cutoff_oct = n(pr[pid::VCF_CUTOFF]) * 10.0;
        let res = n(pr[pid::VCF_RES]).powf(1.4);
        let vcf_lfo = n(pr[pid::VCF_LFO]) * 3.0;
        let vcf_env = n(pr[pid::VCF_ENV]) * 8.0;
        let vcf_key = n(pr[pid::VCF_KEY]);
        let level = n(pr[pid::VCA_LEVEL]).powi(2) * n(pr[pid::VOLUME]).powi(2);
        let vca_env2 = pr[pid::VCA_MODE] >= 0.5;
        let porta_t = n(pr[pid::PORTA]).powi(2) * 2.0;
        let glide_coef = if porta_t > 0.0005 { (-4.6 / (porta_t * sr)).exp() } else { 0.0 };
        let gate_coef = (-1.0 / (0.003 * sr)).exp();
        let chorus_mode = st(pr[pid::CHORUS]).min(2) as u8;
        let unison = st(pr[pid::ASSIGN]) == 1;
        let voice_gain = if unison { 0.42 } else { 0.9 };

        // per-voice envelope timing (key follow shortens times up the keyboard)
        for v in self.voices.iter_mut() {
            let k1 = st(pr[pid::ENV1_KEY]).min(3) as f32 / 3.0;
            let k2 = st(pr[pid::ENV2_KEY]).min(3) as f32 / 3.0;
            let kf1 = 2f32.powf(-(v.pitch - 60.0) / 12.0 * k1);
            let kf2 = 2f32.powf(-(v.pitch - 60.0) / 12.0 * k2);
            v.env1.set(env_time(pr[pid::ENV1_A], 3.5) * kf1, env_time(pr[pid::ENV1_D], 4.0) * kf1, n(pr[pid::ENV1_S]), env_time(pr[pid::ENV1_R], 4.0) * kf1, sr);
            v.env2.set(env_time(pr[pid::ENV2_A], 3.5) * kf2, env_time(pr[pid::ENV2_D], 4.0) * kf2, n(pr[pid::ENV2_S]), env_time(pr[pid::ENV2_R], 4.0) * kf2, sr);
        }

        for s in 0..out_l.len() {
            // global LFO
            self.lfo_phase += lfo_hz / sr;
            if self.lfo_phase >= 1.0 {
                self.lfo_phase -= 1.0;
                self.lfo_rand = self.lfo_rng.next_f32();
            }
            let lfo = match lfo_wave {
                0 => self.lfo_rand,
                1 => if self.lfo_phase < 0.5 { 1.0 } else { -1.0 },
                _ => 4.0 * (self.lfo_phase - 0.5).abs() - 1.0,
            };
            let vib_lfo = (self.lfo_phase * core::f32::consts::TAU).sin() * vib;

            let mut mono = 0.0;
            for v in self.voices.iter_mut() {
                if !v.active() {
                    continue;
                }
                let e1 = v.env1.tick();
                let e2 = v.env2.tick();
                let tg = if v.gate { 1.0 } else { 0.0 };
                v.gate_env = tg + (v.gate_env - tg) * gate_coef;

                // delayed LFO fade-in
                if v.lfo_timer < lfo_delay {
                    v.lfo_timer += 1.0 / sr;
                } else if v.lfo_fade < 1.0 {
                    v.lfo_fade = (v.lfo_fade + 1.0 / (0.25 * sr)).min(1.0);
                }
                let vl = if lfo_delay <= 0.0 { lfo } else { lfo * v.lfo_fade };

                // glide
                v.pitch = v.target + (v.pitch - v.target) * glide_coef;
                let base = v.pitch + v.detune + self.bend + vib_lfo;

                let dco_dyn = dyn_scale(st(pr[pid::DCO_DYN]), v.vel);
                let pe = env_select(st(pr[pid::DCO_ENV_MODE]), e1, e2) * dco_dyn;
                let p1 = base + off1 + vl * lfo1 + pe * envp1;
                let p2 = base + off2 + vl * lfo2 + pe * envp2;
                let f1 = 440.0 * 2f32.powf((p1 - 69.0) / 12.0);
                let f2 = 440.0 * 2f32.powf((p2 - 69.0) / 12.0);

                // reverse sync: DCO1 slaved to DCO2
                let o1;
                let o2;
                if xmod == 2 {
                    o2 = v.dco2.tick(f2 / sr, w2, &mut v.rng);
                    o1 = v.dco1.tick(f1 / sr, w1, &mut v.rng);
                    v.dco1.sync_to(&v.dco2, f1 / sr, f2 / sr);
                } else {
                    o1 = v.dco1.tick(f1 / sr, w1, &mut v.rng);
                    let fm = if xmod == 3 { 1.0 + o1 * 1.6 } else { 1.0 };
                    o2 = v.dco2.tick((f2 * fm).max(0.0) / sr, w2, &mut v.rng);
                    if xmod == 1 {
                        v.dco2.sync_to(&v.dco1, f2 / sr, f1 / sr);
                    }
                }

                let mix_dyn = dyn_scale(st(pr[pid::MIX_DYN]), v.vel);
                let me = env_select(st(pr[pid::MIX_ENV_MODE]), e1, e2);
                let l2 = (mix2 + me * mix_env * mix_dyn).clamp(0.0, 1.0);
                let mut x = o1 * mix1 + o2 * l2;

                x = v.hpf.tick(x, hpf_hz, sr);

                let vcf_dyn = dyn_scale(st(pr[pid::VCF_DYN]), v.vel);
                let fe = env_select(st(pr[pid::VCF_ENV_MODE]), e1, e2);
                let oct = cutoff_oct + (v.pitch - 60.0) / 12.0 * vcf_key + fe * vcf_env * vcf_dyn + vl * vcf_lfo;
                let fc = (20.0 * 2f32.powf(oct)).min(sr * 0.45);
                x = v.vcf.tick(x * 0.7, fc, res, sr);

                let amp_env = if vca_env2 { e2 } else { v.gate_env };
                let vca_dyn = dyn_scale(st(pr[pid::VCA_DYN]), v.vel);
                mono += x * amp_env * vca_dyn * voice_gain;
            }
            let (l, r) = self.chorus.tick(mono * level, chorus_mode, sr);
            out_l[s] = soft(l);
            out_r[s] = soft(r);
        }
    }
}

impl SympInstrument for SympHalcyonEngine {
    fn instrument_id(&self) -> &'static str { "org.symp.halcyon" }
    fn display_name(&self) -> &'static str { "SYMP Halcyon" }
    fn category(&self) -> &'static str { "Synth" }
    fn param_specs(&self) -> &'static [ParamSpec] { &PARAMS }

    fn get_param(&self, id: u32) -> f32 {
        self.params.get(id as usize).copied().unwrap_or(0.0)
    }

    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(spec) = PARAMS.get(id as usize) {
            let v = value.clamp(spec.min, spec.max);
            self.params[id as usize] = if spec.is_stepped { v.round() } else { v };
        }
    }

    fn preset_count(&self) -> usize { presets::FACTORY.len() + self.user_bank.len() }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let index = index.min(self.preset_count().saturating_sub(1));
        if index < presets::FACTORY.len() {
            let f = &presets::FACTORY[index];
            PresetMeta { index, name: f.name, category: f.category, author: "SYMP" }
        } else {
            // user tones carry runtime names; the static meta just labels them
            PresetMeta { index, name: "User Tone", category: "User", author: "User" }
        }
    }

    fn load_preset(&mut self, index: usize) {
        let index = index.min(self.preset_count().saturating_sub(1));
        self.current_preset = index;
        if index < presets::FACTORY.len() {
            let t = presets::FACTORY[index].tone();
            self.apply_tone(&t);
            let perf = presets::FACTORY[index].perf;
            self.params[pid::ASSIGN] = perf[0];
            self.params[pid::PORTA] = perf[1];
        } else {
            let t = self.user_bank[index - presets::FACTORY.len()];
            self.apply_tone(&t);
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        self.reset();
    }

    fn reset(&mut self) {
        for (i, v) in self.voices.iter_mut().enumerate() {
            *v = Voice::new(i as u32 * 7919 + 13);
        }
        self.chorus.reset();
        self.lfo_phase = 0.0;
        self.stack_len = 0;
        self.sustain = false;
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let len = out_l.len().min(out_r.len());
        let mut pos = 0usize;
        for ev in events {
            let at = (ev.sample_offset as usize).min(len);
            if at > pos {
                self.render(&mut out_l[pos..at], &mut out_r[pos..at]);
                pos = at;
            }
            self.handle(&ev.kind);
        }
        if pos < len {
            self.render(&mut out_l[pos..len], &mut out_r[pos..len]);
        }
    }
}

/// Gentle output saturation: transparent below about -6 dBFS.
#[inline]
fn soft(x: f32) -> f32 {
    if x.abs() < 0.5 { x } else { x.signum() * (0.5 + 0.5 * ((x.abs() - 0.5) * 2.0).tanh()) }
}
