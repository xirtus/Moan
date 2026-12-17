//! Project SYMP — Wave 6 Drum & Percussion Synthesizers (`swtd_wave6_drums.rs`).
//!
//! Clean-room, zero-allocation (in real-time paths), `#![no_std]`-compatible
//! implementations of `symp_model::SympInstrument` using trademark-free SYMP names:
//! 1. `SympTanzBear14Engine`   (`"org.symp.franzbaer"`,   `"SYMP Franz-14"`,   `"Drums"`)
//! 2. `SympBruteImpact10Engine` (`"org.symp.drumfruit"`,   `"SYMP Fruit Impact-10"`, `"Drums"`)
//! 3. `SympHexDrums10Engine`   (`"org.symp.hexenkessel"`, `"SYMP Kessel-10"`,   `"Drums"`)
//! 4. `SympPerkons4Engine`     (`"org.symp.hd0815"`,      `"SYMP Thunder-4"`,     `"Drums"`)
//! 5. `SympEdgePerc2Engine`    (`"org.symp.dampf"`,       `"SYMP Steam Edge"`,    `"Drums"`)
//! 6. `SympPulsar4Engine`      (`"org.symp.pilsner23"`,   `"SYMP Chaos Coil-4"`,      `"Drums"`)
//! 7. `SympRhythm1000Engine`   (`"org.symp.t000r"`,       `"SYMP Rhythm-1000"`,   `"Drums"`)
//! 8. `SympRytm12Engine`       (`"org.symp.herzrasen"`,   `"SYMP Heartbeat-12"`,       `"Drums"`)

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

// ============================================================================
// Shared Zero-Allocation Drum DSP Building Blocks
// ============================================================================

const STEREO_DELAY_LEN: usize = 32768;
const STEREO_DELAY_MASK: usize = STEREO_DELAY_LEN - 1;

#[inline]
fn semitones_ratio(semi: f32) -> f32 {
    2.0_f32.powf(semi * (1.0 / 12.0))
}

#[inline]
fn exp_decay_coeff(time_s: f32, sr: f32) -> f32 {
    let samples = (time_s.max(0.0004) * sr).max(1.0);
    (-1.0 / samples).exp()
}

#[inline]
fn pan_gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(-1.0, 1.0);
    let angle = (p + 1.0) * 0.25 * PI;
    (angle.cos(), angle.sin())
}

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

#[derive(Clone, Copy)]
struct DrumOsc {
    phase: f32,
}

impl DrumOsc {
    const fn new() -> Self {
        Self { phase: 0.0 }
    }

    fn reset(&mut self, phase: f32) {
        self.phase = phase.rem_euclid(1.0);
    }

    #[inline]
    fn advance(&mut self, freq_hz: f32, sr: f32) -> (f32, f32) {
        let dt = (freq_hz / sr).clamp(1e-6, 0.45);
        let p = self.phase;
        self.phase += dt;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }
        (p, dt)
    }

    #[inline]
    fn next_sine(&mut self, freq_hz: f32, sr: f32) -> f32 {
        let (p, _) = self.advance(freq_hz, sr);
        (p * TAU).sin()
    }

    #[inline]
    fn next_tri(&mut self, freq_hz: f32, sr: f32) -> f32 {
        let (p, _) = self.advance(freq_hz, sr);
        let t = 2.0 * p - 1.0;
        1.0 - 2.0 * t.abs()
    }

    #[inline]
    fn next_saw(&mut self, freq_hz: f32, sr: f32) -> f32 {
        let (p, dt) = self.advance(freq_hz, sr);
        2.0 * p - 1.0 - poly_blep(p, dt)
    }

    #[inline]
    fn next_pulse(&mut self, freq_hz: f32, sr: f32, pw: f32) -> f32 {
        let (p, dt) = self.advance(freq_hz, sr);
        let w = pw.clamp(0.08, 0.92);
        let mut y = if p < w { 1.0 } else { -1.0 };
        y += poly_blep(p, dt);
        y -= poly_blep((p - w).rem_euclid(1.0), dt);
        y
    }
}

/// 6-oscillator inharmonic square bank for classic analog hats & cymbals.
#[derive(Clone, Copy)]
struct MetalBank6 {
    phases: [f32; 6],
}

impl MetalBank6 {
    const RATIOS: [f32; 6] = [1.0, 1.482, 1.936, 2.548, 3.175, 4.022];

    const fn new() -> Self {
        Self { phases: [0.0; 6] }
    }

    fn reset(&mut self) {
        self.phases = [0.0; 6];
    }

    #[inline]
    fn next(&mut self, base_hz: f32, sr: f32) -> f32 {
        let mut sum = 0.0;
        for i in 0..6 {
            let dt = ((base_hz * Self::RATIOS[i]) / sr).clamp(1e-5, 0.45);
            self.phases[i] += dt;
            if self.phases[i] >= 1.0 {
                self.phases[i] -= self.phases[i].floor();
            }
            sum += if self.phases[i] < 0.5 { 1.0 } else { -1.0 };
        }
        sum * (1.0 / 6.0)
    }
}

/// Zero-allocation stereo delay line (boxed in `new()`).
#[derive(Clone)]
struct StereoDelay {
    buf_l: [f32; STEREO_DELAY_LEN],
    buf_r: [f32; STEREO_DELAY_LEN],
    write_idx: usize,
    lp_l: f32,
    lp_r: f32,
    sr: f32,
}

impl StereoDelay {
    fn new(sr: f32) -> Self {
        Self {
            buf_l: [0.0; STEREO_DELAY_LEN],
            buf_r: [0.0; STEREO_DELAY_LEN],
            write_idx: 0,
            lp_l: 0.0,
            lp_r: 0.0,
            sr: sr.max(8000.0),
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
    }

    fn clear(&mut self) {
        self.buf_l = [0.0; STEREO_DELAY_LEN];
        self.buf_r = [0.0; STEREO_DELAY_LEN];
        self.write_idx = 0;
        self.lp_l = 0.0;
        self.lp_r = 0.0;
    }

    #[inline]
    fn read_tap(buf: &[f32; STEREO_DELAY_LEN], write_idx: usize, delay_samples: f32) -> f32 {
        let max_d = (STEREO_DELAY_LEN - 4) as f32;
        let d = delay_samples.clamp(1.0, max_d);
        let d0 = d.floor() as usize;
        let frac = d - d0 as f32;
        let i0 = write_idx.wrapping_sub(d0) & STEREO_DELAY_MASK;
        let i1 = write_idx.wrapping_sub(d0 + 1) & STEREO_DELAY_MASK;
        buf[i0] * (1.0 - frac) + buf[i1] * frac
    }

    #[inline]
    fn process(&mut self, in_l: f32, in_r: f32, time_s: f32, fb: f32, damp_hz: f32) -> (f32, f32) {
        let d_l = time_s.clamp(0.01, 0.65) * self.sr;
        let d_r = (time_s.clamp(0.01, 0.65) * 1.07) * self.sr;
        let tap_l = Self::read_tap(&self.buf_l, self.write_idx, d_l);
        let tap_r = Self::read_tap(&self.buf_r, self.write_idx, d_r);

        let g_lp = (-TAU * damp_hz.clamp(400.0, 14000.0) / self.sr).exp();
        self.lp_l = tap_l * (1.0 - g_lp) + self.lp_l * g_lp;
        self.lp_r = tap_r * (1.0 - g_lp) + self.lp_r * g_lp;

        let fb_c = fb.clamp(0.0, 0.88);
        self.buf_l[self.write_idx] = (in_l + self.lp_r * fb_c).tanh();
        self.buf_r[self.write_idx] = (in_r + self.lp_l * fb_c).tanh();
        self.write_idx = (self.write_idx + 1) & STEREO_DELAY_MASK;
        (tap_l, tap_r)
    }
}

/// Simple zero-alloc stereo bus compressor.
#[derive(Clone, Copy)]
struct BusCompressor {
    env: f32,
}

impl BusCompressor {
    const fn new() -> Self {
        Self { env: 0.0 }
    }

    fn clear(&mut self) {
        self.env = 0.0;
    }

    #[inline]
    fn process(&mut self, l: f32, r: f32, thresh: f32, amount: f32, sr: f32) -> (f32, f32) {
        let peak = l.abs().max(r.abs());
        let att = exp_decay_coeff(0.002, sr);
        let rel = exp_decay_coeff(0.090, sr);
        if peak > self.env {
            self.env = peak + att * (self.env - peak);
        } else {
            self.env = peak + rel * (self.env - peak);
        }
        let thr = (1.0 - thresh.clamp(0.0, 0.92)).max(0.08);
        let over = (self.env - thr).max(0.0);
        let gain_red = 1.0 / (1.0 + over * amount.clamp(0.0, 1.0) * 6.0);
        let makeup = 1.0 + amount.clamp(0.0, 1.0) * thresh * 0.65;
        let g = gain_red * makeup;
        (l * g, r * g)
    }
}

/// 4-pole nonlinear TPT ladder filter for EdgePerc-2.
#[derive(Clone, Copy)]
struct Ladder24 {
    s: [f32; 4],
}

impl Ladder24 {
    const fn new() -> Self {
        Self { s: [0.0; 4] }
    }

    fn clear(&mut self) {
        self.s = [0.0; 4];
    }

    #[inline]
    fn process(&mut self, x: f32, cutoff_hz: f32, res: f32, high_pass: bool, sr: f32) -> f32 {
        let fc = cutoff_hz.clamp(25.0, sr * 0.42);
        let g = (PI * fc / sr).tan().clamp(1e-4, 4.0);
        let g1 = g / (1.0 + g);
        let g2 = g1 * g1;
        let g3 = g2 * g1;
        let g4 = g2 * g2;

        let k = res.clamp(0.0, 0.95) * 3.8;
        let s_sum = g3 * self.s[0] + g2 * self.s[1] + g1 * self.s[2] + self.s[3];
        let u = ((x - k * s_sum) / (1.0 + k * g4)).tanh();

        let mut v = u;
        let mut y = [0.0_f32; 4];
        for i in 0..4 {
            let delta = (v - self.s[i]) * g1;
            let out = delta + self.s[i];
            self.s[i] = (out + delta).tanh();
            y[i] = out;
            v = out;
        }
        if high_pass {
            (u - 4.0 * y[0] + 6.0 * y[1] - 4.0 * y[2] + y[3]).clamp(-3.5, 3.5)
        } else {
            y[3]
        }
    }
}

// ============================================================================
// 1. SympTanzBear14Engine ("org.symp.franzbaer", "SYMP Franz-14")
// ============================================================================

pub const TANZBEAR14_PARAM_COUNT: usize = 16;
pub const TANZBEAR14_PRESET_COUNT: usize = 4;
const TANZBEAR14_VOICES: usize = 14;

static TANZBEAR14_PARAM_SPECS: [ParamSpec; TANZBEAR14_PARAM_COUNT] = [
    ParamSpec::new(0, "Master Tune", "Global", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(1, "BD1 Tune", "Kick 1", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(2, "BD1 Decay", "Kick 1", 0.05, 1.5, 0.42, "s", false),
    ParamSpec::new(3, "BD2 Tune", "Kick 2", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(4, "BD2 Decay", "Kick 2", 0.08, 2.0, 0.68, "s", false),
    ParamSpec::new(5, "Snare Tune", "Snare", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(6, "Snare Snappy", "Snare", 0.0, 1.0, 0.58, "", false),
    ParamSpec::new(7, "Clap Spread", "Clap", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(8, "Hat Decay", "Hats", 0.02, 0.80, 0.24, "s", false),
    ParamSpec::new(9, "Cymbal Tone", "Cymbal", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(10, "Tom Tune", "Toms", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(11, "Tom Decay", "Toms", 0.05, 1.20, 0.32, "s", false),
    ParamSpec::new(12, "Perc Tune", "Perc", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(13, "Bus Drive", "Bus", 0.0, 1.0, 0.25, "", false),
    ParamSpec::new(14, "Stereo Width", "Out", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(15, "Master Gain", "Out", 0.0, 1.0, 0.80, "", false),
];

#[derive(Clone, Copy)]
struct TanzBear14Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; TANZBEAR14_PARAM_COUNT],
}

static TANZBEAR14_PRESETS: [TanzBear14Preset; TANZBEAR14_PRESET_COUNT] = [
    TanzBear14Preset {
        name: "Berlin Analog 14",
        category: "Techno",
        vals: [
            0.0, 0.0, 0.42, 0.0, 0.68, 0.0, 0.58, 0.50, 0.24, 0.55, 0.0, 0.32, 0.0, 0.25, 0.55,
            0.80,
        ],
    },
    TanzBear14Preset {
        name: "Sub Tanz Club",
        category: "House",
        vals: [
            -2.0, -2.5, 0.55, -4.0, 1.15, 1.5, 0.45, 0.62, 0.32, 0.48, -3.0, 0.42, 2.0, 0.34, 0.65,
            0.82,
        ],
    },
    TanzBear14Preset {
        name: "Crispy Electro",
        category: "Electro",
        vals: [
            1.5, 2.0, 0.28, 1.0, 0.48, 3.0, 0.82, 0.35, 0.16, 0.78, 2.5, 0.22, 4.0, 0.18, 0.72,
            0.78,
        ],
    },
    TanzBear14Preset {
        name: "Overdriven Warehouse",
        category: "Industrial",
        vals: [
            -3.0, -1.0, 0.65, -2.0, 0.90, -2.0, 0.72, 0.70, 0.38, 0.65, -4.0, 0.48, -2.0, 0.78,
            0.45, 0.76,
        ],
    },
];

#[derive(Clone, Copy)]
struct TanzVoice {
    active: bool,
    vel: f32,
    amp_env: f32,
    pitch_env: f32,
    noise_env: f32,
    clap_timer: f32,
    pitch_mul: f32,
    osc1: DrumOsc,
    osc2: DrumOsc,
    svf: CytomicSvf,
}

impl TanzVoice {
    const fn new() -> Self {
        Self {
            active: false,
            vel: 0.0,
            amp_env: 0.0,
            pitch_env: 0.0,
            noise_env: 0.0,
            clap_timer: 0.0,
            pitch_mul: 1.0,
            osc1: DrumOsc::new(),
            osc2: DrumOsc::new(),
            svf: CytomicSvf::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.vel = 0.0;
        self.amp_env = 0.0;
        self.pitch_env = 0.0;
        self.noise_env = 0.0;
        self.clap_timer = 0.0;
        self.pitch_mul = 1.0;
        self.osc1.reset(0.0);
        self.osc2.reset(0.0);
        self.svf.clear();
    }
}

/// 14-instrument analog drum computer (`"org.symp.franzbaer"`).
#[derive(Clone)]
pub struct SympTanzBear14Engine {
    sr: f32,
    params: [f32; TANZBEAR14_PARAM_COUNT],
    smooth: [Smoother; TANZBEAR14_PARAM_COUNT],
    voices: [TanzVoice; TANZBEAR14_VOICES],
    metal: MetalBank6,
    rng: DetRng,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
}

impl SympTanzBear14Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; TANZBEAR14_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 6.0, sr); TANZBEAR14_PARAM_COUNT];
        for i in 0..TANZBEAR14_PARAM_COUNT {
            params[i] = TANZBEAR14_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 6.0, sr);
        }
        let mut eng = Self {
            sr,
            params,
            smooth,
            voices: [TanzVoice::new(); TANZBEAR14_VOICES],
            metal: MetalBank6::new(),
            rng: DetRng::new(0xFA22_BAE4_0001_0001),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
        };
        eng.load_preset(0);
        eng
    }

    fn map_note(note: u8) -> (usize, f32) {
        let inst = match note {
            35 => 0,                          // BD1
            36 => 1,                          // BD2
            38 | 40 => 2,                     // SD
            37 => 3,                          // RS
            49 | 51 | 52 | 55 | 57 | 59 => 4, // CY
            46 => 5,                          // OH
            42 | 44 => 6,                     // CH
            53 | 75 => 7,                     // CL
            39 => 8,                          // CP
            41 | 43 => 9,                     // LTC
            45 | 47 => 10,                    // MTC
            48 | 50 => 11,                    // HTC
            56 => 12,                         // CB
            54 => 13,                         // MA
            _ => (note as usize) % TANZBEAR14_VOICES,
        };
        let pitch_mul = if (35..=59).contains(&note) || note == 75 {
            1.0
        } else {
            semitones_ratio((note as f32 - 48.0).clamp(-12.0, 12.0) * 0.25)
        };
        (inst, pitch_mul)
    }

    fn trigger(&mut self, note: u8, vel: f32) {
        let (inst, pitch_mul) = Self::map_note(note);
        // CH (6) chokes OH (5)
        if inst == 6 {
            self.voices[5].amp_env *= 0.08;
        }
        let v = &mut self.voices[inst];
        v.active = true;
        v.vel = vel.clamp(0.05, 1.0);
        v.amp_env = 1.0;
        v.pitch_env = 1.0;
        v.noise_env = 1.0;
        v.clap_timer = 0.0;
        v.pitch_mul = pitch_mul;
        v.osc1.reset(0.0);
        v.osc2.reset(0.25);
        v.svf.clear();
    }
}

impl SympInstrument for SympTanzBear14Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.franzbaer"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Franz-14"
    }
    fn category(&self) -> &'static str {
        "Drums"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &TANZBEAR14_PARAM_SPECS
    }
    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < TANZBEAR14_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }
    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < TANZBEAR14_PARAM_COUNT {
            let v = TANZBEAR14_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }
    fn preset_count(&self) -> usize {
        TANZBEAR14_PRESET_COUNT
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(TANZBEAR14_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: TANZBEAR14_PRESETS[idx].name,
            category: TANZBEAR14_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        let idx = index.min(TANZBEAR14_PRESET_COUNT - 1);
        let vals = TANZBEAR14_PRESETS[idx].vals;
        for i in 0..TANZBEAR14_PARAM_COUNT {
            let v = TANZBEAR14_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(6.0, self.sr);
        }
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }
    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.metal.reset();
        self.rng = DetRng::new(0xFA22_BAE4_0001_0001);
        self.sat_l.clear();
        self.sat_r.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        for i in 0..TANZBEAR14_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;
        let pans: [f32; TANZBEAR14_VOICES] = [
            0.0, 0.0, -0.08, 0.22, 0.35, -0.28, -0.22, 0.30, -0.18, -0.40, 0.05, 0.42, 0.18, -0.35,
        ];

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                if let SympEventKind::NoteOn { note, velocity } = events[ev_idx].kind {
                    self.trigger(note, velocity);
                }
                ev_idx += 1;
            }

