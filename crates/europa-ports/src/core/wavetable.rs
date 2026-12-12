// SPDX-License-Identifier: GPL-3.0-or-later
//! Core wavetable modules: ports of VCV Fundamental `Wavetable.hpp`, `WTVCO` ("VCO2") and
//! `WTLFO` ("LFO2") 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV). WAV decoding follows dr_wav's
//! sample conversions (dr_wav: public domain / MIT-0, David Reid).

use alloc::vec;
use alloc::vec::Vec;

use crate::dsp::fft::RealFft;
use crate::dsp::minblep::MinBlepGenerator;
use crate::dsp::{crossfade, exp2_taylor5, simdmath, ClockDivider, SchmittTrigger, SchmittTriggerLane, Timer, FREQ_C4, FREQ_SEMITONE};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

/// Wave samples plus band-limited, upsampled copies per octave (Fundamental `Wavetable`).
#[derive(Clone, Debug, Default)]
pub struct Wavetable {
    /// All waves concatenated, `wave_count * wave_len`.
    pub samples: Vec<f32>,
    pub wave_len: usize,
    pub filename: alloc::string::String,
    /// Upsampling factor (0 = no band-limited tables).
    pub quality: usize,
    pub octaves: usize,
    interpolated: Vec<f32>,
}

impl Wavetable {
    #[inline]
    pub fn at(&self, wave: usize, i: usize) -> f32 {
        self.samples[self.wave_len * wave + i]
    }
    #[inline]
    fn interpolated_at(&self, octave: usize, wave: usize, i: usize) -> f32 {
        self.interpolated[self.samples.len() * self.quality * octave + self.wave_len * self.quality * wave + i]
    }
    pub fn wave_count(&self) -> usize {
        if self.wave_len == 0 {
            0
        } else {
            self.samples.len() / self.wave_len
        }
    }
    /// The default "Basic" table: sine, triangle, saw, square.
    pub fn reset(&mut self) {
        self.filename = "Basic.wav".into();
        self.wave_len = 1024;
        let n = self.wave_len;
        self.samples = vec![0.0; n * 4];
        let two_pi = 2.0 * core::f32::consts::PI;
        for i in 0..n {
            let p = i as f32 / n as f32;
            self.samples[i] = libm::sin((two_pi * p) as f64) as f32;
            self.samples[n + i] = if p < 0.25 { 4.0 * p } else if p < 0.75 { 2.0 - 4.0 * p } else { 4.0 * p - 4.0 };
            self.samples[2 * n + i] = if p < 0.5 { 2.0 * p } else { 2.0 * p - 2.0 };
            self.samples[3 * n + i] = if p < 0.5 { 1.0 } else { -1.0 };
        }
        self.interpolate();
    }
    pub fn set_quality(&mut self, q: usize) {
        if q != self.quality {
            self.quality = q;
            self.interpolate();
        }
    }
    pub fn set_wave_len(&mut self, n: usize) {
        if n != self.wave_len {
            self.wave_len = n;
            self.interpolate();
        }
    }
    fn interpolate(&mut self) {
        let (n, q) = (self.wave_len, self.quality);
        if q == 0 || n < 32 || n % 32 != 0 {
            return;
        }
        let count = self.wave_count();
        if count == 0 {
            return;
        }
        self.octaves = n.trailing_zeros() as usize - 1;
        self.interpolated = vec![0.0; self.octaves * self.samples.len() * q];
        let mut in_fft = RealFft::new(n);
        let mut out_fft = RealFft::new(n * q);
        let mut input = vec![0.0f32; n];
        let mut in_f = vec![0.0f32; n];
        let mut out_f = vec![0.0f32; n * q];
        for i in 0..count {
            for j in 0..n {
                input[j] = self.samples[n * i + j] / n as f32;
            }
            in_fft.rfft(&input, &mut in_f);
            for octave in 0..self.octaves {
                let bins = 1usize << octave;
                // upstream copies the canonical-order spectrum as-is (input Nyquist lands in
                // the output Nyquist slot); bins never exceed n / 2 here
                for j in 0..n / 2 {
                    let keep = j <= bins;
                    out_f[2 * j] = if keep { in_f[2 * j] } else { 0.0 };
                    out_f[2 * j + 1] = if keep { in_f[2 * j + 1] } else { 0.0 };
                }
                let off = self.samples.len() * q * octave + n * q * i;
                out_fft.irfft(&out_f, &mut self.interpolated[off..off + n * q]);
            }
        }
    }
    /// Load raw samples (all channels interleaved, as upstream).
    pub fn load_samples(&mut self, samples: Vec<f32>, wave_len: Option<usize>) {
        self.samples = samples;
        if let Some(w) = wave_len {
            self.wave_len = w;
        }
        self.interpolate();
    }
    /// Load a WAV file's bytes (PCM 8/16/24/32-bit or float). A power-of-two sample rate sets
    /// the wave length, as upstream. Returns false if the data is not usable.
    pub fn load_wav(&mut self, bytes: &[u8]) -> bool {
        match decode_wav(bytes) {
            Some((s, rate)) if !s.is_empty() && s.len() < (1 << 20) => {
                let wl = if rate & rate.wrapping_sub(1) == 0 { Some(rate as usize) } else { None };
                self.load_samples(s, wl);
                true
            }
            _ => false,
        }
    }
    #[cfg(feature = "std")]
    fn from_json(&mut self, j: &serde_json::Value) {
        if let Some(w) = j.get("waveLen").and_then(|v| v.as_u64()) {
            self.set_wave_len(w as usize);
        }
        if let Some(f) = j.get("filename").and_then(|v| v.as_str()) {
            self.filename = f.into();
        }
    }
    #[cfg(feature = "std")]
    fn to_json(&self) -> serde_json::Value {
        serde_json::json!({ "waveLen": self.wave_len, "filename": self.filename })
    }
}

