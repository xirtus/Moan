// SPDX-License-Identifier: GPL-3.0-or-later
//! Envelopes, LFOs and the voice amplifier, ported from Odin 2 (`ADSR`, `LFO`, `Amplifier`).

use crate::math::{db_to_gain, pitch_shift, Rng};
use crate::tables::{Tables, WT_LEN};

const MIN_DECAY_RELEASE: f64 = 0.001;
const LOWER_LIMIT: f64 = 0.000_001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Init,
    Attack,
    Decay,
    Sustain,
    Release,
    Finished,
}

/// Modulation inputs of one envelope.
#[derive(Clone, Copy, Debug, Default)]
pub struct EnvMods {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
}

/// Odin `ADSREnvelope`: linear attack, exponential decay and release, optional loop.
#[derive(Clone, Debug)]
pub struct Adsr {
    pub section: Section,
    pub looping: bool,
    last_decay: f64,
    last_decay_ret: f64,
    last_release: f64,
    last_release_ret: f64,
    last_value: f32,
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
    release_start: f64,
    value: f64,
    sr: f64,
}

impl Default for Adsr {
    fn default() -> Self {
        Adsr {
            section: Section::Init,
            looping: false,
            last_decay: -1.0,
            last_decay_ret: 0.0,
            last_release: 0.0,
            last_release_ret: 0.0,
            last_value: 0.0,
            attack: 0.01,
            decay: 1.0,
            sustain: 0.5,
            release: 0.01,
            release_start: 1.0,
            value: 0.0,
            sr: 48_000.0,
        }
    }
}

#[inline]
fn mod_factor(m: f64) -> f64 {
    libm::pow(2.0, 3.0 * m)
}

impl Adsr {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr as f64;
        self.reset();
    }
    pub fn reset(&mut self) {
        self.section = Section::Init;
        self.value = 0.0;
        self.last_decay = -1.0;
        self.last_release = -1.0;
    }
    fn factor(cache_in: &mut f64, cache_out: &mut f64, t: f64, sr: f64) -> f64 {
        if t != *cache_in {
            *cache_out = libm::pow(MIN_DECAY_RELEASE, 1.0 / (sr * t));
            *cache_in = t;
        }
        *cache_out
    }
    fn sustain_modded(&self, m: &EnvMods) -> f64 {
        (self.sustain + m.sustain as f64).clamp(0.0, 1.0)
    }
    /// Returns `(value, ended)`; `ended` is true on the sample the release finishes.
    pub fn tick(&mut self, m: &EnvMods) -> (f32, bool) {
        let mut ended = false;
        if self.section == Section::Init {
            self.value = 0.0;
            self.section = Section::Attack;
        }
        let out = match self.section {
            Section::Finished | Section::Init => 0.0,
            Section::Attack => {
                let mut a = self.attack;
                if m.attack != 0.0 {
                    a = (a * mod_factor(m.attack as f64) + (m.attack * 0.3) as f64).max(LOWER_LIMIT);
                }
                // Snappy concave analog RC charging curve toward 1.25 (reaches 1.0 in exact time `a`,
                // hitting 50% in ~31% of `a` for hardware-authentic transient punch).
                const RC_TARGET: f64 = 1.25;
                const LN_5: f64 = 1.609_437_912_434_100_3;
                let samples = (self.sr * a).max(1.0);
                let coeff = 1.0 - libm::exp(-LN_5 / samples);
                self.value += (RC_TARGET - self.value) * coeff;
                if self.value >= 1.0 {
                    self.value = 1.0;
                    self.section = Section::Decay;
                }
                self.value
            }
            Section::Decay => {
                let mut d = self.decay;
                if m.decay != 0.0 {
                    d = (d * mod_factor(m.decay as f64) + (m.decay * 0.3) as f64).max(LOWER_LIMIT);
                }
                let f = Self::factor(&mut self.last_decay, &mut self.last_decay_ret, d, self.sr);
                self.value *= f;
                let s = self.sustain_modded(m);
                if self.value < MIN_DECAY_RELEASE {
                    if self.looping {
                        self.section = Section::Attack;
                        self.value = s + (1.0 - s) * self.value;
                        self.last_value = s as f32;
                        return (self.last_value, false);
                    }
                    self.section = Section::Sustain;
                    self.value = 0.0;
                }
                s + (1.0 - s) * self.value
            }
            Section::Sustain => {
                let s = self.sustain_modded(m);
                if self.looping {
                    self.section = Section::Attack;
                    self.value = s + (1.0 - s) * self.value;
                }
                s
            }
            Section::Release => {
                let mut r = self.release;
                if m.release != 0.0 {
                    r = (r * mod_factor(m.release as f64 * 2.0) + (m.release * 0.3) as f64).max(LOWER_LIMIT);
                }
                let f = Self::factor(&mut self.last_release, &mut self.last_release_ret, r, self.sr);
                self.value *= f;
                if self.value < MIN_DECAY_RELEASE {
                    self.value = 0.0;
                    ended = true;
                    self.section = Section::Finished;
                }
                self.value * self.release_start
            }
        };
        self.last_value = out as f32;
        (self.last_value, ended)
    }
    pub fn start_release(&mut self, m: &EnvMods) {
        if self.section == Section::Release {
            return;
        }
        let s = self.sustain_modded(m);
        self.release_start = match self.section {
            Section::Decay => self.value * (1.0 - s) + s,
            Section::Sustain => s,
            _ => self.value,
        };
        self.value = 1.0;
        self.section = Section::Release;
    }
    pub fn is_off(&self) -> bool {
        matches!(self.section, Section::Init | Section::Finished)
    }
    pub fn is_before_release(&self) -> bool {
        matches!(self.section, Section::Attack | Section::Decay | Section::Sustain)
    }
    pub fn restart_legato(&mut self) {
        self.value = self.last_value as f64;
        if matches!(self.section, Section::Release | Section::Finished) {
            self.section = Section::Attack;
        }
    }
    pub fn restart_retrig(&mut self) {
        self.value = self.last_value as f64;
        self.section = Section::Attack;
    }
    pub fn set_off(&mut self) {
        self.section = Section::Finished;
    }
}