            let m_tune = semitones_ratio(self.smooth[0].next());
            let bd1_tune = semitones_ratio(self.smooth[1].next());
            let bd1_dec = self.smooth[2].next();
            let bd2_tune = semitones_ratio(self.smooth[3].next());
            let bd2_dec = self.smooth[4].next();
            let sd_tune = semitones_ratio(self.smooth[5].next());
            let sd_snap = self.smooth[6].next();
            let cp_spread = self.smooth[7].next();
            let hat_dec = self.smooth[8].next();
            let cym_tone = self.smooth[9].next();
            let tom_tune = semitones_ratio(self.smooth[10].next());
            let tom_dec = self.smooth[11].next();
            let perc_tune = semitones_ratio(self.smooth[12].next());
            let drive = self.smooth[13].next();
            let width = self.smooth[14].next();
            let gain = self.smooth[15].next();

            let noise = self.rng.next_bipolar();
            let metal = self.metal.next(310.0 * m_tune, self.sr);

            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;

            for i in 0..TANZBEAR14_VOICES {
                let v = &mut self.voices[i];
                if !v.active {
                    continue;
                }
                let pm = v.pitch_mul * m_tune;
                let sig = match i {
                    0 => {
                        // BD1: punchy analog kick
                        v.amp_env *= exp_decay_coeff(bd1_dec, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.018, self.sr);
                        let f = (48.0 * bd1_tune * pm) * (1.0 + 3.8 * v.pitch_env);
                        let body = v.osc1.next_sine(f, self.sr);
                        let click = v.osc2.next_tri(f * 2.5, self.sr) * v.pitch_env * 0.45;
                        (body + click) * v.amp_env * 1.1
                    }
                    1 => {
                        // BD2: deep 808-style sub kick
                        v.amp_env *= exp_decay_coeff(bd2_dec, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.030, self.sr);
                        let f = (40.0 * bd2_tune * pm) * (1.0 + 2.4 * v.pitch_env);
                        (v.osc1.next_sine(f, self.sr) * 1.15) * v.amp_env
                    }
                    2 => {
                        // SD: dual resonator + snappy noise
                        v.amp_env *= exp_decay_coeff(0.18, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.012, self.sr);
                        v.noise_env *= exp_decay_coeff(0.14 + sd_snap * 0.12, self.sr);
                        let f1 = 185.0 * sd_tune * pm * (1.0 + 0.8 * v.pitch_env);
                        let body = v.osc1.next_sine(f1, self.sr)
                            + 0.5 * v.osc2.next_tri(f1 * 1.52, self.sr);
                        let snap = v.svf.process(
                            noise,
                            2400.0 + sd_snap * 2600.0,
                            0.9,
                            SvfMode::Bp12,
                            self.sr,
                        );
                        body * v.amp_env * 0.65 + snap * v.noise_env * (0.35 + sd_snap * 0.85)
                    }
                    3 => {
                        // RS: rimshot
                        v.amp_env *= exp_decay_coeff(0.032, self.sr);
                        let p1 = v.osc1.next_pulse(490.0 * perc_tune * pm, self.sr, 0.5);
                        let p2 = v.osc2.next_sine(1680.0 * perc_tune * pm, self.sr);
                        v.svf
                            .process((p1 + p2) * 0.6, 1200.0, 1.4, SvfMode::Bp12, self.sr)
                            * v.amp_env
                            * 1.4
                    }
                    4 => {
                        // CY: cymbal
                        v.amp_env *= exp_decay_coeff(0.65, self.sr);
                        let hp = v.svf.process(
                            metal + noise * 0.25,
                            3200.0 + cym_tone * 4800.0,
                            0.8,
                            SvfMode::Hp12,
                            self.sr,
                        );
                        hp * v.amp_env * 0.75
                    }
                    5 => {
                        // OH: open hat
                        v.amp_env *= exp_decay_coeff(hat_dec.max(0.08), self.sr);
                        v.svf.process(
                            metal + noise * 0.2,
                            5800.0 + cym_tone * 3000.0,
                            0.85,
                            SvfMode::Hp12,
                            self.sr,
                        ) * v.amp_env
                            * 0.75
                    }
                    6 => {
                        // CH: closed hat
                        v.amp_env *= exp_decay_coeff((hat_dec * 0.22).clamp(0.015, 0.14), self.sr);
                        v.svf.process(
                            metal + noise * 0.18,
                            6500.0 + cym_tone * 3200.0,
                            0.9,
                            SvfMode::Hp12,
                            self.sr,
                        ) * v.amp_env
                            * 0.72
                    }
                    7 => {
                        // CL: claves
                        v.amp_env *= exp_decay_coeff(0.045, self.sr);
                        let s1 = v.osc1.next_sine(2450.0 * perc_tune * pm, self.sr);
                        let s2 = v.osc2.next_sine(2580.0 * perc_tune * pm, self.sr);
                        (s1 + s2) * 0.5 * v.amp_env
                    }
                    8 => {
                        // CP: multi-burst hand clap
                        v.clap_timer += 1.0 / self.sr;
                        let burst_period = 0.008 + cp_spread * 0.012;
                        let burst = if v.clap_timer < burst_period * 3.0 {
                            let phase = (v.clap_timer % burst_period) / burst_period;
                            (1.0 - phase).powf(2.2)
                        } else {
                            v.amp_env *= exp_decay_coeff(0.16, self.sr);
                            v.amp_env * 0.65
                        };
                        v.svf.process(noise, 1350.0, 1.5, SvfMode::Bp12, self.sr) * burst * 1.45
                    }
                    9 | 10 | 11 => {
                        // LTC, MTC, HTC
                        let base_f = match i {
                            9 => 92.0,
                            10 => 135.0,
                            _ => 195.0,
                        };
                        v.amp_env *= exp_decay_coeff(tom_dec, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.028, self.sr);
                        let f = base_f * tom_tune * pm * (1.0 + 0.95 * v.pitch_env);
                        v.osc1.next_sine(f, self.sr) * v.amp_env
                    }
                    12 => {
                        // CB: cowbell
                        v.amp_env *= exp_decay_coeff(0.16, self.sr);
                        let s1 = v.osc1.next_pulse(540.0 * perc_tune * pm, self.sr, 0.5);
                        let s2 = v.osc2.next_pulse(800.0 * perc_tune * pm, self.sr, 0.5);
                        v.svf
                            .process((s1 + s2) * 0.5, 950.0, 1.8, SvfMode::Bp12, self.sr)
                            * v.amp_env
                            * 1.2
                    }
                    _ => {
                        // MA: maracas
                        v.amp_env *= exp_decay_coeff(0.035, self.sr);
                        v.svf.process(noise, 7200.0, 0.7, SvfMode::Hp12, self.sr) * v.amp_env * 0.65
                    }
                };

                if v.amp_env < 1e-4 && (i != 8 || v.clap_timer > 0.15) {
                    v.active = false;
                }

                let (pl, pr) = pan_gains(pans[i] * width);
                let out = sig * v.vel;
                sum_l += out * pl;
                sum_r += out * pr;
            }

            let drv = 1.0 + drive * 4.2;
            let wl = self.sat_l.process(sum_l * drv) * gain * 0.85;
            let wr = self.sat_r.process(sum_r * drv) * gain * 0.85;
            out_l[s] = soft_limit(self.dc_l.process(wl));
            out_r[s] = soft_limit(self.dc_r.process(wr));
        }
    }
}

// ============================================================================
// 2. SympBruteImpact10Engine ("org.symp.drumfruit", "SYMP Fruit Impact-10")
// ============================================================================

pub const BRUTE_IMPACT_PARAM_COUNT: usize = 16;
pub const BRUTE_IMPACT_PRESET_COUNT: usize = 4;
const BRUTE_IMPACT_VOICES: usize = 10;