/// Minimal RIFF/WAVE decoder: returns interleaved f32 samples and the sample rate.
pub fn decode_wav(b: &[u8]) -> Option<(Vec<f32>, u32)> {
    let u16le = |o: usize| b.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]]));
    let u32le = |o: usize| b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
    if b.get(0..4)? != b"RIFF" || b.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut fmt, mut bits, mut rate, mut data) = (0u16, 0u16, 0u32, None);
    let mut o = 12;
    while o + 8 <= b.len() {
        let id = &b[o..o + 4];
        let len = u32le(o + 4)? as usize;
        let body = o + 8;
        if id == b"fmt " {
            fmt = u16le(body)?;
            rate = u32le(body + 4)?;
            bits = u16le(body + 14)?;
            if fmt == 0xFFFE {
                fmt = u16le(body + 24)?; // WAVE_FORMAT_EXTENSIBLE sub-format
            }
        } else if id == b"data" {
            data = Some(&b[body..(body + len).min(b.len())]);
        }
        o = body + len + (len & 1);
    }
    let d = data?;
    let out: Vec<f32> = match (fmt, bits) {
        (1, 8) => d.iter().map(|&x| x as f32 * 0.007_843_137_5 - 1.0).collect(),
        (1, 16) => d.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 * 0.000_030_517_578).collect(),
        (1, 24) => d
            .chunks_exact(3)
            .map(|c| (((c[0] as u32) << 8 | (c[1] as u32) << 16 | (c[2] as u32) << 24) as i32 >> 8) as f64 / 8_388_608.0)
            .map(|x| x as f32)
            .collect(),
        (1, 32) => d.chunks_exact(4).map(|c| (i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64 / 2_147_483_648.0) as f32).collect(),
        (3, 32) => d.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect(),
        (3, 64) => d
            .chunks_exact(8)
            .map(|c| f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]) as f32)
            .collect(),
        _ => return None,
    };
    Some((out, rate))
}

// ---------------------------------------------------------------- WTVCO
pub static WTVCO_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.wtvco",
    name: "Core Wavetable VCO",
    family: "Core",
    description: "Band-limited wavetable oscillator with morphing position, FM and sync",
    tags: &["vco", "oscillator", "wavetable", "poly"],
    hp: 9,
    params: &[
        ParamSpec::knob("(removed mode)", 0.0, 1.0, 0.0),
        ParamSpec::switch("Sync", 0.0, 1.0, 0.0, &["Hard", "Soft"]),
        ParamSpec::knob("Frequency", -75.0, 75.0, 0.0).unit(" Hz", FREQ_SEMITONE, FREQ_C4, 0.0),
        ParamSpec::knob("Wavetable position", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Frequency modulation", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Wavetable position CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::switch("FM mode", 0.0, 1.0, 0.0, &["1V/octave", "Through-zero linear"]),
    ],
    inputs: &["Frequency modulation", "Sync", "Wavetable position", "1V/octave pitch"],
    outputs: &["Wavetable"],
    lights: 5,
    origin: Origin { model: "VCO2", ..FUNDAMENTAL },
};

