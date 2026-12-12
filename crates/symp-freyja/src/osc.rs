// SPDX-License-Identifier: GPL-3.0-or-later
//! Oscillators, ported from Odin 2's `Source/audio/Oscillators`.

use crate::math::{lerp, pitch_shift, Butter10, DcBlocker, Rng};
use crate::tables::{Tables, SUBTABLES, WT_LEN};
use crate::wt_maps::WT_2D;

pub const OSC_FO_MAX: f64 = 20_480.0;
pub const OSC_EXP_MOD_RANGE: f32 = 24.0;
const ROOT_OF_MINOR_THIRD: f32 = 1.090_50;
const ONE_OVER_ROOT_OF_MINOR_THIRD: f32 = 0.917_004;
const PWM_SMOOTHING: f32 = 0.998;
const SQUARE_VOLUME_SCALAR: f32 = 0.3;
const DRIFT_RANGE_SEMITONES: f32 = 0.2;
const WT_LEN_F: f64 = WT_LEN as f64;

const MID_FREQ_INV: [f32; SUBTABLES] = [
    0.039_654_8, 0.033_345_6, 0.028_040_2, 0.023_578_9, 0.019_827_4, 0.016_672_8, 0.014_020_1,
    0.011_789_5, 0.009_913_72, 0.008_336_41, 0.007_010_06, 0.005_894_73, 0.004_956_86, 0.004_168_21,
    0.003_505_03, 0.002_947_37, 0.002_478_43, 0.002_084_1, 0.001_752_52, 0.001_473_69, 0.001_239_22,
    0.001_042_05, 0.000_876_259, 0.000_736_843, 0.000_619_609, 0.000_521_027, 0.000_438_13,
    0.000_368_422, 0.000_309_804, 0.000_260_514, 0.000_219_065, 0.000_184_211, 0.000_154_902,
];

pub const TABLE_SINE: usize = 0;
pub const TABLE_TRIANGLE: usize = 6;
pub const TABLE_FATSAW: usize = 7;

/// Per-sample modulation inputs that Odin passes to an oscillator through pointers.
#[derive(Clone, Copy, Debug)]
pub struct PitchMods {
    /// Pitch bend in semitones.
    pub pitchbend: f32,
    /// Exponential pitch mod, scaled by 24 semitones.
    pub pitch_exp: f32,
    /// Linear pitch mod.
    pub pitch_lin: f32,
    pub glide: f32,
    pub unison_detune: f32,
}

impl Default for PitchMods {
    fn default() -> Self {
        PitchMods { pitchbend: 0.0, pitch_exp: 0.0, pitch_lin: 0.0, glide: 0.0, unison_detune: 1.0 }
    }
}

/// Sync source state as seen by the synced oscillator (reset flag + position).
#[derive(Clone, Copy, Debug, Default)]
pub struct SyncState {
    pub flag: bool,
    pub position: f32,
}

/// Odin's `Oscillator` base: glide, pitch controls and frequency modulation.
#[derive(Clone, Debug)]
pub struct OscBase {
    pub reset_flag: bool,
    pub reset_position: f32,
    pub reset_active: bool,
    pub freq_glide_target: f64,
    pub freq_base: f64,
    pub increment: f64,
    pub mod_freq_exp: f64,
    pub mod_freq_lin: f64,
    pub glide: f32,
    octave_mul: f32,
    semitone_mul: f32,
    cent_mul: f32,
    pitch_control_mul: f32,
    pub sample_rate: f64,
    one_over_sr: f64,
    pub freq_modded: f64,
    pub mod_exp_other: f32,
}

impl Default for OscBase {
    fn default() -> Self {
        OscBase {
            reset_flag: false,
            reset_position: 0.0,
            reset_active: false,
            freq_glide_target: 440.0,
            freq_base: 440.0,
            increment: 0.0,
            mod_freq_exp: 0.0,
            mod_freq_lin: 0.0,
            glide: 0.0,
            octave_mul: 1.0,
            semitone_mul: 1.0,
            cent_mul: 1.0,
            pitch_control_mul: 1.0,
            sample_rate: 48_000.0,
            one_over_sr: 1.0 / 48_000.0,
            freq_modded: 440.0,
            mod_exp_other: 0.0,
        }
    }
}

