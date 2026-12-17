//! Elements: exciters (bow, blow, strike), modal resonator with banded waveguides, reed tube,
//! exciter envelope, and the voice that wires them together.
//!
//! Copyright 2014 Emilie Gillet. MIT license (see THIRD_PARTY.md). Rust port for SYMP, 2026;
//! changes from the original are listed in the crate docs.

use libm::{expf, powf, sqrtf};

use crate::stmlib::{soft_clip, semitones_to_ratio, CosineOsc, DelayLine, Rng, Svf, SvfMode};

/// Samples per control block, as on the hardware.
pub const BLOCK: usize = 16;
pub const MAX_MODES: usize = 64;
pub const MAX_BOWED_MODES: usize = 8;
const MAX_DELAY: usize = 1024;
const TUBE_DELAY: usize = 2048;
const NOISE_TABLE: usize = 16_384;

// --- Lookup tables, computed from `elements/resources/lookup_tables.py` -------------------

/// Exciter filter cutoff for a 0..1 control: 32 Hz .. 16 kHz, as normalised frequency.
fn svf_f(x: f32, fs: f32) -> f32 {
    (32.0 * powf(10.0, 2.7 * x.clamp(0.0, 1.0)) / fs).min(0.499)
}
fn svf_g(x: f32, fs: f32) -> f32 {
    libm::tanf(core::f32::consts::PI * svf_f(x, fs))
}
fn svf_h(x: f32, fs: f32) -> f32 {
    let g = svf_g(x, fs);
    1.0 / (1.0 + 2.0 * g + g * g)
}
fn svf_gain(x: f32, fs: f32) -> f32 {
    let f = svf_f(x, fs);
    (0.42 / f) * powf(4.0, f * f)
}
fn svf_r(x: f32) -> f32 {
    1.0 / (0.5 * powf(10.0, 3.0 * x.clamp(0.0, 1.0)))
}
fn four_decades(x: f32) -> f32 {
    powf(10.0, 4.0 * x.clamp(0.0, 1.0))
}
fn stiffness(geometry: f32) -> f32 {
    let g = geometry.clamp(0.0, 1.0);
    if g >= 255.0 / 256.0 {
        2.0
    } else if g < 0.25 {
        -(0.25 - g) * 0.25
    } else if g < 0.3 {
        0.0
    } else if g < 0.9 {
        let t = (g - 0.3) / 0.6;
        0.01 * powf(10.0, t * 2.005) - 0.01
    } else {
        let t = (g - 0.9) / 0.1;
        let t = t * t;
        1.5 - libm::cosf(t * core::f32::consts::PI) / 2.0
    }
}
/// Accent gain: 3 dB per tenth of strength, centred on 0.5.
fn accent_gain(strength: f32) -> f32 {
    powf(10.0, 1.5 * (strength.clamp(0.0, 1.0) - 0.5))
}

// --- Exciter --------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExciterModel {
    GranularNoise,
    /// Stands in for the hardware's sample player (see crate docs).
    SampleMallet,
    Mallet,
    Plectrum,
    Particles,
    Flow,
    Noise,
}

impl ExciterModel {
    fn from_index(i: usize) -> Self {
        match i {
            0 => Self::GranularNoise,
            1 => Self::SampleMallet,
            2 => Self::Mallet,
            3 => Self::Plectrum,
            4 => Self::Particles,
            5 => Self::Flow,
            _ => Self::Noise,
        }
    }
}

pub const FLAG_RISING: u8 = 1;
pub const FLAG_FALLING: u8 = 2;
pub const FLAG_GATE: u8 = 4;

#[derive(Clone)]
pub struct Exciter {
    pub model: ExciterModel,
    pub parameter: f32,
    pub timbre: f32,
    pub signature: f32,
    lp: Svf,
    damp_state: f32,
    particle_state: f32,
    particle_range: f32,
    damping: f32,
    phase: u32,
    delay: u32,
    plectrum_delay: u32,
    rng: Rng,
}