pub struct WtVco {
    pub wavetable: Wavetable,
    phases: [f32; 16],
    pub last_pos: f32,
    sync_mb: Vec<MinBlepGenerator>,
    last_sync: [f32; 16],
    sync_dir: [f32; 16],
    light_div: ClockDivider,
}

impl Default for WtVco {
    fn default() -> Self {
        let first = MinBlepGenerator::new(16, 16);
        let imp = first.impulse();
        let mut sync_mb = vec![first];
        for _ in 1..16 {
            sync_mb.push(MinBlepGenerator::with_impulse(16, 16, imp.clone()));
        }
        let mut wavetable = Wavetable::default();
        wavetable.set_quality(8);
        wavetable.reset();
        WtVco {
            wavetable,
            phases: [0.0; 16],
            last_pos: 0.0,
            sync_mb,
            last_sync: [0.0; 16],
            sync_dir: [1.0; 16],
            light_div: ClockDivider::new(16),
        }
    }
}

impl WtVco {
    fn wave(&self, index: f32, pos: f32, octave: f32) -> f32 {
        let wt = &self.wavetable;
        let index_f = index - libm::truncf(index);
        let i0 = libm::truncf(index) as usize;
        let i1 = (i0 + 1) % (wt.wave_len * wt.quality);
        let pos_f = pos - libm::truncf(pos);
        let p0 = libm::truncf(pos) as usize;
        let p1 = p0 + 1;
        // Upstream `size_t(trunc(octave))`: negative or NaN wraps to a huge value on x86-64.
        let t = libm::truncf(octave);
        let o0 = if t >= 0.0 { (t as usize).min(wt.octaves - 1) } else { wt.octaves - 1 };
        let mut out = crossfade(wt.interpolated_at(o0, p0, i0), wt.interpolated_at(o0, p0, i1), index_f);
        if pos_f > 0.0 {
            let out1 = crossfade(wt.interpolated_at(o0, p1, i0), wt.interpolated_at(o0, p1, i1), index_f);
            out = crossfade(out, out1, pos_f);
        }
        out
    }
}