static BRUTE_IMPACT_PARAM_SPECS: [ParamSpec; BRUTE_IMPACT_PARAM_COUNT] = [
    ParamSpec::new(0, "Master Tune", "Global", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(1, "Kick Pitch", "Kick", 30.0, 90.0, 48.0, "Hz", false),
    ParamSpec::new(2, "Kick Decay", "Kick", 0.05, 1.5, 0.38, "s", false),
    ParamSpec::new(3, "Kick Impact", "Kick", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(4, "Snare1 Tone", "Snare", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(5, "Snare2 Snap", "Snare", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(6, "Tom Decay", "Toms", 0.05, 1.2, 0.32, "s", false),
    ParamSpec::new(7, "Hat Decay", "Hats", 0.02, 0.8, 0.22, "s", false),
    ParamSpec::new(8, "Cymbal Decay", "Cymbal", 0.1, 2.0, 0.72, "s", false),
    ParamSpec::new(9, "FM Ratio", "FM Drum", 0.5, 8.0, 2.35, "", false),
    ParamSpec::new(10, "FM Amount", "FM Drum", 0.0, 1.0, 0.58, "", false),
    ParamSpec::new(11, "Color", "Char", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(12, "Brute Factor", "Bus", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(
        13,
        "Bus Cutoff",
        "Bus",
        250.0,
        18000.0,
        12500.0,
        "Hz",
        false,
    ),
    ParamSpec::new(14, "Stereo Width", "Out", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(15, "Master Gain", "Out", 0.0, 1.0, 0.80, "", false),
];

#[derive(Clone, Copy)]
struct BruteImpactPreset {
    name: &'static str,
    category: &'static str,
    vals: [f32; BRUTE_IMPACT_PARAM_COUNT],
}

static BRUTE_IMPACT_PRESETS: [BruteImpactPreset; BRUTE_IMPACT_PRESET_COUNT] = [
    BruteImpactPreset {
        name: "Brute Factory",
        category: "Analog",
        vals: [
            0.0, 48.0, 0.38, 0.65, 0.50, 0.65, 0.32, 0.22, 0.72, 2.35, 0.58, 0.45, 0.35, 12500.0,
            0.50, 0.80,
        ],
    },
    BruteImpactPreset {
        name: "Industrial Impact",
        category: "Industrial",
        vals: [
            -2.0, 44.0, 0.52, 0.90, 0.75, 0.82, 0.45, 0.28, 0.95, 3.14, 0.84, 0.82, 0.82, 8200.0,
            0.45, 0.76,
        ],
    },
    BruteImpactPreset {
        name: "Acid FM Kit",
        category: "Electro",
        vals: [
            2.0, 54.0, 0.30, 0.50, 0.35, 0.55, 0.24, 0.16, 0.55, 4.75, 0.92, 0.70, 0.45, 14500.0,
            0.65, 0.80,
        ],
    },
    BruteImpactPreset {
        name: "Clean Analog Punch",
        category: "House",
        vals: [
            0.0, 46.0, 0.42, 0.45, 0.42, 0.48, 0.35, 0.20, 0.65, 1.50, 0.30, 0.20, 0.10, 16000.0,
            0.55, 0.82,
        ],
    },
];

/// 10-instrument analog drum machine with Color & Brute Factor (`"org.symp.drumfruit"`).
#[derive(Clone)]
pub struct SympBruteImpact10Engine {
    sr: f32,
    params: [f32; BRUTE_IMPACT_PARAM_COUNT],
    smooth: [Smoother; BRUTE_IMPACT_PARAM_COUNT],
    voices: [TanzVoice; BRUTE_IMPACT_VOICES],
    metal: MetalBank6,
    rng: DetRng,
    bus_l: CytomicSvf,
    bus_r: CytomicSvf,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
}

impl SympBruteImpact10Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; BRUTE_IMPACT_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 6.0, sr); BRUTE_IMPACT_PARAM_COUNT];
        for i in 0..BRUTE_IMPACT_PARAM_COUNT {
            params[i] = BRUTE_IMPACT_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 6.0, sr);
        }
        let mut eng = Self {
            sr,
            params,
            smooth,
            voices: [TanzVoice::new(); BRUTE_IMPACT_VOICES],
            metal: MetalBank6::new(),
            rng: DetRng::new(0xB407_E10A_0002_0001),
            bus_l: CytomicSvf::new(),
            bus_r: CytomicSvf::new(),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
        };
        eng.load_preset(0);
        eng
    }

    fn map_note(note: u8) -> (usize, f32) {
        let inst = match note {
            35 | 36 => 0,                     // Kick
            38 => 1,                          // Snare 1
            40 => 2,                          // Snare 2
            48 | 50 => 3,                     // TomHi
            41 | 43 | 45 | 47 => 4,           // TomLo
            49 | 51 | 52 | 55 | 57 | 59 => 5, // Cymbal
            56 => 6,                          // Cowbell
            42 | 44 => 7,                     // CH
            46 => 8,                          // OH
            37 | 39 | 53 | 54 => 9,           // FM Drum
            _ => (note as usize) % BRUTE_IMPACT_VOICES,
        };
        let pm = if (35..=59).contains(&note) {
            1.0
        } else {
            semitones_ratio((note as f32 - 48.0).clamp(-12.0, 12.0) * 0.25)
        };
        (inst, pm)
    }

    fn trigger(&mut self, note: u8, vel: f32) {
        let (inst, pm) = Self::map_note(note);
        if inst == 7 {
            self.voices[8].amp_env *= 0.06;
        }
        let v = &mut self.voices[inst];
        v.active = true;
        v.vel = vel.clamp(0.05, 1.0);
        v.amp_env = 1.0;
        v.pitch_env = 1.0;
        v.noise_env = 1.0;
        v.pitch_mul = pm;
        v.osc1.reset(0.0);
        v.osc2.reset(0.2);
        v.svf.clear();
    }
}

impl SympInstrument for SympBruteImpact10Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.drumfruit"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Fruit Impact-10"
    }
    fn category(&self) -> &'static str {
        "Drums"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &BRUTE_IMPACT_PARAM_SPECS
    }
    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < BRUTE_IMPACT_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }
    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < BRUTE_IMPACT_PARAM_COUNT {
            let v = BRUTE_IMPACT_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }
    fn preset_count(&self) -> usize {
        BRUTE_IMPACT_PRESET_COUNT
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(BRUTE_IMPACT_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: BRUTE_IMPACT_PRESETS[idx].name,
            category: BRUTE_IMPACT_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        let idx = index.min(BRUTE_IMPACT_PRESET_COUNT - 1);
        let vals = BRUTE_IMPACT_PRESETS[idx].vals;
        for i in 0..BRUTE_IMPACT_PARAM_COUNT {
            let v = BRUTE_IMPACT_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(6.0, self.sr);
        }
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }
    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.metal.reset();
        self.bus_l.clear();
        self.bus_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        for i in 0..BRUTE_IMPACT_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;
        let pans: [f32; BRUTE_IMPACT_VOICES] =
            [0.0, -0.1, 0.1, 0.35, -0.35, 0.38, -0.22, -0.28, -0.32, 0.25];

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                if let SympEventKind::NoteOn { note, velocity } = events[ev_idx].kind {
                    self.trigger(note, velocity);
                }
                ev_idx += 1;
            }

            let m_tune = semitones_ratio(self.smooth[0].next());
            let kick_hz = self.smooth[1].next();
            let kick_dec = self.smooth[2].next();
            let kick_imp = self.smooth[3].next();
            let s1_tone = self.smooth[4].next();
            let s2_snap = self.smooth[5].next();
            let tom_dec = self.smooth[6].next();
            let hat_dec = self.smooth[7].next();
            let cym_dec = self.smooth[8].next();
            let fm_ratio = self.smooth[9].next();
            let fm_amt = self.smooth[10].next();
            let color = self.smooth[11].next();
            let brute = self.smooth[12].next();
            let bus_cut = self.smooth[13].next();
            let width = self.smooth[14].next();
            let gain = self.smooth[15].next();

            let noise = self.rng.next_bipolar();
            let metal = self
                .metal
                .next(320.0 * m_tune * (1.0 + color * 0.25), self.sr);

            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;

            for i in 0..BRUTE_IMPACT_VOICES {
                let v = &mut self.voices[i];
                if !v.active {
                    continue;
                }
                let pm = v.pitch_mul * m_tune;
                let sig = match i {
                    0 => {
                        // Kick with Impact transient + Color wavefold
                        v.amp_env *= exp_decay_coeff(kick_dec, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.020, self.sr);
                        let f = kick_hz * pm * (1.0 + (2.5 + kick_imp * 3.0) * v.pitch_env);
                        let sine = v.osc1.next_sine(f, self.sr);
                        let folded = (sine * (1.0 + color * 1.8)).sin();
                        let click = noise * v.pitch_env * kick_imp * 0.35;
                        (folded + click) * v.amp_env * 1.15
                    }
                    1 => {
                        // Snare 1
                        v.amp_env *= exp_decay_coeff(0.19, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.014, self.sr);
                        v.noise_env *= exp_decay_coeff(0.15 + color * 0.12, self.sr);
                        let f = 190.0 * pm * (1.0 + 0.9 * v.pitch_env);
                        let body = v.osc1.next_tri(f, self.sr);
                        let nz = v.svf.process(
                            noise,
                            1800.0 + s1_tone * 3200.0,
                            0.9,
                            SvfMode::Bp12,
                            self.sr,
                        );
                        body * v.amp_env * 0.7 + nz * v.noise_env * (0.4 + s1_tone * 0.8)
                    }
                    2 => {
                        // Snare 2 (metallic + clap snap)
                        v.amp_env *= exp_decay_coeff(0.14, self.sr);
                        v.noise_env *= exp_decay_coeff(0.18, self.sr);
                        let body = v.osc1.next_sine(230.0 * pm, self.sr) + 0.4 * metal;
                        let nz = v.svf.process(
                            noise,
                            2600.0 + s2_snap * 2600.0,
                            1.2,
                            SvfMode::Bp12,
                            self.sr,
                        );
                        body * v.amp_env * 0.55 + nz * v.noise_env * (0.4 + s2_snap * 0.9)
                    }
                    3 | 4 => {
                        // TomHi / TomLo
                        let base = if i == 3 { 175.0 } else { 96.0 };
                        v.amp_env *= exp_decay_coeff(tom_dec, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.025, self.sr);
                        let f = base * pm * (1.0 + (1.1 + color * 0.8) * v.pitch_env);
                        v.osc1.next_sine(f, self.sr) * v.amp_env
                    }
                    5 => {
                        // Cymbal
                        v.amp_env *= exp_decay_coeff(cym_dec, self.sr);
                        v.svf.process(
                            metal + noise * 0.25,
                            3600.0 + color * 3500.0,
                            0.9,
                            SvfMode::Hp12,
                            self.sr,
                        ) * v.amp_env
                            * 0.75
                    }
                    6 => {
                        // Cowbell
                        v.amp_env *= exp_decay_coeff(0.17, self.sr);
                        let a = v.osc1.next_pulse(545.0 * pm, self.sr, 0.5);
                        let b = v.osc2.next_pulse(812.0 * pm, self.sr, 0.5);
                        v.svf.process(
                            (a + b) * 0.5,
                            1050.0 + color * 600.0,
                            1.8,
                            SvfMode::Bp12,
                            self.sr,
                        ) * v.amp_env
                            * 1.2
                    }
                    7 | 8 => {
                        // CH / OH
                        let d = if i == 7 {
                            (hat_dec * 0.22).clamp(0.015, 0.14)
                        } else {
                            hat_dec.max(0.08)
                        };
                        v.amp_env *= exp_decay_coeff(d, self.sr);
                        v.svf.process(
                            metal + noise * 0.2,
                            6200.0 + color * 2500.0,
                            0.85,
                            SvfMode::Hp12,
                            self.sr,
                        ) * v.amp_env
                            * 0.72
                    }
                    _ => {
                        // FM Drum
                        v.amp_env *= exp_decay_coeff(0.28, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.035, self.sr);
                        let mod_f = 160.0 * pm * fm_ratio;
                        let mod_s = v.osc2.next_sine(mod_f, self.sr) * fm_amt * 4.5 * v.amp_env;
                        let car_f = 160.0 * pm * (1.0 + 0.8 * v.pitch_env + mod_s);
                        v.osc1.next_sine(car_f.max(20.0), self.sr) * v.amp_env
                    }
                };

                if v.amp_env < 1e-4 {
                    v.active = false;
                }
                let (pl, pr) = pan_gains(pans[i] * width);
                let out = sig * v.vel;
                sum_l += out * pl;
                sum_r += out * pr;
            }

            // Brute Factor wavefolder + ADAA tanh
            let bf = 1.0 + brute * 5.5;
            let fl = self
                .sat_l
                .process(sum_l * bf + (sum_l * brute * 2.0).sin() * 0.25);
            let fr = self
                .sat_r
                .process(sum_r * bf + (sum_r * brute * 2.0).sin() * 0.25);
            let bl = self
                .bus_l
                .process(fl, bus_cut, 0.75, SvfMode::Lp12, self.sr)
                * gain
                * 0.85;
            let br = self
                .bus_r
                .process(fr, bus_cut, 0.75, SvfMode::Lp12, self.sr)
                * gain
                * 0.85;
            out_l[s] = soft_limit(self.dc_l.process(bl));
            out_r[s] = soft_limit(self.dc_r.process(br));
        }
    }
}

// ============================================================================
// 3. SympHexDrums10Engine ("org.symp.hexenkessel", "SYMP Kessel-10")
// ============================================================================

pub const HEX_DRUMS_PARAM_COUNT: usize = 16;
pub const HEX_DRUMS_PRESET_COUNT: usize = 4;
const HEX_DRUMS_VOICES: usize = 10;

static HEX_DRUMS_PARAM_SPECS: [ParamSpec; HEX_DRUMS_PARAM_COUNT] = [
    ParamSpec::new(0, "Master Tune", "Global", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(1, "BD1 Decay", "BD1", 0.06, 1.8, 0.48, "s", false),
    ParamSpec::new(2, "BD1 Fold", "BD1", 0.0, 1.0, 0.40, "", false),
    ParamSpec::new(3, "BD2 Decay", "BD2", 0.06, 1.5, 0.36, "s", false),
    ParamSpec::new(4, "Snare Grit", "Snare", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(5, "Clap Decay", "Clap", 0.05, 0.8, 0.24, "s", false),
    ParamSpec::new(6, "Hat Decay", "Hats", 0.02, 0.8, 0.22, "s", false),
    ParamSpec::new(7, "Cymbal Decay", "Cymbals", 0.15, 2.5, 0.90, "s", false),
    ParamSpec::new(8, "FM Ratio", "FM Perc", 0.5, 8.0, 3.14, "", false),
    ParamSpec::new(9, "FM Index", "FM Perc", 0.0, 1.0, 0.62, "", false),
    ParamSpec::new(10, "Comp Threshold", "Comp", 0.0, 0.9, 0.45, "", false),
    ParamSpec::new(11, "Comp Amount", "Comp", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(12, "Bus Drive", "Bus", 0.0, 1.0, 0.42, "", false),
    ParamSpec::new(13, "Bus Tone", "Bus", 400.0, 18000.0, 13000.0, "Hz", false),
    ParamSpec::new(14, "Stereo Width", "Out", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(15, "Master Gain", "Out", 0.0, 1.0, 0.80, "", false),
];

#[derive(Clone, Copy)]
struct HexDrumsPreset {
    name: &'static str,
    category: &'static str,
    vals: [f32; HEX_DRUMS_PARAM_COUNT],
}

static HEX_DRUMS_PRESETS: [HexDrumsPreset; HEX_DRUMS_PRESET_COUNT] = [
    HexDrumsPreset {
        name: "Hex Industrial",
        category: "Industrial",
        vals: [
            0.0, 0.48, 0.40, 0.36, 0.55, 0.24, 0.22, 0.90, 3.14, 0.62, 0.45, 0.55, 0.42, 13000.0,
            0.55, 0.80,
        ],
    },
    HexDrumsPreset {
        name: "Mutant Techno",
        category: "Techno",
        vals: [
            -1.5, 0.62, 0.72, 0.45, 0.68, 0.18, 0.18, 0.75, 2.50, 0.78, 0.60, 0.75, 0.64, 10500.0,
            0.45, 0.78,
        ],
    },
    HexDrumsPreset {
        name: "Warehouse Slam",
        category: "Hard",
        vals: [
            -2.5, 0.75, 0.85, 0.55, 0.82, 0.32, 0.28, 1.20, 4.20, 0.85, 0.70, 0.85, 0.80, 9200.0,
            0.40, 0.75,
        ],
    },
    HexDrumsPreset {
        name: "FM Percussive",
        category: "Electro",
        vals: [
            2.0, 0.34, 0.25, 0.28, 0.40, 0.16, 0.14, 0.60, 5.50, 0.92, 0.35, 0.40, 0.25, 16000.0,
            0.72, 0.82,
        ],
    },
];

/// 10-voice industrial analog drum machine with bus compressor & drive (`"org.symp.hexenkessel"`).
#[derive(Clone)]
pub struct SympHexDrums10Engine {
    sr: f32,
    params: [f32; HEX_DRUMS_PARAM_COUNT],
    smooth: [Smoother; HEX_DRUMS_PARAM_COUNT],
    voices: [TanzVoice; HEX_DRUMS_VOICES],
    metal: MetalBank6,
    rng: DetRng,
    comp: BusCompressor,
    bus_l: CytomicSvf,
    bus_r: CytomicSvf,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
}

impl SympHexDrums10Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; HEX_DRUMS_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 6.0, sr); HEX_DRUMS_PARAM_COUNT];
        for i in 0..HEX_DRUMS_PARAM_COUNT {
            params[i] = HEX_DRUMS_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 6.0, sr);
        }
        let mut eng = Self {
            sr,
            params,
            smooth,
            voices: [TanzVoice::new(); HEX_DRUMS_VOICES],
            metal: MetalBank6::new(),
            rng: DetRng::new(0x4E4D_4001_0003_0001),
            comp: BusCompressor::new(),
            bus_l: CytomicSvf::new(),
            bus_r: CytomicSvf::new(),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
        };
        eng.load_preset(0);
        eng
    }

    fn map_note(note: u8) -> (usize, f32) {
        let inst = match note {
            35 => 0,                                         // Mutant BD1
            36 => 1,                                         // Mutant BD2
            38 | 40 => 2,                                    // Snare
            39 => 3,                                         // Clap
            37 => 4,                                         // Rim
            42 | 44 => 5,                                    // CH
            46 => 6,                                         // OH
            49 | 55 | 57 => 7,                               // Crash
            51 | 53 | 59 => 8,                               // Ride
            41 | 43 | 45 | 47 | 48 | 50 | 52 | 54 | 56 => 9, // FM Perc
            _ => (note as usize) % HEX_DRUMS_VOICES,
        };
        let pm = if (35..=59).contains(&note) && inst != 9 {
            1.0
        } else {
            semitones_ratio((note as f32 - 48.0).clamp(-12.0, 18.0) * 0.5)
        };
        (inst, pm)
    }

    fn trigger(&mut self, note: u8, vel: f32) {
        let (inst, pm) = Self::map_note(note);
        if inst == 5 {
            self.voices[6].amp_env *= 0.06;
        }
        let v = &mut self.voices[inst];
        v.active = true;
        v.vel = vel.clamp(0.05, 1.0);
        v.amp_env = 1.0;
        v.pitch_env = 1.0;
        v.noise_env = 1.0;
        v.clap_timer = 0.0;
        v.pitch_mul = pm;
        v.osc1.reset(0.0);
        v.osc2.reset(0.15);
        v.svf.clear();
    }
}