impl Exciter {
    pub fn new(seed: u32) -> Self {
        Self {
            model: ExciterModel::Mallet,
            parameter: 0.0,
            timbre: 0.99,
            signature: 0.0,
            lp: Svf::new(),
            damp_state: 0.0,
            particle_state: 0.5,
            particle_range: 1.0,
            damping: 0.0,
            phase: 0,
            delay: 0,
            plectrum_delay: 0,
            rng: Rng(seed),
        }
    }

    /// `set_meta`: one knob sweeps models `first..=last`, the fraction becomes the parameter.
    pub fn set_meta(&mut self, meta: f32, first: usize, last: usize) {
        let m = meta.clamp(0.0, 1.0) * (last - first + 1) as f32;
        let mi = m as usize;
        self.model = ExciterModel::from_index((first + mi).min(6));
        self.parameter = m - mi as f32;
    }

    pub fn damping(&self) -> f32 {
        self.damping
    }

    pub fn reset(&mut self) {
        self.lp.reset();
        self.damp_state = 0.0;
        self.particle_state = 0.5;
        self.particle_range = 1.0;
        self.damping = 0.0;
        self.phase = 0;
        self.delay = 0;
        self.plectrum_delay = 0;
    }

    pub fn process(&mut self, flags: u8, out: &mut [f32], noise: &[i16; NOISE_TABLE], fs: f32) {
        self.damping = 0.0;
        match self.model {
            ExciterModel::GranularNoise => self.granular(out, noise),
            ExciterModel::SampleMallet | ExciterModel::Mallet => self.mallet(flags, out, fs),
            ExciterModel::Plectrum => self.plectrum(flags, out, fs),
            ExciterModel::Particles => self.particles(flags, out, fs),
            ExciterModel::Flow => self.flow(flags, out),
            ExciterModel::Noise => {
                for o in out.iter_mut() {
                    *o = self.rng.uniform() - 0.5;
                }
            }
        }
        if self.model != ExciterModel::GranularNoise {
            if self.model == ExciterModel::Noise {
                self.lp.set_g_r(svf_g(self.timbre, fs), svf_r(self.parameter));
            } else {
                self.lp.set_g_r_h(svf_g(self.timbre, fs), 2.0, svf_h(self.timbre, fs));
            }
            for o in out.iter_mut() {
                *o = self.lp.process(*o, SvfMode::LowPass);
            }
        }
    }

    fn granular(&mut self, out: &mut [f32], noise: &[i16; NOISE_TABLE]) {
        let restart_prob = (0.01 * 4_294_967_296.0) as u32;
        let restart_point = ((self.parameter * 32767.0) as u32) << 17;
        let inc = (131_072.0 * semitones_to_ratio(72.0 * self.timbre - 60.0)) as u32;
        let base = ((self.signature * 8192.0) as usize).min(NOISE_TABLE / 2);
        let mut phase = self.phase;
        for o in out.iter_mut() {
            let pi = (phase >> 17) as usize;
            let pf = (phase & 0x1ffff) as f32 / 131_072.0;
            let a = noise[(base + pi) % NOISE_TABLE] as f32;
            let b = noise[(base + pi + 1) % NOISE_TABLE] as f32;
            *o = (a + (b - a) * pf) / 32768.0;
            phase = phase.wrapping_add(inc);
            if self.rng.word() < restart_prob {
                phase = restart_point;
            }
        }
        self.phase = phase;
    }

    fn mallet(&mut self, flags: u8, out: &mut [f32], fs: f32) {
        out.fill(0.0);
        if flags & FLAG_RISING != 0 {
            self.damp_state = 0.0;
            out[0] = svf_gain(self.timbre, fs);
        }
        if flags & FLAG_GATE == 0 {
            self.damp_state = 1.0 - 0.95 * (1.0 - self.damp_state);
        }
        self.damping = self.damp_state * (1.0 - self.parameter);
    }