const LFO_DATA: &[u8] = include_bytes!("../data/lfo_tables.bin");
const LFO_TABLES: usize = 13;

fn lfo_table(i: usize) -> [f32; WT_LEN] {
    let mut t = [0.0f32; WT_LEN];
    for (k, v) in t.iter_mut().enumerate() {
        let o = (i * WT_LEN + k) * 4;
        *v = f32::from_le_bytes([LFO_DATA[o], LFO_DATA[o + 1], LFO_DATA[o + 2], LFO_DATA[o + 3]]);
    }
    t
}

/// Odin's own LFO shapes (pyramids, stairs, squares, spike), loaded once.
pub struct LfoBank {
    tables: [[f32; WT_LEN]; LFO_TABLES],
}

impl Default for LfoBank {
    fn default() -> Self {
        let mut tables = [[0.0f32; WT_LEN]; LFO_TABLES];
        for (i, t) in tables.iter_mut().enumerate() {
            *t = lfo_table(i);
        }
        LfoBank { tables }
    }
}

/// Odin LFO waveform selector index -> where to read it.
#[derive(Clone, Copy, Debug)]
enum LfoSource {
    Wave(usize),
    Lfo(usize),
    Draw(usize),
}

fn lfo_source(shape: usize) -> LfoSource {
    match shape {
        0 => LfoSource::Wave(0),
        1 => LfoSource::Wave(5),
        2 => LfoSource::Wave(6),
        3 => LfoSource::Lfo(9),
        4 => LfoSource::Lfo(10),
        5 => LfoSource::Lfo(11),
        6 => LfoSource::Lfo(12),
        7..=10 => LfoSource::Lfo(shape - 7),
        11..=15 => LfoSource::Lfo(shape - 7),
        16..=18 => LfoSource::Draw(160 + shape - 16),
        19..=21 => LfoSource::Draw(163 + shape - 19),
        _ => LfoSource::Wave(0),
    }
}

/// Odin `LFO`: a wavetable LFO with optional sample & hold and tempo sync.
#[derive(Clone, Debug)]
pub struct Lfo {
    pub shape: usize,
    pub sample_hold: bool,
    pub freq_base: f64,
    read_index: f64,
    inc: f64,
    sr: f64,
    sh_value: f32,
    sync_num: f32,
    sync_den: f32,
    sync_ratio: f32,
    pub reset_active: bool,
}

impl Default for Lfo {
    fn default() -> Self {
        Lfo {
            shape: 0,
            sample_hold: false,
            freq_base: 1.0,
            read_index: 0.0,
            inc: 0.0,
            sr: 48_000.0,
            sh_value: 0.0,
            sync_num: 3.0,
            sync_den: 16.0,
            sync_ratio: 3.0 / 16.0,
            reset_active: false,
        }
    }
}