impl SympInstrument for SympHexDrums10Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.hexenkessel"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Kessel-10"
    }
    fn category(&self) -> &'static str {
        "Drums"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &HEX_DRUMS_PARAM_SPECS
    }
    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < HEX_DRUMS_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }
    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < HEX_DRUMS_PARAM_COUNT {
            let v = HEX_DRUMS_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }
    fn preset_count(&self) -> usize {
        HEX_DRUMS_PRESET_COUNT
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(HEX_DRUMS_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: HEX_DRUMS_PRESETS[idx].name,
            category: HEX_DRUMS_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        let idx = index.min(HEX_DRUMS_PRESET_COUNT - 1);
        let vals = HEX_DRUMS_PRESETS[idx].vals;
        for i in 0..HEX_DRUMS_PARAM_COUNT {
            let v = HEX_DRUMS_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(6.0, self.sr);
        }
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }
    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.metal.reset();
        self.comp.clear();
        self.bus_l.clear();
        self.bus_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        for i in 0..HEX_DRUMS_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;
        let pans: [f32; HEX_DRUMS_VOICES] = [
            0.0, 0.0, -0.06, -0.22, 0.25, -0.30, -0.35, 0.42, -0.40, 0.18,
        ];

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                if let SympEventKind::NoteOn { note, velocity } = events[ev_idx].kind {
                    self.trigger(note, velocity);
                }
                ev_idx += 1;
            }

            let m_tune = semitones_ratio(self.smooth[0].next());
            let bd1_dec = self.smooth[1].next();
            let bd1_fold = self.smooth[2].next();
            let bd2_dec = self.smooth[3].next();
            let sd_grit = self.smooth[4].next();
            let cp_dec = self.smooth[5].next();
            let hat_dec = self.smooth[6].next();
            let cym_dec = self.smooth[7].next();
            let fm_ratio = self.smooth[8].next();
            let fm_idx = self.smooth[9].next();
            let comp_thr = self.smooth[10].next();
            let comp_amt = self.smooth[11].next();
            let drive = self.smooth[12].next();
            let tone = self.smooth[13].next();
            let width = self.smooth[14].next();
            let gain = self.smooth[15].next();

            let noise = self.rng.next_bipolar();
            let metal = self.metal.next(340.0 * m_tune, self.sr);
            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;

            for i in 0..HEX_DRUMS_VOICES {
                let v = &mut self.voices[i];
                if !v.active {
                    continue;
                }
                let pm = v.pitch_mul * m_tune;
                let sig = match i {
                    0 => {
                        v.amp_env *= exp_decay_coeff(bd1_dec, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.022, self.sr);
                        let f = 45.0 * pm * (1.0 + 4.0 * v.pitch_env);
                        let s1 = v.osc1.next_sine(f, self.sr);
                        let folded = (s1 * (1.0 + bd1_fold * 2.5)).sin();
                        folded * v.amp_env * 1.15
                    }
                    1 => {
                        v.amp_env *= exp_decay_coeff(bd2_dec, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.016, self.sr);
                        let f = 52.0 * pm * (1.0 + 3.2 * v.pitch_env);
                        let raw =
                            v.osc1.next_tri(f, self.sr) + v.osc2.next_sine(f * 0.5, self.sr) * 0.6;
                        (raw * 1.6).tanh() * v.amp_env
                    }
                    2 => {
                        v.amp_env *= exp_decay_coeff(0.18, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.012, self.sr);
                        v.noise_env *= exp_decay_coeff(0.16 + sd_grit * 0.14, self.sr);
                        let body = v
                            .osc1
                            .next_sine(195.0 * pm * (1.0 + 0.9 * v.pitch_env), self.sr);
                        let nz = v.svf.process(
                            noise,
                            2200.0 + sd_grit * 2400.0,
                            1.0,
                            SvfMode::Bp12,
                            self.sr,
                        );
                        body * v.amp_env * 0.6 + nz * v.noise_env * (0.4 + sd_grit * 0.9)
                    }
                    3 => {
                        v.clap_timer += 1.0 / self.sr;
                        let burst = if v.clap_timer < 0.036 {
                            let ph = (v.clap_timer % 0.012) / 0.012;
                            (1.0 - ph).powf(2.0)
                        } else {
                            v.amp_env *= exp_decay_coeff(cp_dec, self.sr);
                            v.amp_env * 0.7
                        };
                        v.svf.process(noise, 1400.0, 1.6, SvfMode::Bp12, self.sr) * burst * 1.4
                    }
                    4 => {
                        v.amp_env *= exp_decay_coeff(0.030, self.sr);
                        let r = v.osc1.next_pulse(520.0 * pm, self.sr, 0.5)
                            + v.osc2.next_sine(1850.0 * pm, self.sr);
                        v.svf.process(r * 0.5, 1300.0, 1.5, SvfMode::Bp12, self.sr)
                            * v.amp_env
                            * 1.3
                    }
                    5 | 6 => {
                        let d = if i == 5 {
                            (hat_dec * 0.22).clamp(0.015, 0.14)
                        } else {
                            hat_dec.max(0.08)
                        };
                        v.amp_env *= exp_decay_coeff(d, self.sr);
                        v.svf
                            .process(metal + noise * 0.22, 6400.0, 0.85, SvfMode::Hp12, self.sr)
                            * v.amp_env
                            * 0.72
                    }
                    7 => {
                        v.amp_env *= exp_decay_coeff(cym_dec, self.sr);
                        v.svf.process(
                            metal * 0.7 + noise * 0.45,
                            3400.0,
                            0.8,
                            SvfMode::Hp12,
                            self.sr,
                        ) * v.amp_env
                            * 0.72
                    }
                    8 => {
                        v.amp_env *= exp_decay_coeff(cym_dec * 0.85, self.sr);
                        let bell = v.osc1.next_sine(840.0 * pm, self.sr) * 0.35;
                        let wash =
                            v.svf
                                .process(metal + noise * 0.2, 4800.0, 1.1, SvfMode::Hp12, self.sr);
                        (bell + wash * 0.65) * v.amp_env
                    }
                    _ => {
                        v.amp_env *= exp_decay_coeff(0.24, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.025, self.sr);
                        let mf = 150.0 * pm * fm_ratio;
                        let m = v.osc2.next_sine(mf, self.sr) * fm_idx * 4.2 * v.amp_env;
                        let cf = 150.0 * pm * (1.0 + 0.7 * v.pitch_env + m);
                        v.osc1.next_sine(cf.max(20.0), self.sr) * v.amp_env
                    }
                };

                if v.amp_env < 1e-4 && (i != 3 || v.clap_timer > 0.12) {
                    v.active = false;
                }
                let (pl, pr) = pan_gains(pans[i] * width);
                let out = sig * v.vel;
                sum_l += out * pl;
                sum_r += out * pr;
            }

            let (cl, cr) = self.comp.process(sum_l, sum_r, comp_thr, comp_amt, self.sr);
            let drv = 1.0 + drive * 4.5;
            let dl = self.sat_l.process(cl * drv);
            let dr = self.sat_r.process(cr * drv);
            let bl = self.bus_l.process(dl, tone, 0.75, SvfMode::Lp12, self.sr) * gain * 0.85;
            let br = self.bus_r.process(dr, tone, 0.75, SvfMode::Lp12, self.sr) * gain * 0.85;
            out_l[s] = soft_limit(self.dc_l.process(bl));
            out_r[s] = soft_limit(self.dc_r.process(br));
        }
    }
}

// ============================================================================
// 4. SympPerkons4Engine ("org.symp.hd0815", "SYMP Thunder-4")
// ============================================================================

pub const PERKONS4_PARAM_COUNT: usize = 18;
pub const PERKONS4_PRESET_COUNT: usize = 4;
const PERKONS4_VOICES: usize = 4;

static PERKONS4_PARAM_SPECS: [ParamSpec; PERKONS4_PARAM_COUNT] = [
    ParamSpec::new(0, "V1 Algo", "Voice 1", 0.0, 2.0, 0.0, "", true),
    ParamSpec::new(1, "V1 Tune", "Voice 1", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(2, "V1 Decay", "Voice 1", 0.04, 2.0, 0.45, "s", false),
    ParamSpec::new(3, "V2 Algo", "Voice 2", 0.0, 2.0, 1.0, "", true),
    ParamSpec::new(4, "V2 Tune", "Voice 2", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(5, "V2 Decay", "Voice 2", 0.04, 2.0, 0.32, "s", false),
    ParamSpec::new(6, "V3 Tune", "Voice 3", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(7, "V3 Decay", "Voice 3", 0.04, 2.0, 0.28, "s", false),
    ParamSpec::new(8, "V4 Tune", "Voice 4", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(9, "V4 Decay", "Voice 4", 0.04, 2.0, 0.22, "s", false),
    ParamSpec::new(
        10,
        "Filter Cutoff",
        "Filter",
        60.0,
        14000.0,
        4200.0,
        "Hz",
        false,
    ),
    ParamSpec::new(11, "Filter Res", "Filter", 0.0, 0.90, 0.32, "", false),
    ParamSpec::new(12, "Filter Mode", "Filter", 0.0, 2.0, 0.0, "", true),
    ParamSpec::new(13, "Drone Sustain", "Drone", 0.0, 1.0, 0.0, "", false),
    ParamSpec::new(14, "BBD Time", "BBD", 0.02, 0.65, 0.24, "s", false),
    ParamSpec::new(15, "BBD Feedback", "BBD", 0.0, 0.85, 0.35, "", false),
    ParamSpec::new(16, "Master Drive", "Bus", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(17, "Master Gain", "Out", 0.0, 1.0, 0.80, "", false),
];

#[derive(Clone, Copy)]
struct Perkons4Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; PERKONS4_PARAM_COUNT],
}

static PERKONS4_PRESETS: [Perkons4Preset; PERKONS4_PRESET_COUNT] = [
    Perkons4Preset {
        name: "Perkons Techno",
        category: "Techno",
        vals: [
            0.0, 0.0, 0.45, 1.0, 0.0, 0.32, 0.0, 0.28, 0.0, 0.22, 4200.0, 0.32, 0.0, 0.0, 0.24,
            0.35, 0.35, 0.80,
        ],
    },
    Perkons4Preset {
        name: "BBD Dub Chords",
        category: "Dub",
        vals: [
            0.0, -2.0, 0.60, 1.0, 3.0, 0.48, 7.0, 0.42, 12.0, 0.35, 2200.0, 0.55, 0.0, 0.0, 0.32,
            0.68, 0.28, 0.78,
        ],
    },
    Perkons4Preset {
        name: "Industrial Drone",
        category: "Drone",
        vals: [
            1.0, -4.0, 1.50, 2.0, 2.0, 1.20, -3.0, 1.10, 5.0, 0.90, 1800.0, 0.62, 1.0, 0.72, 0.42,
            0.58, 0.62, 0.75,
        ],
    },
    Perkons4Preset {
        name: "Analog Hybrid Kit",
        category: "Analog",
        vals: [
            0.0, 0.0, 0.38, 0.0, 2.0, 0.26, -1.0, 0.22, 0.0, 0.18, 8500.0, 0.22, 0.0, 0.0, 0.16,
            0.20, 0.25, 0.82,
        ],
    },
];

#[derive(Clone, Copy)]
struct PerkonsVoice {
    active: bool,
    vel: f32,
    base_hz: f32,
    amp_env: f32,
    pitch_env: f32,
    osc1: DrumOsc,
    osc2: DrumOsc,
    svf: CytomicSvf,
}

impl PerkonsVoice {
    const fn new() -> Self {
        Self {
            active: false,
            vel: 0.0,
            base_hz: 55.0,
            amp_env: 0.0,
            pitch_env: 0.0,
            osc1: DrumOsc::new(),
            osc2: DrumOsc::new(),
            svf: CytomicSvf::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.vel = 0.0;
        self.amp_env = 0.0;
        self.pitch_env = 0.0;
        self.osc1.reset(0.0);
        self.osc2.reset(0.0);
        self.svf.clear();
    }
}

/// 4-voice hybrid digital-osc/analog-filter drum & drone synth with BBD delay (`"org.symp.hd0815"`).
#[derive(Clone)]
pub struct SympPerkons4Engine {
    sr: f32,
    params: [f32; PERKONS4_PARAM_COUNT],
    smooth: [Smoother; PERKONS4_PARAM_COUNT],
    voices: [PerkonsVoice; PERKONS4_VOICES],
    metal: MetalBank6,
    rng: DetRng,
    bbd: Box<StereoDelay>,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
}

impl SympPerkons4Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; PERKONS4_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 6.0, sr); PERKONS4_PARAM_COUNT];
        for i in 0..PERKONS4_PARAM_COUNT {
            params[i] = PERKONS4_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 6.0, sr);
        }
        let mut eng = Self {
            sr,
            params,
            smooth,
            voices: [PerkonsVoice::new(); PERKONS4_VOICES],
            metal: MetalBank6::new(),
            rng: DetRng::new(0x0D08_1500_0004_0001),
            bbd: Box::new(StereoDelay::new(sr)),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
        };
        eng.load_preset(0);
        eng
    }

    fn trigger(&mut self, note: u8, vel: f32) {
        let (ch, base_hz) = match note {
            35 | 36 => (0, 50.0),
            38 | 40 => (1, 185.0),
            37 | 39 | 41 | 43 | 45 | 47 | 48 | 50 => (2, 140.0),
            42 | 44 | 46 | 49 | 51..=59 => (3, 360.0),
            _ => ((note as usize) % 4, midi_note_to_hz(f32::from(note))),
        };
        let v = &mut self.voices[ch];
        v.active = true;
        v.vel = vel.clamp(0.05, 1.0);
        v.base_hz = base_hz;
        v.amp_env = 1.0;
        v.pitch_env = 1.0;
        v.osc1.reset(0.0);
        v.osc2.reset(0.33);
        v.svf.clear();
    }
}