    fn plectrum(&mut self, flags: u8, out: &mut [f32], fs: f32) {
        let amplitude = svf_gain(self.timbre, fs);
        let mut damp = self.damp_state;
        let mut impulse = 0.0;
        if flags & FLAG_RISING != 0 {
            impulse = -amplitude * (0.05 + self.signature * 0.2);
            // 64..4160 samples at 32 kHz, scaled to the host rate.
            self.plectrum_delay =
                ((4096.0 * self.parameter * self.parameter + 64.0) * fs / 32_000.0) as u32;
        }
        for o in out.iter_mut() {
            if self.plectrum_delay > 0 {
                self.plectrum_delay -= 1;
                if self.plectrum_delay == 0 {
                    impulse = amplitude;
                }
                damp = 1.0 - 0.997 * (1.0 - damp);
            } else {
                damp *= 0.9;
            }
            *o = impulse;
            impulse = 0.0;
        }
        self.damping = damp * 0.5;
        self.damp_state = damp;
    }

    fn particles(&mut self, flags: u8, out: &mut [f32], fs: f32) {
        if flags & FLAG_RISING != 0 {
            let r = self.rng.uniform();
            self.particle_state = 1.0 - 0.6 * r * r;
            self.delay = 0;
            self.particle_range = 1.0;
        }
        out.fill(0.0);
        if flags & FLAG_GATE == 0 {
            return;
        }
        let up = (0.7 * 4_294_967_296.0) as u32;
        let down = (0.3 * 4_294_967_296.0) as u32;
        let amplitude = svf_gain(self.timbre, fs);
        for o in out.iter_mut() {
            if self.delay == 0 {
                let a = self.rng.uniform();
                let amount = 1.05 + 0.5 * a * a;
                if self.rng.word() > up {
                    self.particle_state = (self.particle_state * amount).min(self.particle_range + 0.25);
                } else if self.rng.word() < down {
                    self.particle_state = (self.particle_state / amount).max(0.02);
                }
                self.delay = (self.particle_state * 0.15 * fs) as u32;
                let g = 1.0 - self.particle_range;
                *o = self.particle_state * amplitude * (1.0 - g * g);
                let decay = 1.0 - self.parameter;
                self.particle_range *= 1.0 - decay * decay * 0.5;
            } else {
                self.delay -= 1;
            }
        }
    }

    fn flow(&mut self, flags: u8, out: &mut [f32]) {
        let p = self.parameter;
        let scale = p * p * p * p;
        let threshold = 0.0001 + scale * 0.125;
        if flags & FLAG_RISING != 0 {
            self.particle_state = 0.5;
        }
        for o in out.iter_mut() {
            let s = self.rng.uniform();
            if s < threshold {
                self.particle_state = -self.particle_state;
            }
            *o = self.particle_state + (s - 0.5 - self.particle_state) * scale;
        }
    }
}

// --- Resonator ------------------------------------------------------------------------------

#[derive(Clone)]
pub struct Resonator {
    pub frequency: f32,
    pub geometry: f32,
    pub brightness: f32,
    pub damping: f32,
    pub position: f32,
    pub modulation_frequency: f32,
    pub modulation_offset: f32,
    pub resolution: usize,
    previous_position: f32,
    lfo_phase: f64,
    bow_signal: f32,
    clock: usize,
    f: [Svf; MAX_MODES],
    f_bow: [Svf; MAX_BOWED_MODES],
    d_bow: [DelayLine<MAX_DELAY>; MAX_BOWED_MODES],
}