impl Lfo {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr as f64;
    }
    pub fn reset(&mut self) {
        self.read_index = 0.0;
    }
    pub fn voice_start(&mut self, rng: &mut Rng) {
        // LFOs never randomise phase in Odin; they reset when "reset" is on.
        if self.reset_active {
            self.reset();
        }
        if self.sh_value == 0.0 {
            self.sh_value = rng.bipolar();
        }
    }
    pub fn set_sync_numerator(&mut self, v: f32) {
        self.sync_num = v;
        self.sync_ratio = v / self.sync_den;
    }
    pub fn set_sync_denominator(&mut self, v: f32) {
        self.sync_den = v;
        self.sync_ratio = self.sync_num / v;
    }
    pub fn set_freq_bpm(&mut self, bpm: f32) {
        self.freq_base = (bpm / self.sync_ratio / 240.0) as f64;
    }
    pub fn update(&mut self, freq_mod: f32) {
        let mut f = self.freq_base;
        if freq_mod != 0.0 {
            f *= pitch_shift(freq_mod * 48.0) as f64;
        }
        f = f.min(crate::osc::OSC_FO_MAX);
        self.inc = WT_LEN as f64 * f / self.sr;
    }
    pub fn tick(&mut self, t: &Tables, bank: &LfoBank, rng: &mut Rng) -> f32 {
        if self.sample_hold {
            self.read_index += self.inc;
            while self.read_index < 0.0 {
                self.read_index += WT_LEN as f64;
                self.sh_value = rng.bipolar();
            }
            while self.read_index >= WT_LEN as f64 {
                self.read_index -= WT_LEN as f64;
                self.sh_value = rng.bipolar();
            }
            return self.sh_value;
        }
        let table: &[f32; WT_LEN] = match lfo_source(self.shape) {
            LfoSource::Wave(w) | LfoSource::Draw(w) => t.get(w, 0),
            LfoSource::Lfo(i) => &bank.tables[i],
        };
        let ti = self.read_index as usize;
        let frac = (self.read_index - ti as f64) as f32;
        let n = if ti + 1 >= WT_LEN { 0 } else { ti + 1 };
        let out = frac * (table[n] - table[ti]) + table[ti];
        self.read_index += self.inc;
        while self.read_index < 0.0 {
            self.read_index += WT_LEN as f64;
        }
        while self.read_index >= WT_LEN as f64 {
            self.read_index -= WT_LEN as f64;
        }
        out
    }
}

const GAIN_SMOOTH: f32 = 0.995;
const PAN_SMOOTH: f32 = 0.998;
const MINUS_12_DB: f32 = 0.251_189;
const PLUS_12_DB: f32 = 3.981_072;

/// Odin `Amplifier`: gain, velocity and pan with unison spread.
#[derive(Clone, Debug)]
pub struct Amplifier {
    midi_vel: f32,
    pub vel_amount: f32,
    gain: f32,
    gain_smooth: f32,
    pub pan: f32,
    pan_smooth: f32,
    pub unison_pan_amount: f32,
}

impl Default for Amplifier {
    fn default() -> Self {
        Amplifier { midi_vel: 0.0, vel_amount: 0.0, gain: 1.0, gain_smooth: 1.0, pan: 0.0, pan_smooth: 0.0, unison_pan_amount: 0.7 }
    }
}

/// Modulation inputs of the amplifier.
#[derive(Clone, Copy, Debug)]
pub struct AmpMods {
    pub gain: f32,
    pub pan: f32,
    pub vel: f32,
    pub unison_pan_position: f32,
    pub unison_gain_reduction: f32,
}

impl Amplifier {
    pub fn set_gain_db(&mut self, db: f32) {
        self.gain = db_to_gain(db);
    }
    pub fn set_midi_velocity(&mut self, v: i32) {
        self.midi_vel = v as f32 / 127.0;
    }
    pub fn tick(&mut self, input: f32, m: &AmpMods) -> (f32, f32) {
        self.gain_smooth = self.gain_smooth * GAIN_SMOOTH + (1.0 - GAIN_SMOOTH) * self.gain;
        self.pan_smooth = self.pan_smooth * PAN_SMOOTH + (1.0 - PAN_SMOOTH) * self.pan;
        let mut g = self.gain_smooth;
        if m.gain != 0.0 {
            if m.gain < 0.0 {
                g = (self.gain_smooth * (1.0 + m.gain)).max(0.0);
            } else if self.gain_smooth > MINUS_12_DB {
                g = (g * libm::powf(PLUS_12_DB, m.gain)).min(PLUS_12_DB);
            } else {
                g = (g + (1.0 - g) * m.gain).min(PLUS_12_DB);
            }
        }
        let mut x = input * g * m.unison_gain_reduction;
        let v = (self.vel_amount + m.vel).clamp(0.0, 1.0);
        x *= 1.0 - v + v * self.midi_vel;
        let pan_w = self.unison_pan_amount.max(0.55);
        let p = (self.pan_smooth + m.pan + m.unison_pan_position * pan_w).clamp(-1.0, 1.0);
        if p >= 0.0 {
            ((1.0 - p) * x, x)
        } else {
            (x, (p + 1.0) * x)
        }
    }
}