#[inline]
fn calculate_glide(g: f32) -> f64 {
    if g < 0.01 {
        0.0
    } else {
        (0.9985f32 + g * 0.0014) as f64
    }
}

impl OscBase {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr as f64;
        self.one_over_sr = 1.0 / sr as f64;
    }
    pub fn set_octave(&mut self, octaves: i32) {
        // Odin uses its fast-exp pitch multiplier here too (up to 0.75 cent off at +-3 oct).
        self.octave_mul = pitch_shift((octaves * 12) as f32);
        self.recalc();
    }
    pub fn set_semitones(&mut self, semis: i32) {
        self.semitone_mul = pitch_shift(semis as f32);
        self.recalc();
    }
    pub fn set_cents(&mut self, cents: f32) {
        self.cent_mul = pitch_shift(cents / 100.0);
        self.recalc();
    }
    fn recalc(&mut self) {
        self.pitch_control_mul = self.octave_mul * self.semitone_mul * self.cent_mul;
    }
    pub fn set_glide_target(&mut self, f: f32) {
        self.freq_glide_target = f as f64;
    }
    pub fn set_base_frequency(&mut self, f: f32) {
        self.freq_base = f as f64;
    }
    pub fn kill_glide(&mut self) {
        self.freq_base = self.freq_glide_target;
    }
    pub fn reset_mods(&mut self) {
        self.mod_freq_exp = 0.0;
        self.mod_freq_lin = 0.0;
    }

    /// Glide plus pitch controls, without linear FM (used by MultiOscillator).
    fn freq_pre_lin(&mut self, m: &PitchMods) -> f64 {
        let g = (self.glide + m.glide).min(1.0);
        let gm = calculate_glide(g);
        self.freq_base = self.freq_glide_target * (1.0 - gm) + gm * self.freq_base;
        let mut f = self.freq_base * self.pitch_control_mul as f64 * m.unison_detune as f64;
        let st = m.pitchbend + m.pitch_exp * OSC_EXP_MOD_RANGE + self.mod_freq_exp as f32 + self.mod_exp_other;
        if m.pitchbend + m.pitch_exp + self.mod_freq_exp as f32 + self.mod_exp_other != 0.0 {
            f *= pitch_shift(st) as f64;
        }
        f
    }

    /// Odin `Oscillator::update`.
    pub fn update(&mut self, m: &PitchMods) {
        let mut f = self.freq_pre_lin(m);
        f += m.pitch_lin as f64 * f * 2.0 + self.mod_freq_lin;
        self.freq_modded = f.clamp(-OSC_FO_MAX, OSC_FO_MAX);
        self.increment = self.freq_modded * self.one_over_sr;
    }
}

#[inline]
fn wrap(idx: &mut f64, flag: &mut bool, pos: &mut f32) {
    *flag = false;
    while *idx < 0.0 {
        *idx += WT_LEN_F;
    }
    while *idx >= WT_LEN_F {
        *idx -= WT_LEN_F;
        *flag = true;
        *pos = *idx as f32;
    }
}

#[inline]
fn read(table: &[f32; WT_LEN], idx: f64) -> f32 {
    let t = idx as usize;
    let frac = (idx - t as f64) as f32;
    let n = if t + 1 >= WT_LEN { 0 } else { t + 1 };
    lerp(table[t % WT_LEN], table[n], frac)
}

/// 3x oversampled hard sync around a per-sample generator (Odin `doOscillateWithSync`).
/// `$wt` is the path to the `Wavetable1D` that owns the phase, `$gen` produces one sample.
macro_rules! with_sync {
    ($me:ident, $wt:expr, $sync:expr, $gen:expr) => {{
        match $sync {
            Some(s) if $wt.sync_enabled => {
                if s.flag {
                    $wt.read_index = s.position as f64;
                }
                $wt.aa_inc = 0.333_333_3;
                let a = $gen;
                let b = $gen;
                let c = $gen;
                $wt.aa.tick(a as f64);
                $wt.aa.tick(b as f64);
                let y = $wt.aa.tick(c as f64);
                $wt.dc.tick(y)
            }
            _ => {
                $wt.aa_inc = 1.0;
                $gen
            }
        }
    }};
}