impl Default for Resonator {
    fn default() -> Self {
        Self {
            frequency: 220.0 / 48_000.0,
            geometry: 0.25,
            brightness: 0.5,
            damping: 0.3,
            position: 0.999,
            modulation_frequency: 0.5 / 48_000.0,
            modulation_offset: 0.1,
            resolution: 52,
            previous_position: 0.0,
            lfo_phase: 0.0,
            bow_signal: 0.0,
            clock: 0,
            f: [Svf::new(); MAX_MODES],
            f_bow: [Svf::new(); MAX_BOWED_MODES],
            d_bow: [DelayLine::default(); MAX_BOWED_MODES],
        }
    }
}

#[inline]
fn bow_table(x: f32, velocity: f32) -> f32 {
    let x = 0.13 * velocity - x;
    let mut bow = libm::fabsf(x * 6.0) + 0.75;
    bow *= bow;
    bow *= bow;
    bow = (0.25 / bow).clamp(0.0025, 0.245);
    x * bow
}

impl Resonator {
    pub fn reset(&mut self) {
        self.previous_position = 0.0;
        self.lfo_phase = 0.0;
        self.bow_signal = 0.0;
        self.clock = 0;
        for f in self.f.iter_mut() {
            f.reset();
        }
        for f in self.f_bow.iter_mut() {
            f.reset();
        }
        for d in self.d_bow.iter_mut() {
            d.reset();
        }
    }

    fn compute_filters(&mut self) -> usize {
        self.clock = self.clock.wrapping_add(1);
        let mut stiff = stiffness(self.geometry);
        let mut harmonic = self.frequency;
        let mut stretch = 1.0f32;
        let mut q = 500.0 * four_decades(self.damping * 0.8);
        let mut att = 1.0 - self.geometry;
        att *= att;
        att *= att;
        att *= att;
        let brightness = self.brightness * (1.0 - 0.2 * att);
        let mut q_loss = brightness * (2.0 - brightness) * 0.85 + 0.15;
        let q_loss_rate = self.geometry * (2.0 - self.geometry) * 0.1;
        let mut num_modes = 0;
        for i in 0..self.resolution.min(MAX_MODES) {
            let update = i <= 24 || (i & 1) == (self.clock & 1);
            let mut pf = harmonic * stretch;
            if pf >= 0.49 {
                pf = 0.49;
            } else {
                num_modes = i + 1;
            }
            if update {
                self.f[i].set_f_q(pf, 1.0 + pf * q);
                if i < MAX_BOWED_MODES {
                    let mut period = (1.0 / pf) as usize;
                    while period >= MAX_DELAY {
                        period >>= 1;
                    }
                    self.d_bow[i].set_delay(period);
                    let g = self.f[i].g();
                    self.f_bow[i].set_g_q(g, 1.0 + pf * 1500.0);
                }
            }
            stretch += stiff;
            stiff *= if stiff < 0.0 { 0.93 } else { 0.98 };
            q_loss += q_loss_rate * (1.0 - q_loss);
            harmonic += self.frequency;
            q *= q_loss;
        }
        num_modes
    }

    pub fn process(&mut self, bow_strength: &[f32], input: &[f32], center: &mut [f32], sides: &mut [f32]) {
        let n = input.len();
        let num_modes = self.compute_filters();
        let num_bowed = MAX_BOWED_MODES.min(num_modes);
        let pos_inc = (self.position - self.previous_position) / n as f32;
        for k in 0..n {
            self.lfo_phase += f64::from(self.modulation_frequency);
            if self.lfo_phase >= 1.0 {
                self.lfo_phase -= 1.0;
            }
            self.previous_position += pos_inc;
            let lfo = if self.lfo_phase > 0.5 { 1.0 - self.lfo_phase } else { self.lfo_phase };
            let mut amps = CosineOsc::approximate(self.previous_position);
            let mut aux = CosineOsc::approximate(self.modulation_offset + lfo as f32);
            let mut inp = input[k] * 0.125;
            let (mut sc, mut ss) = (0.0f32, 0.0f32);
            amps.start();
            aux.start();
            for i in 0..num_modes {
                let s = self.f[i].process(inp, SvfMode::BandPass);
                sc += s * amps.next();
                ss += s * aux.next();
            }
            sides[k] = ss - sc;

            let mut bow_signal = 0.0;
            inp += self.bow_signal;
            amps.start();
            for i in 0..num_bowed {
                let s = 0.99 * self.d_bow[i].read();
                bow_signal += s;
                let s = self.f_bow[i].process(inp + s, SvfMode::BandPassNormalized);
                self.d_bow[i].write(s);
                sc += s * amps.next() * 8.0;
            }
            self.bow_signal = bow_table(bow_signal, bow_strength[k]);
            center[k] = sc;
        }
    }
}