impl SympInstrument for SympPerkons4Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.hd0815"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Thunder-4"
    }
    fn category(&self) -> &'static str {
        "Drums"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &PERKONS4_PARAM_SPECS
    }
    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < PERKONS4_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }
    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < PERKONS4_PARAM_COUNT {
            let v = PERKONS4_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }
    fn preset_count(&self) -> usize {
        PERKONS4_PRESET_COUNT
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(PERKONS4_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: PERKONS4_PRESETS[idx].name,
            category: PERKONS4_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        let idx = index.min(PERKONS4_PRESET_COUNT - 1);
        let vals = PERKONS4_PRESETS[idx].vals;
        for i in 0..PERKONS4_PARAM_COUNT {
            let v = PERKONS4_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(6.0, self.sr);
        }
        self.bbd.set_sample_rate(self.sr);
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }
    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.metal.reset();
        self.bbd.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        for i in 0..PERKONS4_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;
        let pans: [f32; PERKONS4_VOICES] = [0.0, -0.25, 0.25, -0.35];

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                if let SympEventKind::NoteOn { note, velocity } = events[ev_idx].kind {
                    self.trigger(note, velocity);
                }
                ev_idx += 1;
            }

            let v1_algo = self.params[0].round() as u8;
            let v1_tune = semitones_ratio(self.smooth[1].next());
            let v1_dec = self.smooth[2].next();
            let v2_algo = self.params[3].round() as u8;
            let v2_tune = semitones_ratio(self.smooth[4].next());
            let v2_dec = self.smooth[5].next();
            let v3_tune = semitones_ratio(self.smooth[6].next());
            let v3_dec = self.smooth[7].next();
            let v4_tune = semitones_ratio(self.smooth[8].next());
            let v4_dec = self.smooth[9].next();
            let cutoff = self.smooth[10].next();
            let res = self.smooth[11].next();
            let f_mode = match self.params[12].round() as u8 {
                1 => SvfMode::Bp12,
                2 => SvfMode::Hp12,
                _ => SvfMode::Lp12,
            };
            let drone = self.smooth[13].next();
            let bbd_t = self.smooth[14].next();
            let bbd_fb = self.smooth[15].next();
            let drive = self.smooth[16].next();
            let gain = self.smooth[17].next();

            let noise = self.rng.next_bipolar();
            let metal = self.metal.next(320.0 * v4_tune, self.sr);

            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;

            for i in 0..PERKONS4_VOICES {
                let v = &mut self.voices[i];
                if !v.active {
                    continue;
                }
                let (tune, dec, algo) = match i {
                    0 => (v1_tune, v1_dec, v1_algo),
                    1 => (v2_tune, v2_dec, v2_algo),
                    2 => (v3_tune, v3_dec, 1),
                    _ => (v4_tune, v4_dec, 2),
                };

                v.amp_env *= exp_decay_coeff(dec, self.sr);
                v.pitch_env *= exp_decay_coeff(0.024, self.sr);
                let env = v.amp_env.max(drone * 0.45);
                let f = v.base_hz * tune * (1.0 + if i == 0 { 2.8 } else { 1.1 } * v.pitch_env);

                let raw = match algo {
                    0 => {
                        let o1 = v.osc1.next_sine(f, self.sr);
                        let o2 = v.osc2.next_saw(f * 1.007, self.sr) * 0.35;
                        o1 + o2
                    }
                    1 => {
                        let m = v.osc2.next_sine(f * 2.14, self.sr) * 2.2 * env;
                        let c = v.osc1.next_sine((f * (1.0 + m)).max(20.0), self.sr);
                        c * 0.75 + noise * 0.30 * v.amp_env
                    }
                    _ => {
                        let r = v.osc1.next_pulse(f, self.sr, 0.4) * metal;
                        r * 0.65 + noise * 0.35 * v.amp_env
                    }
                };

                let filt = v.svf.process(
                    raw,
                    (cutoff * (0.4 + 0.8 * env)).clamp(40.0, 16000.0),
                    0.7 + res * 4.5,
                    f_mode,
                    self.sr,
                );
                if env < 1e-4 {
                    v.active = false;
                }
                let (pl, pr) = pan_gains(pans[i]);
                let out = filt * env * v.vel;
                sum_l += out * pl;
                sum_r += out * pr;
            }

            let (dl, dr) = self.bbd.process(sum_l, sum_r, bbd_t, bbd_fb, 3400.0);
            let mix_l = sum_l + dl * 0.42;
            let mix_r = sum_r + dr * 0.42;
            let drv = 1.0 + drive * 4.0;
            let wl = self.sat_l.process(mix_l * drv) * gain * 0.85;
            let wr = self.sat_r.process(mix_r * drv) * gain * 0.85;
            out_l[s] = soft_limit(self.dc_l.process(wl));
            out_r[s] = soft_limit(self.dc_r.process(wr));
        }
    }
}

// ============================================================================
// 5. SympEdgePerc2Engine ("org.symp.dampf", "SYMP Steam Edge")
// ============================================================================

pub const EDGE_PERC2_PARAM_COUNT: usize = 18;
pub const EDGE_PERC2_PRESET_COUNT: usize = 4;

static EDGE_PERC2_PARAM_SPECS: [ParamSpec; EDGE_PERC2_PARAM_COUNT] = [
    ParamSpec::new(0, "VCO1 Pitch", "Osc", -24.0, 24.0, 0.0, "st", false),
    ParamSpec::new(1, "VCO2 Pitch", "Osc", -24.0, 24.0, 7.0, "st", false),
    ParamSpec::new(2, "VCO Mix", "Osc", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(3, "FM Amount", "Osc", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(4, "Pitch Env Amt", "Env", -36.0, 36.0, 18.0, "st", false),
    ParamSpec::new(5, "Pitch Env Decay", "Env", 0.005, 0.50, 0.035, "s", false),
    ParamSpec::new(6, "Noise Level", "Noise", 0.0, 1.0, 0.20, "", false),
    ParamSpec::new(7, "Noise Color", "Noise", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(8, "Filter Mode", "Filter", 0.0, 1.0, 0.0, "", true),
    ParamSpec::new(9, "Cutoff", "Filter", 40.0, 16000.0, 2800.0, "Hz", false),
    ParamSpec::new(10, "Resonance", "Filter", 0.0, 0.94, 0.38, "", false),
    ParamSpec::new(11, "Filter Env Amt", "Filter", -1.0, 1.0, 0.60, "", false),
    ParamSpec::new(12, "Amp Decay", "Env", 0.02, 2.0, 0.34, "s", false),
    ParamSpec::new(13, "Soft Clip Drive", "Out", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(14, "Seq Enable", "Seq", 0.0, 1.0, 0.0, "", true),
    ParamSpec::new(15, "Seq Rate", "Seq", 1.0, 24.0, 8.0, "Hz", false),
    ParamSpec::new(16, "Seq Depth", "Seq", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(17, "Master Gain", "Out", 0.0, 1.0, 0.80, "", false),
];

#[derive(Clone, Copy)]
struct EdgePerc2Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; EDGE_PERC2_PARAM_COUNT],
}

static EDGE_PERC2_PRESETS: [EdgePerc2Preset; EDGE_PERC2_PRESET_COUNT] = [
    EdgePerc2Preset {
        name: "Edge Kick",
        category: "Kick",
        vals: [
            -12.0, -5.0, 0.35, 0.25, 24.0, 0.028, 0.12, 0.40, 0.0, 1200.0, 0.42, 0.72, 0.36, 0.42,
            0.0, 8.0, 0.50, 0.82,
        ],
    },
    EdgePerc2Preset {
        name: "Modular Zap",
        category: "Perc",
        vals: [
            0.0, 12.0, 0.50, 0.72, 32.0, 0.045, 0.15, 0.20, 0.0, 4800.0, 0.68, 0.80, 0.24, 0.35,
            0.0, 10.0, 0.60, 0.78,
        ],
    },
    EdgePerc2Preset {
        name: "Acid Perc Seq",
        category: "Sequence",
        vals: [
            -7.0, 5.0, 0.48, 0.45, 14.0, 0.032, 0.18, 0.35, 0.0, 1800.0, 0.78, 0.65, 0.22, 0.55,
            1.0, 10.0, 0.85, 0.78,
        ],
    },
    EdgePerc2Preset {
        name: "Pink Noise Snare",
        category: "Snare",
        vals: [
            2.0, 9.0, 0.40, 0.55, 12.0, 0.018, 0.82, 0.75, 1.0, 1600.0, 0.32, 0.45, 0.26, 0.48,
            0.0, 8.0, 0.40, 0.80,
        ],
    },
];

/// 2-VCO semi-modular percussion synth with 24dB Ladder LP/HP & 8-step sequencer (`"org.symp.dampf"`).
#[derive(Clone)]
pub struct SympEdgePerc2Engine {
    sr: f32,
    params: [f32; EDGE_PERC2_PARAM_COUNT],
    smooth: [Smoother; EDGE_PERC2_PARAM_COUNT],
    active: bool,
    note_hz: f32,
    vel: f32,
    amp_env: f32,
    pitch_env: f32,
    vco1: DrumOsc,
    vco2: DrumOsc,
    pink_state: [f32; 3],
    ladder: Ladder24,
    rng: DetRng,
    seq_phase: f32,
    seq_step: usize,
    sat: Adaa1Tanh,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
}

impl SympEdgePerc2Engine {
    const SEQ_PITCHES: [f32; 8] = [0.0, 7.0, -5.0, 12.0, 3.0, -2.0, 10.0, 5.0];
    const SEQ_VELS: [f32; 8] = [1.0, 0.65, 0.85, 0.55, 0.95, 0.60, 0.80, 0.70];

    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; EDGE_PERC2_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 6.0, sr); EDGE_PERC2_PARAM_COUNT];
        for i in 0..EDGE_PERC2_PARAM_COUNT {
            params[i] = EDGE_PERC2_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 6.0, sr);
        }
        let mut eng = Self {
            sr,
            params,
            smooth,
            active: false,
            note_hz: 110.0,
            vel: 0.8,
            amp_env: 0.0,
            pitch_env: 0.0,
            vco1: DrumOsc::new(),
            vco2: DrumOsc::new(),
            pink_state: [0.0; 3],
            ladder: Ladder24::new(),
            rng: DetRng::new(0xDA3F_0005_0001_0001),
            seq_phase: 0.0,
            seq_step: 0,
            sat: Adaa1Tanh::new(),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
        };
        eng.load_preset(0);
        eng
    }

    fn trigger(&mut self, hz: f32, vel: f32) {
        self.active = true;
        self.note_hz = hz.clamp(24.0, 4000.0);
        self.vel = vel.clamp(0.05, 1.0);
        self.amp_env = 1.0;
        self.pitch_env = 1.0;
        self.vco1.reset(0.0);
        self.vco2.reset(0.25);
        self.ladder.clear();
    }
}