/// Odin `WavetableOsc1D`: one band-limited table read with linear interpolation.
#[derive(Clone, Debug)]
pub struct Wavetable1D {
    pub base: OscBase,
    pub read_index: f64,
    pub wt_inc: f64,
    pub wavetable: usize,
    pub sub: usize,
    last_table: usize,
    one_over_last_mid: f32,
    dc: DcBlocker,
    pub sync_enabled: bool,
    aa_inc: f32,
    aa: Butter10,
}

impl Default for Wavetable1D {
    fn default() -> Self {
        Wavetable1D {
            base: OscBase::default(),
            read_index: 0.0,
            wt_inc: 0.0,
            wavetable: 0,
            sub: 0,
            last_table: 0,
            one_over_last_mid: 0.0,
            dc: DcBlocker::default(),
            sync_enabled: false,
            aa_inc: 1.0,
            aa: Butter10::default(),
        }
    }
}

impl Wavetable1D {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.base.set_sample_rate(sr);
        self.dc.set_sample_rate(sr);
    }
    pub fn reset(&mut self) {
        self.base.reset_mods();
        self.read_index = 0.0;
        self.dc.reset();
        self.aa.reset();
    }
    pub fn randomize_phase(&mut self, rng: &mut Rng) {
        self.read_index = (rng.unit() * WT_LEN as f32) as f64;
    }
    /// Odin `voiceStart`.
    pub fn voice_start(&mut self, randomize: bool, rng: &mut Rng) {
        if randomize {
            self.randomize_phase(rng);
        }
        if self.base.reset_active {
            self.reset();
        }
    }
    fn table_index(&mut self, freq: f32) -> usize {
        let r = self.one_over_last_mid * freq;
        if r < ROOT_OF_MINOR_THIRD && r > ONE_OVER_ROOT_OF_MINOR_THIRD {
            return self.last_table;
        }
        let mut seed = 27.5f32;
        let f = freq.abs();
        for t in 0..SUBTABLES {
            if f < seed {
                self.one_over_last_mid = MID_FREQ_INV[t];
                self.last_table = t;
                return t;
            }
            seed *= 1.189_207;
        }
        SUBTABLES - 1
    }
    pub fn update(&mut self, m: &PitchMods) {
        self.base.update(m);
        self.wt_inc = WT_LEN_F * self.base.increment;
        self.sub = self.table_index(self.base.freq_modded as f32);
    }
    #[inline]
    pub fn do_wavetable(&mut self, t: &Tables) -> f32 {
        let out = read(t.get(self.wavetable, self.sub), self.read_index);
        self.read_index += self.wt_inc * self.aa_inc as f64;
        wrap(&mut self.read_index, &mut self.base.reset_flag, &mut self.base.reset_position);
        out
    }
    pub fn process(&mut self, t: &Tables, sync: Option<SyncState>) -> f32 {
        with_sync!(self, self, sync, self.do_wavetable(t))
    }
}

/// Odin `DriftGenerator`: a 5 second linear random walk.
#[derive(Clone, Debug, Default)]
pub struct Drift {
    counter: i32,
    length: i32,
    last: f32,
    next: f32,
}

impl Drift {
    pub fn init(&mut self, sr: f32, rng: &mut Rng) {
        self.length = (5.0 * sr) as i32;
        self.last = rng.bipolar();
        self.next = rng.bipolar();
    }
    #[inline]
    pub fn tick(&mut self, rng: &mut Rng) -> f32 {
        self.counter += 1;
        if self.counter > self.length {
            self.counter = 0;
            self.last = self.next;
            self.next = rng.bipolar();
        }
        (self.next - self.last) * self.counter as f32 / self.length.max(1) as f32 + self.last
    }
}

/// Odin `AnalogOscillator`: saw / pulse / triangle / sine with drift and PWM.
#[derive(Clone, Debug)]
pub struct Analog {
    pub wt: Wavetable1D,
    /// 0 saw, 1 pulse, 2 triangle, 3 sine.
    pub shape: usize,
    pub drift: f32,
    pub duty: f32,
    duty_smooth: f32,
    drift_gen: Drift,
}

impl Default for Analog {
    fn default() -> Self {
        Analog { wt: Wavetable1D::default(), shape: 0, drift: 0.0, duty: 0.5, duty_smooth: 0.5, drift_gen: Drift::default() }
    }
}