// --- Tube -----------------------------------------------------------------------------------

#[derive(Clone)]
pub struct Tube {
    zero: f32,
    pole: f32,
    ptr: usize,
    line: [f32; TUBE_DELAY],
}

impl Default for Tube {
    fn default() -> Self {
        Self { zero: 0.0, pole: 0.0, ptr: 0, line: [0.0; TUBE_DELAY] }
    }
}

impl Tube {
    pub fn reset(&mut self) {
        self.zero = 0.0;
        self.pole = 0.0;
        self.ptr = 0;
        self.line.fill(0.0);
    }

    pub fn process(&mut self, frequency: f32, envelope: f32, damping: f32, timbre: f32, io: &mut [f32], gain: f32) {
        let mut delay = 1.0 / frequency;
        while delay >= TUBE_DELAY as f32 {
            delay *= 0.5;
        }
        let di = delay as usize;
        let df = delay - di as f32;
        let envelope = envelope.min(1.0);
        let damping = 3.6 - damping * 1.8;
        let lpf = (frequency * (1.0 + timbre * timbre * 256.0)).min(0.995);
        let mut d = self.ptr;
        for x in io.iter_mut() {
            let breath = *x * damping + 0.8;
            let a = self.line[(d + di) % TUBE_DELAY];
            let b = self.line[(d + di + 1) % TUBE_DELAY];
            let inp = a + (b - a) * df;
            let pd = -0.95 * (inp * envelope + self.zero) - breath;
            self.zero = inp;
            let reed = pd * -0.2 + 0.8;
            let out = (pd * reed + breath).clamp(-5.0, 5.0);
            self.line[d] = out * 0.5;
            d = if d == 0 { TUBE_DELAY - 1 } else { d - 1 };
            self.pole += lpf * (out - self.pole);
            *x += gain * envelope * self.pole;
        }
        self.ptr = d;
    }
}

// --- Exciter envelope (MultistageEnvelope in ADSR mode) -------------------------------------

#[derive(Clone, Copy, Debug)]
enum Shape {
    Quartic,
    Expo,
}

fn shape(s: Shape, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match s {
        Shape::Quartic => powf(t, 3.32),
        Shape::Expo => (1.0 - expf(-4.0 * t)) / (1.0 - expf(-4.0)),
    }
}

#[derive(Clone, Debug)]
pub struct Envelope {
    level: [f32; 4],
    time: [f32; 3],
    segment: usize,
    phase: f32,
    start: f32,
    value: f32,
}

impl Default for Envelope {
    fn default() -> Self {
        Self { level: [0.0, 1.0, 0.5, 0.0], time: [0.5; 3], segment: 3, phase: 0.0, start: 0.0, value: 0.0 }
    }
}

impl Envelope {
    pub fn reset(&mut self) {
        self.segment = 3;
        self.phase = 0.0;
        self.start = 0.0;
        self.value = 0.0;
    }

    pub fn set_adsr(&mut self, a: f32, d: f32, s: f32, r: f32) {
        self.level = [0.0, 1.0, s, 0.0];
        self.time = [a, d, r];
    }