impl SympInstrument for SympEdgePerc2Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.dampf"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Steam Edge"
    }
    fn category(&self) -> &'static str {
        "Drums"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &EDGE_PERC2_PARAM_SPECS
    }
    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < EDGE_PERC2_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }
    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < EDGE_PERC2_PARAM_COUNT {
            let v = EDGE_PERC2_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }
    fn preset_count(&self) -> usize {
        EDGE_PERC2_PRESET_COUNT
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(EDGE_PERC2_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: EDGE_PERC2_PRESETS[idx].name,
            category: EDGE_PERC2_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        let idx = index.min(EDGE_PERC2_PRESET_COUNT - 1);
        let vals = EDGE_PERC2_PRESETS[idx].vals;
        for i in 0..EDGE_PERC2_PARAM_COUNT {
            let v = EDGE_PERC2_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(6.0, self.sr);
        }
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }
    fn reset(&mut self) {
        self.active = false;
        self.amp_env = 0.0;
        self.pitch_env = 0.0;
        self.vco1.reset(0.0);
        self.vco2.reset(0.0);
        self.pink_state = [0.0; 3];
        self.ladder.clear();
        self.seq_phase = 0.0;
        self.seq_step = 0;
        self.sat.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        for i in 0..EDGE_PERC2_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                if let SympEventKind::NoteOn { note, velocity } = events[ev_idx].kind {
                    let hz = if (35..=40).contains(&note) {
                        75.0
                    } else {
                        midi_note_to_hz(f32::from(note))
                    };
                    self.trigger(hz, velocity);
                }
                ev_idx += 1;
            }

            let p1 = self.smooth[0].next();
            let p2 = self.smooth[1].next();
            let mix = self.smooth[2].next();
            let fm_amt = self.smooth[3].next();
            let p_env_amt = self.smooth[4].next();
            let p_env_dec = self.smooth[5].next();
            let nz_lvl = self.smooth[6].next();
            let nz_col = self.smooth[7].next();
            let hp_mode = self.params[8] >= 0.5;
            let cutoff = self.smooth[9].next();
            let res = self.smooth[10].next();
            let f_env_amt = self.smooth[11].next();
            let amp_dec = self.smooth[12].next();
            let drive = self.smooth[13].next();
            let seq_on = self.params[14] >= 0.5;
            let seq_rate = self.smooth[15].next();
            let seq_depth = self.smooth[16].next();
            let gain = self.smooth[17].next();

            if seq_on {
                self.seq_phase += seq_rate / self.sr;
                if self.seq_phase >= 1.0 {
                    self.seq_phase -= 1.0;
                    self.seq_step = (self.seq_step + 1) & 7;
                    let step_semi = Self::SEQ_PITCHES[self.seq_step] * seq_depth;
                    let step_vel = Self::SEQ_VELS[self.seq_step];
                    self.trigger(110.0 * semitones_ratio(step_semi), step_vel);
                }
            }

            if !self.active {
                out_l[s] = 0.0;
                out_r[s] = 0.0;
                continue;
            }

            self.amp_env *= exp_decay_coeff(amp_dec, self.sr);
            self.pitch_env *= exp_decay_coeff(p_env_dec, self.sr);

            let env_ratio = semitones_ratio(p_env_amt * self.pitch_env);
            let f2 = (self.note_hz * semitones_ratio(p2) * env_ratio).clamp(20.0, 14000.0);
            let o2 = self.vco2.next_tri(f2, self.sr);

            let f1 = (self.note_hz * semitones_ratio(p1) * env_ratio * (1.0 + o2 * fm_amt * 2.5))
                .clamp(20.0, 14000.0);
            let o1 = self.vco1.next_saw(f1, self.sr);

            let white = self.rng.next_bipolar();
            self.pink_state[0] = 0.997 * self.pink_state[0] + white * 0.029;
            self.pink_state[1] = 0.985 * self.pink_state[1] + white * 0.032;
            self.pink_state[2] = 0.950 * self.pink_state[2] + white * 0.048;
            let pink =
                (self.pink_state[0] + self.pink_state[1] + self.pink_state[2] + white * 0.18)
                    .clamp(-1.5, 1.5);
            let nz = white * (1.0 - nz_col) + pink * nz_col;

            let osc_sum = o1 * (1.0 - mix) + o2 * mix + nz * nz_lvl;
            let fc = (cutoff * (1.0 + f_env_amt * 3.0 * self.amp_env)).clamp(35.0, 16000.0);
            let filtered = self.ladder.process(osc_sum, fc, res, hp_mode, self.sr);
            let clipped =
                self.sat.process(filtered * (1.0 + drive * 4.5)) * self.amp_env * self.vel * gain;

            if self.amp_env < 1e-4 {
                self.active = false;
            }

            let y_l = soft_limit(self.dc_l.process(clipped));
            let y_r = soft_limit(self.dc_r.process(clipped));
            out_l[s] = y_l;
            out_r[s] = y_r;
        }
    }
}

// ============================================================================
// 6. SympPulsar4Engine ("org.symp.pilsner23", "SYMP Chaos Coil-4")
// ============================================================================

pub const PULSAR4_PARAM_COUNT: usize = 16;
pub const PULSAR4_PRESET_COUNT: usize = 4;
const PULSAR4_VOICES: usize = 4;

static PULSAR4_PARAM_SPECS: [ParamSpec; PULSAR4_PARAM_COUNT] = [
    ParamSpec::new(0, "Master Tune", "Global", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(1, "BD Decay", "BD", 0.08, 2.0, 0.55, "s", false),
    ParamSpec::new(2, "Bass Pitch", "Bass", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(3, "Bass Decay", "Bass", 0.05, 1.5, 0.38, "s", false),
    ParamSpec::new(4, "Snare Tone", "Snare", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(5, "Snare Decay", "Snare", 0.05, 1.0, 0.25, "s", false),
    ParamSpec::new(6, "Hat Decay", "Hat", 0.02, 0.8, 0.20, "s", false),
    ParamSpec::new(7, "Chaos Rate", "Chaos", 0.2, 30.0, 4.5, "Hz", false),
    ParamSpec::new(8, "Chaos Depth", "Chaos", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(
        9,
        "Filter Cutoff",
        "Filter",
        80.0,
        14000.0,
        6200.0,
        "Hz",
        false,
    ),
    ParamSpec::new(10, "Filter Res", "Filter", 0.0, 0.85, 0.28, "", false),
    ParamSpec::new(11, "Delay Time", "FX", 0.03, 0.65, 0.28, "s", false),
    ParamSpec::new(12, "Delay Mix", "FX", 0.0, 1.0, 0.25, "", false),
    ParamSpec::new(13, "Reverb Mix", "FX", 0.0, 1.0, 0.22, "", false),
    ParamSpec::new(14, "Distortion", "Bus", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(15, "Master Gain", "Out", 0.0, 1.0, 0.80, "", false),
];

#[derive(Clone, Copy)]
struct Pulsar4Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; PULSAR4_PARAM_COUNT],
}

static PULSAR4_PRESETS: [Pulsar4Preset; PULSAR4_PRESET_COUNT] = [
    Pulsar4Preset {
        name: "Organismic Pulse",
        category: "Experimental",
        vals: [
            0.0, 0.55, 0.0, 0.38, 0.55, 0.25, 0.20, 4.5, 0.35, 6200.0, 0.28, 0.28, 0.25, 0.22,
            0.30, 0.80,
        ],
    },
    Pulsar4Preset {
        name: "Chaos Dub",
        category: "Dub",
        vals: [
            -2.0, 0.72, -3.0, 0.50, 0.40, 0.35, 0.28, 2.2, 0.52, 2400.0, 0.45, 0.38, 0.52, 0.48,
            0.42, 0.78,
        ],
    },
    Pulsar4Preset {
        name: "Swamp Techno",
        category: "Techno",
        vals: [
            -1.0, 0.48, 2.0, 0.30, 0.75, 0.20, 0.16, 12.0, 0.68, 4800.0, 0.35, 0.18, 0.20, 0.18,
            0.65, 0.78,
        ],
    },
    Pulsar4Preset {
        name: "Subterranean Kit",
        category: "Ambient",
        vals: [
            -4.0, 1.15, -5.0, 0.75, 0.30, 0.42, 0.35, 0.8, 0.20, 1800.0, 0.22, 0.45, 0.35, 0.58,
            0.22, 0.80,
        ],
    },
];

/// 4-channel organismic drum machine with chaotic modulation, delay, reverb & distortion (`"org.symp.pilsner23"`).
#[derive(Clone)]
pub struct SympPulsar4Engine {
    sr: f32,
    params: [f32; PULSAR4_PARAM_COUNT],
    smooth: [Smoother; PULSAR4_PARAM_COUNT],
    voices: [PerkonsVoice; PULSAR4_VOICES],
    metal: MetalBank6,
    rng: DetRng,
    chaos_x: f32,
    chaos_phase: f32,
    delay: Box<StereoDelay>,
    reverb: Box<PlateReverb>,
    bus_l: CytomicSvf,
    bus_r: CytomicSvf,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
}

impl SympPulsar4Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; PULSAR4_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 6.0, sr); PULSAR4_PARAM_COUNT];
        for i in 0..PULSAR4_PARAM_COUNT {
            params[i] = PULSAR4_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 6.0, sr);
        }
        let mut eng = Self {
            sr,
            params,
            smooth,
            voices: [PerkonsVoice::new(); PULSAR4_VOICES],
            metal: MetalBank6::new(),
            rng: DetRng::new(0x0123_4567_0006_0001),
            chaos_x: 0.37,
            chaos_phase: 0.0,
            delay: Box::new(StereoDelay::new(sr)),
            reverb: Box::new(PlateReverb::new(sr)),
            bus_l: CytomicSvf::new(),
            bus_r: CytomicSvf::new(),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
        };
        eng.load_preset(0);
        eng
    }

    fn trigger(&mut self, note: u8, vel: f32) {
        let (ch, base_hz) = match note {
            35 | 36 => (0, 46.0),
            37 | 41 | 43 | 45 | 47 | 48 | 50 => (1, 110.0),
            38 | 39 | 40 => (2, 190.0),
            42 | 44 | 46 | 49 | 51..=59 => (3, 350.0),
            _ => ((note as usize) % 4, midi_note_to_hz(f32::from(note))),
        };
        let v = &mut self.voices[ch];
        v.active = true;
        v.vel = vel.clamp(0.05, 1.0);
        v.base_hz = base_hz;
        v.amp_env = 1.0;
        v.pitch_env = 1.0;
        v.osc1.reset(0.0);
        v.osc2.reset(0.2);
        v.svf.clear();
    }
}

impl SympInstrument for SympPulsar4Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.pilsner23"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Chaos Coil-4"
    }
    fn category(&self) -> &'static str {
        "Drums"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &PULSAR4_PARAM_SPECS
    }
    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < PULSAR4_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }
    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < PULSAR4_PARAM_COUNT {
            let v = PULSAR4_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }
    fn preset_count(&self) -> usize {
        PULSAR4_PRESET_COUNT
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(PULSAR4_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: PULSAR4_PRESETS[idx].name,
            category: PULSAR4_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        let idx = index.min(PULSAR4_PRESET_COUNT - 1);
        let vals = PULSAR4_PRESETS[idx].vals;
        for i in 0..PULSAR4_PARAM_COUNT {
            let v = PULSAR4_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(6.0, self.sr);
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
        self.metal.reset();
        self.chaos_x = 0.37;
        self.chaos_phase = 0.0;
        self.delay.clear();
        self.reverb.clear();
        self.bus_l.clear();
        self.bus_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        for i in 0..PULSAR4_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;
        let pans: [f32; PULSAR4_VOICES] = [0.0, 0.25, -0.20, 0.35];

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                if let SympEventKind::NoteOn { note, velocity } = events[ev_idx].kind {
                    self.trigger(note, velocity);
                }
                ev_idx += 1;
            }

            let m_tune = semitones_ratio(self.smooth[0].next());
            let bd_dec = self.smooth[1].next();
            let bass_tune = semitones_ratio(self.smooth[2].next());
            let bass_dec = self.smooth[3].next();
            let sd_tone = self.smooth[4].next();
            let sd_dec = self.smooth[5].next();
            let hat_dec = self.smooth[6].next();
            let ch_rate = self.smooth[7].next();
            let ch_depth = self.smooth[8].next();
            let cutoff = self.smooth[9].next();
            let res = self.smooth[10].next();
            let dly_t = self.smooth[11].next();
            let dly_mix = self.smooth[12].next();
            let rev_mix = self.smooth[13].next();
            let dist = self.smooth[14].next();
            let gain = self.smooth[15].next();

            // Logistic map chaos modulator
            self.chaos_phase += ch_rate / self.sr;
            if self.chaos_phase >= 1.0 {
                self.chaos_phase -= 1.0;
                self.chaos_x = (3.92 * self.chaos_x * (1.0 - self.chaos_x)).clamp(0.02, 0.98);
            }
            let chaos = (self.chaos_x - 0.5) * 2.0 * ch_depth;

            let noise = self.rng.next_bipolar();
            let metal = self
                .metal
                .next(320.0 * m_tune * (1.0 + chaos * 0.25), self.sr);

            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;

            for i in 0..PULSAR4_VOICES {
                let v = &mut self.voices[i];
                if !v.active {
                    continue;
                }
                let sig = match i {
                    0 => {
                        v.amp_env *= exp_decay_coeff(bd_dec, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.022, self.sr);
                        let f = v.base_hz * m_tune * (1.0 + 3.2 * v.pitch_env + chaos * 0.15);
                        v.osc1.next_sine(f.max(20.0), self.sr) * v.amp_env * 1.15
                    }
                    1 => {
                        v.amp_env *= exp_decay_coeff(bass_dec, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.030, self.sr);
                        let f = v.base_hz
                            * m_tune
                            * bass_tune
                            * (1.0 + 0.8 * v.pitch_env + chaos * 0.35);
                        let m =
                            v.osc2.next_sine(f * (1.5 + chaos * 0.4), self.sr) * 2.2 * v.amp_env;
                        v.osc1.next_sine((f * (1.0 + m)).max(20.0), self.sr) * v.amp_env
                    }
                    2 => {
                        v.amp_env *= exp_decay_coeff(sd_dec, self.sr);
                        v.pitch_env *= exp_decay_coeff(0.015, self.sr);
                        let body = v
                            .osc1
                            .next_tri(v.base_hz * m_tune * (1.0 + v.pitch_env), self.sr);
                        let nz = v.svf.process(
                            noise,
                            1800.0 + sd_tone * 3000.0,
                            1.1,
                            SvfMode::Bp12,
                            self.sr,
                        );
                        (body * 0.55 + nz * (0.45 + sd_tone * 0.7)) * v.amp_env
                    }
                    _ => {
                        v.amp_env *= exp_decay_coeff(hat_dec, self.sr);
                        v.svf.process(
                            metal + noise * 0.3,
                            5200.0 + chaos * 1800.0,
                            0.9,
                            SvfMode::Hp12,
                            self.sr,
                        ) * v.amp_env
                            * 0.75
                    }
                };
                if v.amp_env < 1e-4 {
                    v.active = false;
                }
                let (pl, pr) = pan_gains(pans[i]);
                let out = sig * v.vel;
                sum_l += out * pl;
                sum_r += out * pr;
            }

            let fc = (cutoff * (1.0 + chaos * 0.4)).clamp(60.0, 16000.0);
            let fl = self
                .bus_l
                .process(sum_l, fc, 0.7 + res * 3.5, SvfMode::Lp12, self.sr);
            let fr = self
                .bus_r
                .process(sum_r, fc, 0.7 + res * 3.5, SvfMode::Lp12, self.sr);

            let drv = 1.0 + dist * 4.5;
            let dl_s = self.sat_l.process(fl * drv);
            let dr_s = self.sat_r.process(fr * drv);

            let (dly_l, dly_r) = self.delay.process(dl_s, dr_s, dly_t, 0.45, 4200.0);
            let wet_d_l = dl_s * (1.0 - dly_mix * 0.4) + dly_l * dly_mix;
            let wet_d_r = dr_s * (1.0 - dly_mix * 0.4) + dly_r * dly_mix;

            let (rev_l, rev_r) = self.reverb.process(wet_d_l, wet_d_r, 0.65, 0.42);
            let out_sample_l = (wet_d_l * (1.0 - rev_mix * 0.35) + rev_l * rev_mix) * gain * 0.85;
            let out_sample_r = (wet_d_r * (1.0 - rev_mix * 0.35) + rev_r * rev_mix) * gain * 0.85;

            out_l[s] = soft_limit(self.dc_l.process(out_sample_l));
            out_r[s] = soft_limit(self.dc_r.process(out_sample_r));
        }
    }
}