impl Analog {
    pub fn set_sample_rate(&mut self, sr: f32, rng: &mut Rng) {
        self.wt.set_sample_rate(sr);
        self.drift_gen.init(sr, rng);
    }
    pub fn set_pwm_duty(&mut self, d: f32) {
        self.duty = d.clamp(0.02, 0.98);
    }
    pub fn snap_smoothing(&mut self) {
        self.duty_smooth = self.duty;
    }
    pub fn update(&mut self, m: &PitchMods, rng: &mut Rng) {
        self.wt.base.mod_exp_other = self.drift_gen.tick(rng) * self.drift * DRIFT_RANGE_SEMITONES;
        self.wt.wavetable = match self.shape {
            0 | 1 => TABLE_FATSAW,
            2 => TABLE_TRIANGLE,
            _ => TABLE_SINE,
        };
        self.wt.update(m);
    }
    fn do_square(&mut self, t: &Tables, pwm_mod: f32) -> f32 {
        let o = &mut self.wt;
        self.duty_smooth = self.duty_smooth * PWM_SMOOTHING + (1.0 - PWM_SMOOTHING) * self.duty;
        let mut duty = self.duty_smooth + pwm_mod / 2.0;
        let mut off = o.read_index + (duty * WT_LEN as f32) as f64;
        wrap(&mut off, &mut o.base.reset_flag, &mut o.base.reset_position);
        let table = t.get(o.wavetable, o.sub);
        let a = read(table, o.read_index);
        let b = read(table, off);
        o.read_index += o.wt_inc;
        wrap(&mut o.read_index, &mut o.base.reset_flag, &mut o.base.reset_position);
        duty %= 1.0;
        let scale = 2.0 * (1.0 - duty).max(duty);
        (a - b) * scale * SQUARE_VOLUME_SCALAR
    }
    pub fn process(&mut self, t: &Tables, pwm_mod: f32, sync: Option<SyncState>) -> f32 {
        if self.shape != 1 {
            return self.wt.process(t, sync);
        }
        with_sync!(self, self.wt, sync, self.do_square(t, pwm_mod))
    }
}

/// Picks the two 2D sub-waves and the crossfade for a position in [0, 1].
#[inline]
fn pos_2d(p: f32) -> (usize, usize, f32) {
    if p < 0.333_333_33 {
        (0, 1, p * 3.0)
    } else if p < 0.666_666_7 {
        (1, 2, (p - 0.333_333_33) * 3.0)
    } else {
        (2, 3, (p - 0.666_666_6) * 3.0)
    }
}

/// Odin `WavetableOsc2D`: crossfades through a set of four waves.
#[derive(Clone, Debug, Default)]
pub struct Wavetable2D {
    pub wt: Wavetable1D,
    /// Index into [`WT_2D`].
    pub set: usize,
    pub position: f32,
    position_smooth: f32,
    /// Envelope-to-position amount (Odin `pos_env`).
    pub pos_mod_amount: f32,
}

impl Wavetable2D {
    pub fn snap_smoothing(&mut self) {
        self.position_smooth = self.position;
    }
    pub fn update(&mut self, m: &PitchMods) {
        self.wt.update(m);
    }
    fn do_2d(&mut self, t: &Tables, pos_mod: f32, env_value: f32) -> f32 {
        self.position_smooth += (self.position - self.position_smooth) * 0.001;
        let p = (self.position_smooth + pos_mod + self.pos_mod_amount * env_value).clamp(0.0, 1.0);
        let (l, r, x) = pos_2d(p);
        let set = &WT_2D[self.set.min(WT_2D.len() - 1)];
        let o = &mut self.wt;
        let a = read(t.get(set[l] as usize, o.sub), o.read_index);
        let b = read(t.get(set[r] as usize, o.sub), o.read_index);
        o.read_index += o.wt_inc * o.aa_inc as f64;
        wrap(&mut o.read_index, &mut o.base.reset_flag, &mut o.base.reset_position);
        (1.0 - x) * a + x * b
    }
    pub fn process(&mut self, t: &Tables, pos_mod: f32, env_value: f32, sync: Option<SyncState>) -> f32 {
        with_sync!(self, self.wt, sync, self.do_2d(t, pos_mod, env_value))
    }
}

#[inline]
fn cheap_pitch_shift(st: f32) -> f32 {
    let s = st * 0.057_762_265;
    1.0 + s * (1.0 + s * (0.5 + s * (0.166_666_6 + s * 0.041_666_66)))
}