    /// Phase increment per control tick for a 0..1 time control: 0.5 ms .. 8 s.
    fn increment(t: f32, control_rate: f32) -> f32 {
        let gamma = 0.175f32;
        let min_inc = 1.0 / (8.0 * control_rate);
        let max_inc = 1.0 / (0.0005 * control_rate);
        let a = powf(max_inc, -gamma);
        let b = powf(min_inc, -gamma);
        powf(a + (b - a) * t.clamp(0.0, 1.0), -1.0 / gamma)
    }

    pub fn process(&mut self, flags: u8, control_rate: f32) -> f32 {
        if flags & FLAG_RISING != 0 {
            self.start = if self.segment == 3 { self.level[0] } else { self.value };
            self.segment = 0;
            self.phase = 0.0;
        } else if flags & FLAG_FALLING != 0 {
            self.start = self.value;
            self.segment = 2;
            self.phase = 0.0;
        } else if self.phase >= 1.0 && self.segment < 3 {
            self.start = self.level[self.segment + 1];
            self.segment += 1;
            self.phase = 0.0;
        }
        if self.segment == 3 {
            self.value = self.level[3];
            return self.value;
        }
        let sustained = self.segment == 2 && flags & FLAG_GATE != 0;
        let inc = if sustained { 0.0 } else { Self::increment(self.time[self.segment], control_rate) };
        let s = if self.segment == 0 { Shape::Quartic } else { Shape::Expo };
        let t = shape(s, self.phase);
        self.phase += inc;
        self.value = self.start + (self.level[self.segment + 1] - self.start) * t;
        self.value
    }
}

// --- Voice ----------------------------------------------------------------------------------

/// Every front-panel control of Elements, 0..1.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub exciter_envelope_shape: f32,
    pub exciter_bow_level: f32,
    pub exciter_bow_timbre: f32,
    pub exciter_blow_level: f32,
    pub exciter_blow_meta: f32,
    pub exciter_blow_timbre: f32,
    pub exciter_strike_level: f32,
    pub exciter_strike_meta: f32,
    pub exciter_strike_timbre: f32,
    pub exciter_signature: f32,
    pub resonator_geometry: f32,
    pub resonator_brightness: f32,
    pub resonator_damping: f32,
    pub resonator_position: f32,
    /// LFO rate for the moving side pickup, in Hz.
    pub modulation_hz: f32,
    pub resonator_modulation_offset: f32,
    /// Stereo spread of the side pickup.
    pub space: f32,
}

impl Default for Patch {
    /// The firmware's init patch: a struck, slightly bright modal bar.
    fn default() -> Self {
        Self {
            exciter_envelope_shape: 1.0,
            exciter_bow_level: 0.0,
            exciter_bow_timbre: 0.5,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.8,
            exciter_strike_meta: 0.5,
            exciter_strike_timbre: 0.5,
            exciter_signature: 0.0,
            resonator_geometry: 0.2,
            resonator_brightness: 0.5,
            resonator_damping: 0.25,
            resonator_position: 0.3,
            modulation_hz: 0.5,
            resonator_modulation_offset: 0.1,
            space: 0.5,
        }
    }
}

pub struct Voice {
    fs: f32,
    envelope: Envelope,
    bow: Exciter,
    blow: Exciter,
    strike: Exciter,
    tube: Tube,
    resonator: Resonator,
    noise: [i16; NOISE_TABLE],
    previous_gate: bool,
    strength: f32,
    envelope_value: f32,
    raw: [f32; BLOCK],
    center: [f32; BLOCK],
    sides: [f32; BLOCK],
    bow_buf: [f32; BLOCK],
    blow_buf: [f32; BLOCK],
    strike_buf: [f32; BLOCK],
    bow_strength: [f32; BLOCK],
}