// ============================================================================
// 7. SympRhythm1000Engine ("org.symp.t000r", "SYMP Rhythm-1000")
// ============================================================================

pub const RHYTHM1000_PARAM_COUNT: usize = 16;
pub const RHYTHM1000_PRESET_COUNT: usize = 4;
const RHYTHM1000_VOICES: usize = 10;

static RHYTHM1000_PARAM_SPECS: [ParamSpec; RHYTHM1000_PARAM_COUNT] = [
    ParamSpec::new(0, "Master Tune", "Global", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(1, "Analog/FM Morph", "Engine", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(2, "FM Ratio", "Engine", 0.5, 8.0, 2.40, "", false),
    ParamSpec::new(3, "Kick Decay", "Decay", 0.05, 1.5, 0.40, "s", false),
    ParamSpec::new(4, "Snare Decay", "Decay", 0.05, 1.0, 0.22, "s", false),
    ParamSpec::new(5, "Tom Decay", "Decay", 0.05, 1.2, 0.32, "s", false),
    ParamSpec::new(6, "Hat Decay", "Decay", 0.02, 0.8, 0.22, "s", false),
    ParamSpec::new(7, "Perc Decay", "Decay", 0.05, 1.5, 0.45, "s", false),
    ParamSpec::new(8, "Pan Spread", "Space", 0.0, 1.0, 0.60, "", false),
    ParamSpec::new(9, "Filter Mode", "Filter", 0.0, 1.0, 0.0, "", true),
    ParamSpec::new(
        10,
        "Master Cutoff",
        "Filter",
        60.0,
        18000.0,
        12000.0,
        "Hz",
        false,
    ),
    ParamSpec::new(11, "Master Res", "Filter", 0.0, 0.85, 0.20, "", false),
    ParamSpec::new(12, "Saturation", "Bus", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(13, "Sub Punch", "Bus", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(14, "Stereo Width", "Out", 0.0, 1.0, 0.65, "", false),
    ParamSpec::new(15, "Master Gain", "Out", 0.0, 1.0, 0.80, "", false),
];

#[derive(Clone, Copy)]
struct Rhythm1000Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; RHYTHM1000_PARAM_COUNT],
}

static RHYTHM1000_PRESETS: [Rhythm1000Preset; RHYTHM1000_PRESET_COUNT] = [
    Rhythm1000Preset {
        name: "Rhythm 1000 Analog",
        category: "Analog",
        vals: [
            0.0, 0.15, 2.00, 0.40, 0.22, 0.32, 0.22, 0.45, 0.60, 0.0, 14000.0, 0.20, 0.30, 0.50,
            0.65, 0.80,
        ],
    },
    Rhythm1000Preset {
        name: "FM Morph Kit",
        category: "FM",
        vals: [
            1.0, 0.85, 3.75, 0.34, 0.28, 0.26, 0.18, 0.55, 0.75, 0.0, 12000.0, 0.28, 0.38, 0.40,
            0.75, 0.80,
        ],
    },
    Rhythm1000Preset {
        name: "Minimal Berlin",
        category: "Techno",
        vals: [
            -2.0, 0.45, 1.618, 0.48, 0.16, 0.24, 0.14, 0.30, 0.50, 0.0, 9500.0, 0.32, 0.42, 0.65,
            0.55, 0.82,
        ],
    },
    Rhythm1000Preset {
        name: "Saturated Electro",
        category: "Electro",
        vals: [
            0.5, 0.60, 4.50, 0.36, 0.24, 0.28, 0.20, 0.50, 0.80, 0.0, 11000.0, 0.25, 0.68, 0.55,
            0.70, 0.78,
        ],
    },
];

/// 10-channel dual-circuit (analog + FM) rhythm machine (`"org.symp.t000r"`).
#[derive(Clone)]
pub struct SympRhythm1000Engine {
    sr: f32,
    params: [f32; RHYTHM1000_PARAM_COUNT],
    smooth: [Smoother; RHYTHM1000_PARAM_COUNT],
    voices: [TanzVoice; RHYTHM1000_VOICES],
    metal: MetalBank6,
    rng: DetRng,
    bus_l: CytomicSvf,
    bus_r: CytomicSvf,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
}

impl SympRhythm1000Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; RHYTHM1000_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 6.0, sr); RHYTHM1000_PARAM_COUNT];
        for i in 0..RHYTHM1000_PARAM_COUNT {
            params[i] = RHYTHM1000_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 6.0, sr);
        }
        let mut eng = Self {
            sr,
            params,
            smooth,
            voices: [TanzVoice::new(); RHYTHM1000_VOICES],
            metal: MetalBank6::new(),
            rng: DetRng::new(0x7000_2000_0007_0001),
            bus_l: CytomicSvf::new(),
            bus_r: CytomicSvf::new(),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
        };
        eng.load_preset(0);
        eng
    }

    fn map_note(note: u8) -> (usize, f32) {
        let inst = match note {
            35 | 36 => 0,      // Kick
            38 | 40 => 1,      // Snare
            39 => 2,           // Clap
            37 => 3,           // Rim
            41 | 43 => 4,      // Low Tom
            45 | 47 => 5,      // Mid Tom
            48 | 50 => 6,      // Hi Tom
            42 | 44 => 7,      // CH
            46 => 8,           // OH
            49 | 51..=59 => 9, // Cymbal / Perc
            _ => (note as usize) % RHYTHM1000_VOICES,
        };
        let pm = if (35..=59).contains(&note) {
            1.0
        } else {
            semitones_ratio((note as f32 - 48.0).clamp(-12.0, 12.0) * 0.25)
        };
        (inst, pm)
    }

    fn trigger(&mut self, note: u8, vel: f32) {
        let (inst, pm) = Self::map_note(note);
        if inst == 7 {
            self.voices[8].amp_env *= 0.06;
        }
        let v = &mut self.voices[inst];
        v.active = true;
        v.vel = vel.clamp(0.05, 1.0);
        v.amp_env = 1.0;
        v.pitch_env = 1.0;
        v.noise_env = 1.0;
        v.clap_timer = 0.0;
        v.pitch_mul = pm;
        v.osc1.reset(0.0);
        v.osc2.reset(0.25);
        v.svf.clear();
    }
}

impl SympInstrument for SympRhythm1000Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.t000r"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Rhythm-1000"
    }
    fn category(&self) -> &'static str {
        "Drums"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &RHYTHM1000_PARAM_SPECS
    }
    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < RHYTHM1000_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }
    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < RHYTHM1000_PARAM_COUNT {
            let v = RHYTHM1000_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }
    fn preset_count(&self) -> usize {
        RHYTHM1000_PRESET_COUNT
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(RHYTHM1000_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: RHYTHM1000_PRESETS[idx].name,
            category: RHYTHM1000_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        let idx = index.min(RHYTHM1000_PRESET_COUNT - 1);
        let vals = RHYTHM1000_PRESETS[idx].vals;
        for i in 0..RHYTHM1000_PARAM_COUNT {
            let v = RHYTHM1000_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(6.0, self.sr);
        }
        self.dc_l.set_sample_rate(self.sr, 16.0);
        self.dc_r.set_sample_rate(self.sr, 16.0);
    }
    fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.metal.reset();
        self.bus_l.clear();
        self.bus_r.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        for i in 0..RHYTHM1000_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;
        let pans: [f32; RHYTHM1000_VOICES] = [
            0.0, -0.08, -0.25, 0.25, -0.42, 0.0, 0.42, -0.32, -0.36, 0.36,
        ];

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                if let SympEventKind::NoteOn { note, velocity } = events[ev_idx].kind {
                    self.trigger(note, velocity);
                }
                ev_idx += 1;
            }

            let m_tune = semitones_ratio(self.smooth[0].next());
            let morph = self.smooth[1].next();
            let fm_ratio = self.smooth[2].next();
            let k_dec = self.smooth[3].next();
            let s_dec = self.smooth[4].next();
            let t_dec = self.smooth[5].next();
            let h_dec = self.smooth[6].next();
            let p_dec = self.smooth[7].next();
            let spread = self.smooth[8].next();
            let f_mode = if self.params[9] >= 0.5 {
                SvfMode::Hp12
            } else {
                SvfMode::Lp12
            };
            let cutoff = self.smooth[10].next();
            let res = self.smooth[11].next();
            let sat = self.smooth[12].next();
            let sub_p = self.smooth[13].next();
            let width = self.smooth[14].next();
            let gain = self.smooth[15].next();

            let noise = self.rng.next_bipolar();
            let metal = self.metal.next(325.0 * m_tune, self.sr);
            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;

            for i in 0..RHYTHM1000_VOICES {
                let v = &mut self.voices[i];
                if !v.active {
                    continue;
                }
                let pm = v.pitch_mul * m_tune;
                let (base_f, dec) = match i {
                    0 => (46.0, k_dec),
                    1 => (185.0, s_dec),
                    2 => (240.0, 0.18),
                    3 => (520.0, 0.035),
                    4 => (90.0, t_dec),
                    5 => (135.0, t_dec),
                    6 => (190.0, t_dec),
                    7 => (440.0, (h_dec * 0.22).clamp(0.015, 0.14)),
                    8 => (440.0, h_dec.max(0.08)),
                    _ => (360.0, p_dec),
                };

                v.amp_env *= exp_decay_coeff(dec, self.sr);
                v.pitch_env *= exp_decay_coeff(0.020, self.sr);

                let f = base_f
                    * pm
                    * (1.0 + if i == 0 { 2.5 + sub_p * 1.5 } else { 0.9 } * v.pitch_env);
                // Analog circuit
                let analog = match i {
                    0 => v.osc1.next_sine(f, self.sr) * (1.0 + sub_p * 0.35),
                    1 => {
                        v.osc1.next_sine(f, self.sr) * 0.6
                            + v.svf.process(noise, 2400.0, 1.0, SvfMode::Bp12, self.sr) * 0.8
                    }
                    2 => v.svf.process(noise, 1400.0, 1.6, SvfMode::Bp12, self.sr) * 1.3,
                    3 => {
                        v.svf.process(
                            v.osc1.next_pulse(f, self.sr, 0.5),
                            1300.0,
                            1.5,
                            SvfMode::Bp12,
                            self.sr,
                        ) * 1.2
                    }
                    4 | 5 | 6 => v.osc1.next_sine(f, self.sr),
                    7 | 8 => {
                        v.svf
                            .process(metal + noise * 0.2, 6400.0, 0.85, SvfMode::Hp12, self.sr)
                            * 0.75
                    }
                    _ => {
                        v.svf
                            .process(metal + noise * 0.3, 3400.0, 0.85, SvfMode::Hp12, self.sr)
                            * 0.75
                    }
                };
                // FM circuit
                let fm_mod = v.osc2.next_sine(f * fm_ratio, self.sr) * 2.8 * v.amp_env;
                let fm = v.osc1.next_sine((f * (1.0 + fm_mod)).max(20.0), self.sr);

                let sig = (analog * (1.0 - morph) + fm * morph) * v.amp_env;
                if v.amp_env < 1e-4 {
                    v.active = false;
                }
                let (pl, pr) = pan_gains(pans[i] * spread * width);
                let out = sig * v.vel;
                sum_l += out * pl;
                sum_r += out * pr;
            }

            let fl = self
                .bus_l
                .process(sum_l, cutoff, 0.7 + res * 3.5, f_mode, self.sr);
            let fr = self
                .bus_r
                .process(sum_r, cutoff, 0.7 + res * 3.5, f_mode, self.sr);
            let drv = 1.0 + sat * 4.0;
            let wl = self.sat_l.process(fl * drv) * gain * 0.85;
            let wr = self.sat_r.process(fr * drv) * gain * 0.85;
            out_l[s] = soft_limit(self.dc_l.process(wl));
            out_r[s] = soft_limit(self.dc_r.process(wr));
        }
    }
}

// ============================================================================
// 8. SympRytm12Engine ("org.symp.herzrasen", "SYMP Heartbeat-12")
// ============================================================================

pub const RYTM12_PARAM_COUNT: usize = 18;
pub const RYTM12_PRESET_COUNT: usize = 4;
const RYTM12_TRACKS: usize = 12;
const RYTM12_VOICES: usize = 8;