/// Odin `MultiOscillator`: four detuned 2D wavetable voices with position spread.
#[derive(Clone, Debug, Default)]
pub struct Multi {
    pub w2d: Wavetable2D,
    /// Stored squared, as in Odin's `setDetune`.
    detune: f32,
    pub spread: f32,
    read: [f64; 4],
    inc: [f64; 4],
}

impl Multi {
    pub fn set_detune(&mut self, d: f32) {
        self.detune = d * d;
    }
    pub fn reset(&mut self) {
        self.w2d.wt.reset();
        self.read = [0.0; 4];
    }
    pub fn randomize_phase(&mut self, rng: &mut Rng) {
        for r in &mut self.read {
            *r = (rng.unit() * WT_LEN as f32) as f64;
        }
    }
    pub fn update(&mut self, m: &PitchMods, detune_mod: f32) {
        let o = &mut self.w2d.wt;
        let mut f = o.base.freq_pre_lin(m);
        f += m.pitch_lin as f64 * f * 2.0;
        o.base.freq_modded = f;
        let d = (self.detune + detune_mod).max(0.0);
        let lin = o.base.mod_freq_lin;
        let fs = [
            f * cheap_pitch_shift(0.97 * d) as f64 + lin,
            f * cheap_pitch_shift(-0.348 * d) as f64 + lin,
            f * cheap_pitch_shift(0.238 * d) as f64 + lin,
            f * cheap_pitch_shift(-1.0 * d) as f64 + lin,
        ];
        for i in 0..4 {
            let fi = fs[i].clamp(-OSC_FO_MAX, OSC_FO_MAX);
            self.inc[i] = ((fi as f32) * o.base.one_over_sr as f32 * WT_LEN as f32) as f64;
        }
        let f0 = fs[0].clamp(-OSC_FO_MAX, OSC_FO_MAX) as f32;
        o.sub = o.table_index(f0);
    }
    pub fn process(&mut self, t: &Tables, pos_mod: f32, spread_mod: f32) -> f32 {
        let set = &WT_2D[self.w2d.set.min(WT_2D.len() - 1)];
        let sub = self.w2d.wt.sub;
        let mut out = 0.0;
        for i in 0..4 {
            let p = (self.w2d.position + (i as f32 - 1.5) * (self.spread + spread_mod) * 0.5 + pos_mod).clamp(0.0, 1.0);
            let (l, r, x) = pos_2d(p);
            let a = read(t.get(set[l] as usize, sub), self.read[i]);
            let b = read(t.get(set[r] as usize, sub), self.read[i]);
            self.read[i] += self.inc[i];
            let base = &mut self.w2d.wt.base;
            wrap(&mut self.read[i], &mut base.reset_flag, &mut base.reset_position);
            out += (1.0 - x) * a + x * b;
        }
        out * 0.25
    }
    /// Odin's Multi oscillator resets all four phases on sync.
    pub fn sync(&mut self) {
        self.read = [0.0; 4];
        self.w2d.wt.read_index = 0.0;
    }
}

/// Odin `VectorOscillator`: bilinear morph between four waves on an XY pad.
#[derive(Clone, Debug, Default)]
pub struct Vector {
    pub wt: Wavetable1D,
    pub tables: [usize; 4],
    pub x: f32,
    pub y: f32,
    xs: f32,
    ys: f32,
}

impl Vector {
    pub fn snap_smoothing(&mut self) {
        self.xs = self.x;
        self.ys = self.y;
    }
    pub fn update(&mut self, m: &PitchMods) {
        self.wt.update(m);
    }
    fn do_vec(&mut self, t: &Tables, x_mod: f32, y_mod: f32) -> f32 {
        self.xs += (self.x - self.xs) * 0.001;
        self.ys += (self.y - self.ys) * 0.001;
        let o = &mut self.wt;
        let mut v = [0.0f32; 4];
        for (i, out) in v.iter_mut().enumerate() {
            *out = read(t.get(self.tables[i], o.sub), o.read_index);
        }
        let x = (self.xs + x_mod).clamp(0.0, 1.0);
        let y = (self.ys + y_mod).clamp(0.0, 1.0);
        let a = (1.0 - x) * v[0] + x * v[3];
        let b = (1.0 - x) * v[1] + x * v[2];
        o.read_index += o.wt_inc * o.aa_inc as f64;
        wrap(&mut o.read_index, &mut o.base.reset_flag, &mut o.base.reset_position);
        (1.0 - y) * a + y * b
    }
    pub fn process(&mut self, t: &Tables, x_mod: f32, y_mod: f32, sync: Option<SyncState>) -> f32 {
        with_sync!(self, self.wt, sync, self.do_vec(t, x_mod, y_mod))
    }
}