impl Voice {
    pub fn new(fs: f32, seed: u32) -> Self {
        let mut rng = Rng(seed ^ 0xE1E7_E275);
        let mut noise = [0i16; NOISE_TABLE];
        // Breath noise for the blow exciter: white noise through a gentle one-pole, so the
        // granular player has some texture to pick at.
        let mut lp = 0.0f32;
        for n in noise.iter_mut() {
            lp += 0.35 * ((rng.uniform() - 0.5) * 2.0 - lp);
            *n = (lp * 3.0 * 32767.0).clamp(-32767.0, 32767.0) as i16;
        }
        let mut bow = Exciter::new(seed.wrapping_mul(3).wrapping_add(1));
        bow.model = ExciterModel::Flow;
        bow.parameter = 0.7;
        bow.timbre = 0.5;
        let mut blow = Exciter::new(seed.wrapping_mul(5).wrapping_add(2));
        blow.model = ExciterModel::GranularNoise;
        let strike = Exciter::new(seed.wrapping_mul(7).wrapping_add(3));
        let mut envelope = Envelope::default();
        envelope.set_adsr(0.5, 0.5, 0.5, 0.5);
        Self {
            fs,
            envelope,
            bow,
            blow,
            strike,
            tube: Tube::default(),
            resonator: Resonator::default(),
            noise,
            previous_gate: false,
            strength: 0.0,
            envelope_value: 0.0,
            raw: [0.0; BLOCK],
            center: [0.0; BLOCK],
            sides: [0.0; BLOCK],
            bow_buf: [0.0; BLOCK],
            blow_buf: [0.0; BLOCK],
            strike_buf: [0.0; BLOCK],
            bow_strength: [0.0; BLOCK],
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.fs
    }

    pub fn set_sample_rate(&mut self, fs: f32) {
        self.fs = fs.max(8_000.0);
        self.reset();
    }

    /// Clear previous gate so the next `render(..., gate = true)` fires a rising edge.
    #[inline]
    pub fn retrigger(&mut self) {
        self.previous_gate = false;
    }

    /// Reset all filter, waveguide, tube, and envelope state in place without reallocating.
    pub fn reset(&mut self) {
        self.envelope.reset();
        self.bow.reset();
        self.blow.reset();
        self.strike.reset();
        self.tube.reset();
        self.resonator.reset();
        self.previous_gate = false;
        self.strength = 0.0;
        self.envelope_value = 0.0;
        self.raw.fill(0.0);
        self.center.fill(0.0);
        self.sides.fill(0.0);
        self.bow_buf.fill(0.0);
        self.blow_buf.fill(0.0);
        self.strike_buf.fill(0.0);
        self.bow_strength.fill(0.0);
    }

    fn gate_flags(&mut self, gate: bool) -> u8 {
        let mut f = 0;
        if gate {
            if !self.previous_gate {
                f |= FLAG_RISING;
            }
            f |= FLAG_GATE;
        } else if self.previous_gate {
            f = FLAG_FALLING;
        }
        self.previous_gate = gate;
        f
    }

    /// Renders `out_l.len()` samples. `note` is a MIDI pitch (fractional allowed), `strength`
    /// is velocity/accent 0..1, `gate` holds the exciters.
    pub fn render(&mut self, patch: &Patch, note: f32, strength: f32, gate: bool, out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut done = 0;
        while done < n {
            let len = BLOCK.min(n - done);
            self.block(patch, note, strength, gate, len);
            let spread = patch.space;
            for j in 0..len {
                let side = self.sides[j] * spread;
                out_l[done + j] = soft_clip(self.center[j] + side);
                out_r[done + j] = soft_clip(self.center[j] - side);
            }
            done += len;
        }
    }

    fn block(&mut self, patch: &Patch, note: f32, strength: f32, gate: bool, size: usize) {
        let fs = self.fs;
        let frequency = (440.0 * semitones_to_ratio(note - 69.0) / fs).min(0.49);
        let flags = self.gate_flags(gate);
        let control_rate = fs / BLOCK as f32;

        let shape = patch.exciter_envelope_shape;
        let mut env_gain = 1.0;
        if shape < 0.4 {
            let a = shape * 0.75 + 0.15;
            let dr = a * 1.8;
            self.envelope.set_adsr(a, dr, 0.0, dr);
            env_gain = 5.0 - shape * 10.0;
        } else if shape < 0.6 {
            let s = (shape - 0.4) * 5.0;
            self.envelope.set_adsr(0.45, 0.81, s, 0.81);
        } else {
            let a = (1.0 - shape) * 0.75 + 0.15;
            let dr = a * 1.8;
            self.envelope.set_adsr(a, dr, 1.0, dr);
        }
        let env = self.envelope.process(flags, control_rate) * env_gain;
        let env_inc = (env - self.envelope_value) / size as f32;

        let brightness_factor = 0.4 + 0.6 * patch.resonator_brightness;
        self.bow.timbre = patch.exciter_bow_timbre * brightness_factor;
        self.blow.parameter = patch.exciter_blow_meta;
        self.blow.timbre = patch.exciter_blow_timbre;
        self.blow.signature = patch.exciter_signature;
        let sm = patch.exciter_strike_meta;
        self.strike.set_meta(if sm <= 0.4 { sm * 0.625 } else { sm * 1.25 - 0.25 }, 1, 4);
        self.strike.timbre = patch.exciter_strike_timbre;
        self.strike.signature = patch.exciter_signature;

        let noise = &self.noise;
        self.bow.process(flags, &mut self.bow_buf[..size], noise, fs);

        let mut blow_level = patch.exciter_blow_level * 1.5;
        let tube_level = if blow_level > 1.0 { (blow_level - 1.0) * 2.0 } else { 0.0 };
        blow_level = if blow_level < 1.0 { blow_level * 0.4 } else { 0.4 };
        self.blow.process(flags, &mut self.blow_buf[..size], noise, fs);
        self.tube.process(frequency, env, patch.resonator_damping, tube_level, &mut self.blow_buf[..size], tube_level * 0.5);
        for x in &mut self.blow_buf[..size] {
            *x *= blow_level;
        }
        self.strike.process(flags, &mut self.strike_buf[..size], noise, fs);

        let mut strike_level = patch.exciter_strike_level * 1.25;
        let strike_bleed = if strike_level > 1.0 { (strike_level - 1.0) * 2.0 } else { 0.0 };
        strike_level = strike_level.min(1.0) * 1.5;

        let strength_inc = (strength - self.strength) / size as f32;
        for i in 0..size {
            self.strength += strength_inc;
            self.envelope_value += env_inc;
            let accent = accent_gain(self.strength);
            let e0 = self.envelope_value;
            self.bow_strength[i] = e0 * patch.exciter_bow_level;
            self.strike_buf[i] *= accent;
            let e = e0 * accent;
            let mut x = self.bow_buf[i] * self.bow_strength[i] * 0.125 * accent;
            x += self.blow_buf[i] * e;
            x += self.strike_buf[i] * strike_level;
            self.raw[i] = x * 0.5;
        }

        let mut damping = patch.resonator_damping;
        damping -= self.strike.damping() * strike_level * 0.125;
        damping -= (1.0 - self.bow_strength[0]) * patch.exciter_bow_level * 0.0625;
        let damping = damping.max(0.0);

        let r = &mut self.resonator;
        r.frequency = frequency;
        r.geometry = patch.resonator_geometry;
        r.brightness = patch.resonator_brightness;
        r.position = patch.resonator_position;
        r.damping = damping;
        r.modulation_frequency = patch.modulation_hz / fs;
        r.modulation_offset = patch.resonator_modulation_offset;
        r.process(&self.bow_strength[..size], &self.raw[..size], &mut self.center[..size], &mut self.sides[..size]);

        for i in 0..size {
            self.center[i] += strike_bleed * self.strike_buf[i];
        }
    }
}

/// RMS helper for tests and level meters.
pub fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    sqrtf(x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32)
}