static RYTM12_PARAM_SPECS: [ParamSpec; RYTM12_PARAM_COUNT] = [
    ParamSpec::new(0, "Master Tune", "Global", -12.0, 12.0, 0.0, "st", false),
    ParamSpec::new(1, "Analog/Digital", "Engine", 0.0, 1.0, 0.35, "", false),
    ParamSpec::new(2, "BD Decay", "Decay", 0.06, 1.8, 0.45, "s", false),
    ParamSpec::new(3, "SD Decay", "Decay", 0.05, 1.0, 0.24, "s", false),
    ParamSpec::new(4, "Tom Decay", "Decay", 0.05, 1.2, 0.34, "s", false),
    ParamSpec::new(5, "Hat Decay", "Decay", 0.02, 0.8, 0.22, "s", false),
    ParamSpec::new(6, "Filter Mode", "Filter", 0.0, 2.0, 0.0, "", true),
    ParamSpec::new(
        7,
        "Filter Cutoff",
        "Filter",
        60.0,
        16000.0,
        9500.0,
        "Hz",
        false,
    ),
    ParamSpec::new(8, "Filter Res", "Filter", 0.0, 0.90, 0.24, "", false),
    ParamSpec::new(9, "Track Drive", "Drive", 0.0, 1.0, 0.32, "", false),
    ParamSpec::new(10, "Comp Threshold", "Comp", 0.0, 0.9, 0.42, "", false),
    ParamSpec::new(11, "Comp Amount", "Comp", 0.0, 1.0, 0.50, "", false),
    ParamSpec::new(12, "Delay Time", "FX", 0.04, 0.60, 0.26, "s", false),
    ParamSpec::new(13, "Delay Feedback", "FX", 0.0, 0.80, 0.38, "", false),
    ParamSpec::new(14, "Delay Mix", "FX", 0.0, 1.0, 0.22, "", false),
    ParamSpec::new(15, "Reverb Mix", "FX", 0.0, 1.0, 0.20, "", false),
    ParamSpec::new(16, "Stereo Width", "Out", 0.0, 1.0, 0.60, "", false),
    ParamSpec::new(17, "Master Gain", "Out", 0.0, 1.0, 0.80, "", false),
];

#[derive(Clone, Copy)]
struct Rytm12Preset {
    name: &'static str,
    category: &'static str,
    vals: [f32; RYTM12_PARAM_COUNT],
}

static RYTM12_PRESETS: [Rytm12Preset; RYTM12_PRESET_COUNT] = [
    Rytm12Preset {
        name: "Rytm Berlin",
        category: "Techno",
        vals: [
            0.0, 0.35, 0.45, 0.24, 0.34, 0.22, 0.0, 9500.0, 0.24, 0.32, 0.42, 0.50, 0.26, 0.38,
            0.22, 0.20, 0.60, 0.80,
        ],
    },
    Rytm12Preset {
        name: "Hybrid Punch",
        category: "House",
        vals: [
            -1.0, 0.50, 0.52, 0.20, 0.30, 0.18, 0.0, 13000.0, 0.20, 0.25, 0.55, 0.65, 0.18, 0.25,
            0.15, 0.16, 0.65, 0.82,
        ],
    },
    Rytm12Preset {
        name: "Dub Techno 12",
        category: "Dub",
        vals: [
            -2.0, 0.40, 0.68, 0.32, 0.48, 0.28, 0.0, 3200.0, 0.42, 0.38, 0.38, 0.45, 0.34, 0.65,
            0.48, 0.46, 0.72, 0.78,
        ],
    },
    Rytm12Preset {
        name: "Overdriven Kit",
        category: "Industrial",
        vals: [
            -3.0, 0.65, 0.60, 0.28, 0.42, 0.26, 0.0, 8200.0, 0.35, 0.78, 0.65, 0.78, 0.22, 0.30,
            0.18, 0.14, 0.50, 0.76,
        ],
    },
];

#[derive(Clone, Copy)]
struct RytmVoice {
    active: bool,
    track: u8,
    age: u64,
    vel: f32,
    amp_env: f32,
    pitch_env: f32,
    pitch_mul: f32,
    osc1: DrumOsc,
    osc2: DrumOsc,
    svf: CytomicSvf,
}

impl RytmVoice {
    const fn new() -> Self {
        Self {
            active: false,
            track: 0,
            age: 0,
            vel: 0.0,
            amp_env: 0.0,
            pitch_env: 0.0,
            pitch_mul: 1.0,
            osc1: DrumOsc::new(),
            osc2: DrumOsc::new(),
            svf: CytomicSvf::new(),
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.vel = 0.0;
        self.amp_env = 0.0;
        self.pitch_env = 0.0;
        self.osc1.reset(0.0);
        self.osc2.reset(0.0);
        self.svf.clear();
    }
}

/// 12-track / 8-voice analog+digital hybrid drum computer (`"org.symp.herzrasen"`).
#[derive(Clone)]
pub struct SympRytm12Engine {
    sr: f32,
    params: [f32; RYTM12_PARAM_COUNT],
    smooth: [Smoother; RYTM12_PARAM_COUNT],
    voices: [RytmVoice; RYTM12_VOICES],
    age_counter: u64,
    metal: MetalBank6,
    rng: DetRng,
    comp: BusCompressor,
    delay: Box<StereoDelay>,
    reverb: Box<PlateReverb>,
    sat_l: Adaa1Tanh,
    sat_r: Adaa1Tanh,
    dc_l: SrDcBlocker,
    dc_r: SrDcBlocker,
}

impl SympRytm12Engine {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut params = [0.0; RYTM12_PARAM_COUNT];
        let mut smooth = [Smoother::new(0.0, 6.0, sr); RYTM12_PARAM_COUNT];
        for i in 0..RYTM12_PARAM_COUNT {
            params[i] = RYTM12_PARAM_SPECS[i].default;
            smooth[i] = Smoother::new(params[i], 6.0, sr);
        }
        let mut eng = Self {
            sr,
            params,
            smooth,
            voices: [RytmVoice::new(); RYTM12_VOICES],
            age_counter: 0,
            metal: MetalBank6::new(),
            rng: DetRng::new(0x4E72_4A5E_0008_0001),
            comp: BusCompressor::new(),
            delay: Box::new(StereoDelay::new(sr)),
            reverb: Box::new(PlateReverb::new(sr)),
            sat_l: Adaa1Tanh::new(),
            sat_r: Adaa1Tanh::new(),
            dc_l: SrDcBlocker::new(sr, 16.0),
            dc_r: SrDcBlocker::new(sr, 16.0),
        };
        eng.load_preset(0);
        eng
    }

    fn map_note(note: u8) -> (usize, f32) {
        let track = match note {
            35 | 36 => 0,                      // BD
            38 | 40 => 1,                      // SD
            37 => 2,                           // RS
            39 => 3,                           // CP
            41 => 4,                           // BT
            43 | 45 => 5,                      // LT
            47 | 48 => 6,                      // MT
            50 => 7,                           // HT
            42 | 44 => 8,                      // CH
            46 => 9,                           // OH
            49 | 51 | 52 | 55 | 57 | 59 => 10, // CY
            53 | 54 | 56 => 11,                // CB
            _ => (note as usize) % RYTM12_TRACKS,
        };
        let pm = if (35..=59).contains(&note) {
            1.0
        } else {
            semitones_ratio((note as f32 - 48.0).clamp(-12.0, 12.0) * 0.25)
        };
        (track, pm)
    }

    fn trigger(&mut self, note: u8, vel: f32) {
        let (track, pm) = Self::map_note(note);
        // CH (8) chokes OH (9)
        if track == 8 {
            for v in &mut self.voices {
                if v.active && v.track == 9 {
                    v.amp_env *= 0.06;
                }
            }
        }
        // Voice allocation: reuse same track voice, else inactive slot, else oldest
        let mut slot = None;
        for (i, v) in self.voices.iter().enumerate() {
            if v.active && v.track as usize == track {
                slot = Some(i);
                break;
            }
        }
        if slot.is_none() {
            for (i, v) in self.voices.iter().enumerate() {
                if !v.active {
                    slot = Some(i);
                    break;
                }
            }
        }
        let idx = slot.unwrap_or_else(|| {
            let mut oldest = 0;
            let mut min_age = u64::MAX;
            for (i, v) in self.voices.iter().enumerate() {
                if v.age < min_age {
                    min_age = v.age;
                    oldest = i;
                }
            }
            oldest
        });

        self.age_counter = self.age_counter.wrapping_add(1);
        let v = &mut self.voices[idx];
        v.active = true;
        v.track = track as u8;
        v.age = self.age_counter;
        v.vel = vel.clamp(0.05, 1.0);
        v.amp_env = 1.0;
        v.pitch_env = 1.0;
        v.pitch_mul = pm;
        v.osc1.reset(0.0);
        v.osc2.reset(0.25);
        v.svf.clear();
    }
}

impl SympInstrument for SympRytm12Engine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.herzrasen"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Heartbeat-12"
    }
    fn category(&self) -> &'static str {
        "Drums"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &RYTM12_PARAM_SPECS
    }
    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < RYTM12_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }
    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < RYTM12_PARAM_COUNT {
            let v = RYTM12_PARAM_SPECS[idx].clamp(value);
            self.params[idx] = v;
            self.smooth[idx].set_target(v);
        }
    }
    fn preset_count(&self) -> usize {
        RYTM12_PRESET_COUNT
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(RYTM12_PRESET_COUNT - 1);
        PresetMeta {
            index: idx,
            name: RYTM12_PRESETS[idx].name,
            category: RYTM12_PRESETS[idx].category,
            author: "Project SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        let idx = index.min(RYTM12_PRESET_COUNT - 1);
        let vals = RYTM12_PRESETS[idx].vals;
        for i in 0..RYTM12_PARAM_COUNT {
            let v = RYTM12_PARAM_SPECS[i].clamp(vals[i]);
            self.params[i] = v;
            self.smooth[i].reset(v);
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        for s in &mut self.smooth {
            s.set_time_ms(6.0, self.sr);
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
        self.metal.reset();
        self.comp.clear();
        self.delay.clear();
        self.reverb.clear();
        self.sat_l.clear();
        self.sat_r.clear();
        self.dc_l.clear();
        self.dc_r.clear();
        for i in 0..RYTM12_PARAM_COUNT {
            self.smooth[i].reset(self.params[i]);
        }
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;
        let pans: [f32; RYTM12_TRACKS] = [
            0.0, -0.08, 0.25, -0.22, -0.12, -0.35, 0.10, 0.38, -0.28, -0.32, 0.40, 0.22,
        ];

        for s in 0..n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= s {
                if let SympEventKind::NoteOn { note, velocity } = events[ev_idx].kind {
                    self.trigger(note, velocity);
                }
                ev_idx += 1;
            }

            let m_tune = semitones_ratio(self.smooth[0].next());
            let digi = self.smooth[1].next();
            let bd_dec = self.smooth[2].next();
            let sd_dec = self.smooth[3].next();
            let tom_dec = self.smooth[4].next();
            let hat_dec = self.smooth[5].next();
            let f_mode = match self.params[6].round() as u8 {
                1 => SvfMode::Bp12,
                2 => SvfMode::Hp12,
                _ => SvfMode::Lp12,
            };
            let cutoff = self.smooth[7].next();
            let res = self.smooth[8].next();
            let drv_amt = self.smooth[9].next();
            let comp_thr = self.smooth[10].next();
            let comp_amt = self.smooth[11].next();
            let dly_t = self.smooth[12].next();
            let dly_fb = self.smooth[13].next();
            let dly_mix = self.smooth[14].next();
            let rev_mix = self.smooth[15].next();
            let width = self.smooth[16].next();
            let gain = self.smooth[17].next();

            let noise = self.rng.next_bipolar();
            let metal = self.metal.next(320.0 * m_tune, self.sr);
            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;

            for v in &mut self.voices {
                if !v.active {
                    continue;
                }
                let trk = v.track as usize;
                let pm = v.pitch_mul * m_tune;
                let (base_f, dec) = match trk {
                    0 => (46.0, bd_dec),
                    1 => (185.0, sd_dec),
                    2 => (510.0, 0.032),
                    3 => (220.0, 0.18),
                    4 => (75.0, tom_dec * 1.1),
                    5 => (100.0, tom_dec),
                    6 => (145.0, tom_dec * 0.9),
                    7 => (200.0, tom_dec * 0.8),
                    8 => (420.0, (hat_dec * 0.22).clamp(0.015, 0.14)),
                    9 => (420.0, hat_dec.max(0.08)),
                    10 => (350.0, 0.65),
                    _ => (560.0, 0.16),
                };

                v.amp_env *= exp_decay_coeff(dec, self.sr);
                v.pitch_env *= exp_decay_coeff(0.020, self.sr);
                let f = base_f * pm * (1.0 + if trk == 0 { 3.2 } else { 0.9 } * v.pitch_env);

                let analog = match trk {
                    0 | 4 | 5 | 6 | 7 => v.osc1.next_sine(f, self.sr),
                    1 => v.osc1.next_sine(f, self.sr) * 0.55 + noise * 0.75,
                    2 => {
                        v.osc1.next_pulse(f, self.sr, 0.5) * 0.7
                            + v.osc2.next_sine(f * 3.1, self.sr) * 0.4
                    }
                    3 => noise * 1.1,
                    8 | 9 | 10 => metal + noise * 0.25,
                    _ => {
                        (v.osc1.next_pulse(f, self.sr, 0.5)
                            + v.osc2.next_pulse(f * 1.48, self.sr, 0.5))
                            * 0.5
                    }
                };
                // Digital transient/FM layer
                let fm = v.osc2.next_sine(f * 2.5, self.sr) * 2.2 * v.amp_env;
                let digital =
                    v.osc1.next_sine((f * (1.0 + fm)).max(20.0), self.sr) * 0.7 + noise * 0.25;
                let mix_sig = (analog * (1.0 - digi) + digital * digi) * v.amp_env;

                let driven = (mix_sig * (1.0 + drv_amt * 3.5)).tanh();
                let filt = v
                    .svf
                    .process(driven, cutoff, 0.7 + res * 3.8, f_mode, self.sr);

                if v.amp_env < 1e-4 {
                    v.active = false;
                }
                let (pl, pr) = pan_gains(pans[trk] * width);
                let out = filt * v.vel;
                sum_l += out * pl;
                sum_r += out * pr;
            }

            let (cl, cr) = self.comp.process(sum_l, sum_r, comp_thr, comp_amt, self.sr);
            let (dly_l, dly_r) = self.delay.process(cl, cr, dly_t, dly_fb, 4500.0);
            let wet_d_l = cl * (1.0 - dly_mix * 0.35) + dly_l * dly_mix;
            let wet_d_r = cr * (1.0 - dly_mix * 0.35) + dly_r * dly_mix;

            let (rev_l, rev_r) = self.reverb.process(wet_d_l, wet_d_r, 0.62, 0.45);
            let wl = self
                .sat_l
                .process(wet_d_l * (1.0 - rev_mix * 0.35) + rev_l * rev_mix)
                * gain
                * 0.85;
            let wr = self
                .sat_r
                .process(wet_d_r * (1.0 - rev_mix * 0.35) + rev_r * rev_mix)
                * gain
                * 0.85;

            out_l[s] = soft_limit(self.dc_l.process(wl));
            out_r[s] = soft_limit(self.dc_r.process(wr));
        }
    }
}