/// Odin `ChiptuneArpeggiator`: a 2 or 3 step semitone arpeggio inside one oscillator.
#[derive(Clone, Debug)]
pub struct ChipArp {
    pub freq: f32,
    one_over_sr: f32,
    pos: f32,
    step: usize,
    pub semitones: [i32; 3],
    pub step_three: bool,
    pub enabled: bool,
}

impl Default for ChipArp {
    fn default() -> Self {
        ChipArp { freq: 20.0, one_over_sr: 1.0 / 48_000.0, pos: 0.0, step: 0, semitones: [0, 12, 7], step_three: false, enabled: false }
    }
}

impl ChipArp {
    pub fn reset(&mut self) {
        self.step = 0;
        self.pos = 0.0;
    }
    pub fn tick(&mut self, speed_mod: f32) -> i32 {
        if !self.enabled {
            return 0;
        }
        let mut inc = self.freq * self.one_over_sr;
        if speed_mod != 0.0 {
            inc *= pitch_shift(speed_mod * 24.0);
        }
        self.pos += inc;
        while self.pos > 1.0 {
            self.pos -= 1.0;
            self.step += 1;
            if self.step > 2 || (!self.step_three && self.step > 1) {
                self.step = 0;
            }
        }
        self.semitones[self.step]
    }
}

/// Odin `ChiptuneOscillator`: chip waves, an internal arpeggiator and 4-bit noise.
#[derive(Clone, Debug, Default)]
pub struct Chiptune {
    pub wt: Wavetable1D,
    pub arp: ChipArp,
    noise: bool,
    last_noise: f32,
    lp: Butter10,
}

impl Chiptune {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.wt.set_sample_rate(sr);
        self.arp.one_over_sr = 1.0 / sr;
    }
    pub fn reset(&mut self) {
        self.wt.reset();
        self.arp.reset();
        self.lp.reset();
    }
    pub fn set_noise(&mut self, on: bool) {
        if on != self.noise {
            self.noise = on;
            self.wt.read_index = 0.0;
        }
    }
    pub fn update(&mut self, m: &PitchMods, arp_speed_mod: f32) {
        self.wt.base.mod_exp_other = self.arp.tick(arp_speed_mod) as f32;
        self.wt.update(m);
    }
    fn chip_noise(&mut self, rng: &mut Rng) -> f32 {
        self.wt.read_index += self.wt.wt_inc;
        if self.wt.read_index > 90.0 {
            self.wt.read_index = 0.0;
            self.last_noise = ((rng.next_u32() % 16) as i32 - 8) as f32 * 0.125;
        }
        self.lp.tick(self.last_noise as f64);
        self.lp.tick(self.last_noise as f64);
        self.lp.tick(self.last_noise as f64) as f32
    }
    pub fn process(&mut self, t: &Tables, rng: &mut Rng, sync: Option<SyncState>) -> f32 {
        if self.noise {
            return self.chip_noise(rng);
        }
        self.wt.process(t, sync)
    }
}

/// Odin `FMOscillator`: two-operator frequency modulation.
#[derive(Clone, Debug, Default)]
pub struct Fm {
    pub base: OscBase,
    pub carrier: Wavetable1D,
    pub modulator: Wavetable1D,
    pub exponential: bool,
    pub amount: f32,
    pub carrier_ratio: i32,
    pub modulator_ratio: i32,
}

/// Odin `PMOscillator`: two-operator phase modulation.
#[derive(Clone, Debug, Default)]
pub struct Pm {
    pub base: OscBase,
    pub carrier: Wavetable1D,
    pub modulator: Wavetable1D,
    pub amount: f32,
    pub carrier_ratio: i32,
    pub modulator_ratio: i32,
    phase_velocity: f32,
    phasemod: f32,
    last_phasemod: f32,
}

const ZERO: PitchMods = PitchMods { pitchbend: 0.0, pitch_exp: 0.0, pitch_lin: 0.0, glide: 0.0, unison_detune: 1.0 };