impl RackModule for WtVco {
    fn spec(&self) -> &'static ModuleSpec {
        &WTVCO_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.wavetable.reset();
        self.sync_dir = [1.0; 16];
    }
    fn params_from_json_prelude(&mut self, io: &mut ModuleIo) {
        io.params[5] = 1.0;
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let freq_p = io.params[2] / 12.0;
        let fm_p = io.params[4];
        let pos_p = io.params[3];
        let pos_cv = io.params[5];
        let soft = io.params[1] > 0.0;
        let linear = io.params[6] > 0.0;
        let sync_on = io.inputs[1].is_connected();
        let channels = io.inputs[3].channels().max(io.inputs[0].channels()).max(1);
        let wave_count = self.wavetable.wave_count();
        let log2_e = libm::logf(2.0);
        if self.wavetable.wave_len >= 2 && wave_count >= 1 && self.wavetable.octaves > 0 {
            let table_len = (self.wavetable.wave_len * self.wavetable.quality) as f32;
            for c in 0..channels {
                let mut pitch = freq_p + io.inputs[3].poly_voltage(c);
                let mut freq;
                if !linear {
                    pitch += io.inputs[0].poly_voltage(c) * fm_p;
                    freq = FREQ_C4 * exp2_taylor5(pitch);
                } else {
                    freq = FREQ_C4 * exp2_taylor5(pitch);
                    freq += FREQ_C4 * io.inputs[0].poly_voltage(c) * fm_p;
                }
                let nyq = args.sample_rate / 2.0;
                freq = if freq < nyq { freq } else { nyq };
                let octave = simdmath::log(args.sample_rate / 2.0 / freq) / log2_e;
                if !soft {
                    self.sync_dir[c] = 1.0;
                }
                let dp = freq * args.sample_time * self.sync_dir[c];
                let mut phase = self.phases[c] + dp;
                phase -= libm::floorf(phase);
                self.phases[c] = phase;
                let index = phase * table_len;
                let pos = (pos_p + io.inputs[2].poly_voltage(c) * pos_cv / 10.0).max(0.0).min(1.0) * (wave_count - 1) as f32;
                if c == 0 {
                    self.last_pos = pos;
                }
                let mut out = self.wave(index, pos, octave);
                if sync_on {
                    let sv = io.inputs[1].poly_voltage(c);
                    let ds = sv - self.last_sync[c];
                    let crossing = -self.last_sync[c] / ds;
                    self.last_sync[c] = sv;
                    let sync = 0.0 < crossing && crossing <= 1.0 && sv >= 0.0;
                    if sync {
                        if soft {
                            self.sync_dir[c] = -self.sync_dir[c];
                        } else {
                            self.phases[c] = (1.0 - crossing) * dp;
                            let p = crossing - 1.0;
                            let idx = self.phases[c] * table_len;
                            let out1 = self.wave(idx, pos, octave);
                            self.sync_mb[c].insert_discontinuity(p, out1 - out);
                        }
                    }
                }
                out += self.sync_mb[c].process();
                io.outputs[0].voltages[c] = out * 5.0;
            }
        } else {
            io.outputs[0].voltages[..channels].fill(0.0);
        }
        io.outputs[0].set_channels(channels);
        if self.light_div.process() {
            let dt = args.sample_time * self.light_div.division as f32;
            if channels == 1 {
                let b = libm::sin(2.0 * core::f64::consts::PI * self.phases[0] as f64) as f32;
                io.set_smooth_light(0, -b, dt);
                io.set_smooth_light(1, b, dt);
                io.lights[2] = 0.0;
            } else {
                io.lights[0] = 0.0;
                io.lights[1] = 0.0;
                io.lights[2] = 1.0;
            }
            io.lights[4] = linear as u8 as f32;
            io.lights[3] = soft as u8 as f32;
        }
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        self.wavetable.from_json(j);
    }
    /// Upstream `onAdd`: the user's wavetable lives in the patch storage as `wavetable.wav`.
    #[cfg(feature = "std")]
    fn on_patch_storage(&mut self, _io: &mut ModuleIo, file: &dyn Fn(&str) -> Option<Vec<u8>>) {
        if let Some(b) = file("wavetable.wav") {
            self.wavetable.load_wav(&b);
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(self.wavetable.to_json())
    }
}