fn drive_modulator(base: &OscBase, ratio_c: i32, ratio_m: i32, cmod: f32, mmod: f32, carrier: &mut Wavetable1D, modulator: &mut Wavetable1D) {
    let f = base.freq_modded;
    carrier.base.freq_base = f;
    carrier.base.freq_glide_target = f;
    modulator.base.freq_base = f * ratio_m.max(1) as f64 / ratio_c.max(1) as f64;
    if cmod != 0.0 || mmod != 0.0 {
        modulator.base.freq_base *= pitch_shift((mmod - cmod) * 24.0) as f64;
    }
    modulator.base.freq_glide_target = modulator.base.freq_base;
}

impl Fm {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.base.set_sample_rate(sr);
        self.carrier.set_sample_rate(sr);
        self.modulator.set_sample_rate(sr);
    }
    pub fn reset(&mut self) {
        self.carrier.reset();
        self.modulator.reset();
    }
    pub fn update(&mut self, t: &Tables, m: &PitchMods, fm_mod: f32, cmod: f32, mmod: f32) {
        self.base.update(m);
        drive_modulator(&self.base, self.carrier_ratio, self.modulator_ratio, cmod, mmod, &mut self.carrier, &mut self.modulator);
        self.modulator.update(&ZERO);
        let v = self.modulator.do_wavetable(t);
        let amt = (self.amount + fm_mod).max(0.0);
        if self.exponential {
            self.carrier.base.mod_freq_exp = (v * amt * 24.0) as f64;
        } else {
            self.carrier.base.mod_freq_lin = v as f64 * 15.0 * self.base.freq_modded * amt as f64;
        }
        self.carrier.update(&ZERO);
    }
    pub fn process(&mut self, t: &Tables) -> f32 {
        let out = self.carrier.do_wavetable(t);
        self.base.reset_flag = self.carrier.base.reset_flag;
        if self.base.reset_flag {
            self.base.reset_position = self.carrier.base.reset_position;
        }
        out
    }
}

impl Pm {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.base.set_sample_rate(sr);
        self.carrier.set_sample_rate(sr);
        self.modulator.set_sample_rate(sr);
    }
    pub fn reset(&mut self) {
        self.carrier.reset();
        self.modulator.reset();
    }
    pub fn update(&mut self, t: &Tables, m: &PitchMods, pm_mod: f32, cmod: f32, mmod: f32) {
        self.base.update(m);
        drive_modulator(&self.base, self.carrier_ratio, self.modulator_ratio, cmod, mmod, &mut self.carrier, &mut self.modulator);
        self.modulator.update(&ZERO);
        let v = self.modulator.do_wavetable(t);
        let p = (self.amount + pm_mod) * v;
        self.phase_velocity = p - self.last_phasemod;
        self.last_phasemod = self.phasemod;
        self.phasemod = p;
        // PMCarrierOsc::update: table chosen from the instantaneous frequency.
        let c = &mut self.carrier;
        c.base.update(&ZERO);
        c.wt_inc = WT_LEN_F * c.base.increment;
        c.sub = crate::tables::subtable_for((c.base.freq_modded + self.phase_velocity as f64 * c.base.sample_rate) as f32);
    }
    pub fn process(&mut self, t: &Tables) -> f32 {
        let c = &mut self.carrier;
        let idx = c.read_index + (self.phasemod * WT_LEN as f32) as f64;
        let mut tr = idx as i64;
        let frac = (idx - tr as f64) as f32;
        let mut nx = tr + 1;
        tr = tr.rem_euclid(WT_LEN as i64);
        nx = nx.rem_euclid(WT_LEN as i64);
        // Odin wraps these indices into [512, 1024), which reads the next (more band-limited)
        // sub-table in memory. Reproduced so PM patches keep their brightness.
        let table = t.get(c.wavetable, (c.sub + 1).min(SUBTABLES - 1));
        let out = lerp(table[tr as usize], table[nx as usize], frac);
        c.read_index += c.wt_inc;
        wrap(&mut c.read_index, &mut c.base.reset_flag, &mut c.base.reset_position);
        self.base.reset_flag = c.base.reset_flag;
        if self.base.reset_flag {
            self.base.reset_position = c.base.reset_position;
        }
        out
    }
}