// ---------------------------------------------------------------- WTLFO
pub static WTLFO_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.wtlfo",
    name: "Core Wavetable LFO",
    family: "Core",
    description: "Wavetable LFO with morphing position, reset and clock sync",
    tags: &["lfo", "wavetable", "modulation", "poly"],
    hp: 9,
    params: &[
        ParamSpec::switch("Offset", 0.0, 1.0, 1.0, &["Bipolar", "Unipolar"]),
        ParamSpec::switch("Invert", 0.0, 1.0, 0.0, &[]),
        ParamSpec::knob("Frequency", -8.0, 10.0, 1.0).unit(" Hz", 2.0, 1.0, 0.0),
        ParamSpec::knob("Wavetable position", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Frequency modulation", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Wavetable position CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &["Frequency modulation", "Reset", "Wavetable position", "Clock"],
    outputs: &["Wavetable"],
    lights: 5,
    origin: Origin { model: "LFO2", ..FUNDAMENTAL },
};

pub struct WtLfo {
    pub wavetable: Wavetable,
    phases: [f32; 16],
    pub last_pos: f32,
    pub clock_freq: f32,
    clock_timer: Timer,
    light_div: ClockDivider,
    clock_trigger: SchmittTrigger,
    reset_triggers: [SchmittTriggerLane; 16],
}

impl Default for WtLfo {
    fn default() -> Self {
        let mut wavetable = Wavetable::default();
        wavetable.reset();
        WtLfo {
            wavetable,
            phases: [0.0; 16],
            last_pos: 0.0,
            clock_freq: 1.0,
            clock_timer: Timer::default(),
            light_div: ClockDivider::new(16),
            clock_trigger: SchmittTrigger::default(),
            reset_triggers: [SchmittTriggerLane::default(); 16],
        }
    }
}

impl RackModule for WtLfo {
    fn spec(&self) -> &'static ModuleSpec {
        &WTLFO_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.wavetable.reset();
        self.phases = [0.0; 16];
        self.clock_freq = 1.0;
        self.clock_timer.reset();
    }
    fn params_from_json_prelude(&mut self, io: &mut ModuleIo) {
        io.params[5] = 1.0;
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let freq_p = io.params[2];
        let fm_p = io.params[4];
        let pos_p = io.params[3];
        let pos_cv = io.params[5];
        let offset = io.params[0] > 0.0;
        let invert = io.params[1] > 0.0;
        if io.inputs[3].is_connected() {
            self.clock_timer.process(args.sample_time);
            if self.clock_trigger.process_th(io.inputs[3].voltages[0], 0.1, 2.0) {
                let f = 1.0 / self.clock_timer.time;
                self.clock_timer.reset();
                if (0.001..=1000.0).contains(&f) {
                    self.clock_freq = f;
                }
            }
        } else {
            self.clock_freq = 2.0;
        }
        let channels = io.inputs[0].channels().max(1);
        let wave_count = self.wavetable.wave_count();
        let wl = self.wavetable.wave_len;
        if wl >= 2 && wave_count >= 1 {
            for c in 0..channels.div_ceil(4) * 4 {
                let pitch = freq_p + io.inputs[0].voltages[c] * fm_p;
                let mut freq = self.clock_freq / 2.0 * exp2_taylor5(pitch);
                freq = if freq < 1024.0 { freq } else { 1024.0 };
                let mut phase = self.phases[c] + freq * args.sample_time;
                phase -= libm::truncf(phase);
                let r = crate::dsp::rescale(io.inputs[1].poly_voltage(c), 0.1, 2.0, 0.0, 1.0);
                if self.reset_triggers[c].process(r) {
                    phase = 0.0;
                }
                self.phases[c] = phase;
                if c >= channels {
                    continue;
                }
                let ph = phase * wl as f32;
                let pos = (pos_p + io.inputs[2].poly_voltage(c) * pos_cv / 10.0).max(0.0).min(1.0) * (wave_count - 1) as f32;
                if c == 0 {
                    self.last_pos = pos;
                }
                let wt = &self.wavetable;
                let phase_f = ph - libm::truncf(ph);
                let i0 = libm::truncf(ph) as usize;
                let i1 = (i0 + 1) % wl;
                let pos_f = pos - libm::truncf(pos);
                let p0 = libm::truncf(pos) as usize;
                let out0 = crossfade(wt.at(p0, i0), wt.at(p0, i1), phase_f);
                let mut out = if pos_f > 0.0 {
                    let out1 = crossfade(wt.at(p0 + 1, i0), wt.at(p0 + 1, i1), phase_f);
                    crossfade(out0, out1, pos_f)
                } else {
                    out0
                };
                if invert {
                    out *= -1.0;
                }
                if offset {
                    out += 1.0;
                }
                io.outputs[0].voltages[c] = out * 5.0;
            }
        } else {
            io.outputs[0].voltages[..channels].fill(0.0);
        }
        io.outputs[0].set_channels(channels);
        if self.light_div.process() {
            let dt = args.sample_time * self.light_div.division as f32;
            if channels == 1 {
                let b = 1.0 - self.phases[0];
                io.set_smooth_light(0, b, dt);
                io.set_smooth_light(1, b, dt);
                io.lights[2] = 0.0;
            } else {
                io.lights[0] = 0.0;
                io.lights[1] = 0.0;
                io.lights[2] = 1.0;
            }
            io.lights[3] = offset as u8 as f32;
            io.lights[4] = invert as u8 as f32;
        }
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        self.wavetable.from_json(j);
    }
    /// Upstream `onAdd`: the user's wavetable lives in the patch storage as `wavetable.wav`.
    #[cfg(feature = "std")]
    fn on_patch_storage(&mut self, _io: &mut ModuleIo, file: &dyn Fn(&str) -> Option<Vec<u8>>) {
        if let Some(b) = file("wavetable.wav") {
            self.wavetable.load_wav(&b);
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(self.wavetable.to_json())
    }
}
