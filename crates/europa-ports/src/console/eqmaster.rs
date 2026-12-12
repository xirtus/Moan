// SPDX-License-Identifier: GPL-3.0-or-later
//! Console EQ 24: port of MindMeld `EqMaster` (Copyright 2019-2023 Marc Boulé and Steve Baker,
//! GPL-3.0-or-later). Four-band stereo EQ (shelf/peak LF and HF, two peaking mids) for each of
//! 24 tracks arriving as three 16-channel poly cables (8 stereo tracks each: tracks 1-8, 9-16,
//! groups and auxes), with per-track gain, anti-pop slewing and a global bypass.
//!
//! Upstream's panel controls edit only the selected track, from the widget. Here that link runs
//! at light rate inside the module: selecting a track loads its settings into the controls, and
//! moving a control (by hand, mapping or automation) writes it into the selected track. The
//! spectrum analyser and track labels from a mixer live in our UI; the CV expander is not ported
//! yet (no expander support in the engine).

use super::{origin, Refresh};
use crate::dsp::simdmath::pow_scalar_base;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

pub mod p {
    pub const TRACK: usize = 0;
    pub const TRACK_ACTIVE: usize = 1;
    pub const TRACK_GAIN: usize = 2;
    pub const FREQ_ACTIVE: usize = 3;
    pub const FREQ: usize = 7;
    pub const GAIN: usize = 11;
    pub const Q: usize = 15;
    pub const LOW_PEAK: usize = 19;
    pub const HIGH_PEAK: usize = 20;
    pub const GLOBAL_BYPASS: usize = 21;
    pub const COUNT: usize = 22;
}

const NUM_TRACKS: usize = 24;
const ANTIPOP_SLEW_LOG_HZ: f32 = 8.0;
const ANTIPOP_SLEW_DB: f32 = 200.0;
const DEFAULT_LOG_FREQ: [f32; 4] = [2.0, 2.544068, 3.176091259, 3.69897];
const MIN_LOG_FREQ: [f32; 4] = [1.30103, 1.477121, 2.69897, 3.0];
const MAX_LOG_FREQ: [f32; 4] = [2.69897, 3.30103, 3.69897, 4.30103];
const DEFAULT_Q: [f32; 4] = [1.0, 3.0, 3.0, 1.0];
const PI_F: f32 = core::f32::consts::PI;
const SQRT2_F: f32 = core::f32::consts::SQRT_2;

const PARAMS: [ParamSpec; p::COUNT] = {
    let mut a = [ParamSpec::knob("", 0.0, 1.0, 0.0); p::COUNT];
    a[p::TRACK] = ParamSpec::knob("Track", 0.0, 23.0, 0.0).unit("", 0.0, 1.0, 1.0).snapped();
    a[p::TRACK_ACTIVE] = ParamSpec::knob("Track EQ active", 0.0, 1.0, 1.0);
    a[p::TRACK_GAIN] = ParamSpec::knob("Track gain", -20.0, 20.0, 0.0).unit(" dB", 0.0, 1.0, 0.0);
    const NAMES: [[&str; 4]; 4] = [
        ["LF active", "LMF active", "HMF active", "HF active"],
        ["LF freq", "LMF freq", "HMF freq", "HF freq"],
        ["LF gain", "LMF gain", "HMF gain", "HF gain"],
        ["LF Q", "LMF Q", "HMF Q", "HF Q"],
    ];
    let mut b = 0;
    while b < 4 {
        a[p::FREQ_ACTIVE + b] = ParamSpec::knob(NAMES[0][b], 0.0, 1.0, 1.0);
        a[p::FREQ + b] = ParamSpec::knob(NAMES[1][b], MIN_LOG_FREQ[b], MAX_LOG_FREQ[b], DEFAULT_LOG_FREQ[b]).unit(" Hz", 10.0, 1.0, 0.0);
        a[p::GAIN + b] = ParamSpec::knob(NAMES[2][b], -20.0, 20.0, 0.0).unit(" dB", 0.0, 1.0, 0.0);
        a[p::Q + b] = ParamSpec::knob(NAMES[3][b], 0.3, 20.0, DEFAULT_Q[b]);
        b += 1;
    }
    a[p::LOW_PEAK] = ParamSpec::knob("LF peak/shelf", 0.0, 1.0, 0.0);
    a[p::HIGH_PEAK] = ParamSpec::knob("HF peak/shelf", 0.0, 1.0, 0.0);
    a[p::GLOBAL_BYPASS] = ParamSpec::knob("Global bypass", 0.0, 1.0, 0.0);
    a
};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.console.eq24",
    name: "Console EQ 24",
    family: "Console",
    description: "Four-band stereo EQ for 24 mixer tracks on three poly cables, with track gain and global bypass",
    tags: &["equalizer", "polyphonic", "mixer"],
    hp: 24,
    params: &PARAMS,
    inputs: &["Tracks 1-8", "Tracks 9-16", "Groups and auxes"],
    outputs: &["Tracks 1-8", "Tracks 9-16", "Groups and auxes"],
    lights: 0,
    origin: origin("EqMaster"),
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BandType {
    LowShelf,
    HighShelf,
    Peak,
}

/// MindMeld `QuattroBiQuad`: four stereo biquads in series, computed as one 4-lane pipeline.
#[derive(Clone, Copy, Default)]
struct QuattroBiQuad {
    b0: [f32; 4],
    b1: [f32; 4],
    b2: [f32; 4],
    a1: [f32; 4],
    a2: [f32; 4],
    x0: [[f32; 4]; 2],
    x1: [[f32; 4]; 2],
    x2: [[f32; 4]; 2],
    y0: [[f32; 4]; 2],
    y1: [[f32; 4]; 2],
    y2: [[f32; 4]; 2],
    opt_reset_done: bool,
    gains_not_one: u8,
}

impl QuattroBiQuad {
    fn reset(&mut self) {
        let c = (self.b0, self.b1, self.b2, self.a1, self.a2);
        *self = QuattroBiQuad::default();
        (self.b0, self.b1, self.b2, self.a1, self.a2) = c;
        self.gains_not_one = 0xF;
        self.opt_reset_done = false;
    }

    fn set_parameters(&mut self, i: usize, ty: BandType, nfc: f32, v: f32, q: f32) {
        if v == 1.0 {
            self.gains_not_one &= !(1 << i);
        } else {
            self.gains_not_one |= 1 << i;
        }
        let k = if nfc < 0.025 { PI_F * nfc } else { libm::tan((PI_F * nfc.min(0.499)) as f64) as f32 };
        let (b0, b1, b2, a1, a2);
        match ty {
            BandType::LowShelf => {
                let sv = libm::sqrtf(v);
                let q = libm::sqrtf(q) / SQRT2_F;
                if v >= 1.0 {
                    let norm = 1.0 / (1.0 + k / q + k * k);
                    b0 = (1.0 + sv * k / q + v * k * k) * norm;
                    b1 = 2.0 * (v * k * k - 1.0) * norm;
                    b2 = (1.0 - sv * k / q + v * k * k) * norm;
                    a1 = 2.0 * (k * k - 1.0) * norm;
                    a2 = (1.0 - k / q + k * k) * norm;
                } else {
                    let norm = 1.0 / (1.0 + k / (q * sv) + k * k / v);
                    b0 = (1.0 + k / q + k * k) * norm;
                    b1 = 2.0 * (k * k - 1.0) * norm;
                    b2 = (1.0 - k / q + k * k) * norm;
                    a1 = 2.0 * (k * k / v - 1.0) * norm;
                    a2 = (1.0 - k / (q * sv) + k * k / v) * norm;
                }
            }
            BandType::HighShelf => {
                let sv = libm::sqrtf(v);
                let q = libm::sqrtf(q) / SQRT2_F;
                if v >= 1.0 {
                    let norm = 1.0 / (1.0 + k / q + k * k);
                    b0 = (v + sv * k / q + k * k) * norm;
                    b1 = 2.0 * (k * k - v) * norm;
                    b2 = (v - sv * k / q + k * k) * norm;
                    a1 = 2.0 * (k * k - 1.0) * norm;
                    a2 = (1.0 - k / q + k * k) * norm;
                } else {
                    let norm = 1.0 / (1.0 / v + k / (q * sv) + k * k);
                    b0 = (1.0 + k / q + k * k) * norm;
                    b1 = 2.0 * (k * k - 1.0) * norm;
                    b2 = (1.0 - k / q + k * k) * norm;
                    a1 = 2.0 * (k * k - 1.0 / v) * norm;
                    a2 = (1.0 / v - k / (q * sv) + k * k) * norm;
                }
            }
            BandType::Peak => {
                if v >= 1.0 {
                    let norm = 1.0 / (1.0 + k / q + k * k);
                    b0 = (1.0 + k / q * v + k * k) * norm;
                    b1 = 2.0 * (k * k - 1.0) * norm;
                    b2 = (1.0 - k / q * v + k * k) * norm;
                    a1 = b1;
                    a2 = (1.0 - k / q + k * k) * norm;
                } else {
                    let norm = 1.0 / (1.0 + k / q / v + k * k);
                    b0 = (1.0 + k / q + k * k) * norm;
                    b1 = 2.0 * (k * k - 1.0) * norm;
                    b2 = (1.0 - k / q + k * k) * norm;
                    a1 = b1;
                    a2 = (1.0 - k / q / v + k * k) * norm;
                }
            }
        }
        self.b0[i] = b0;
        self.b1[i] = b1;
        self.b2[i] = b2;
        self.a1[i] = a1;
        self.a2[i] = a2;
    }

    /// Magnitude response in dB of each band at normalized frequency `f` (for the UI curve).
    pub fn response_db(&self, f: f32) -> [f32; 4] {
        let s = 2.0 * PI_F * f;
        let (c1, s1) = (libm::cosf(-s), libm::sinf(-s));
        let (c2, s2) = (libm::cosf(-2.0 * s), libm::sinf(-2.0 * s));
        let mut out = [0.0; 4];
        for i in 0..4 {
            let br = self.b0[i] + self.b1[i] * c1 + self.b2[i] * c2;
            let bi = self.b1[i] * s1 + self.b2[i] * s2;
            let ar = 1.0 + self.a1[i] * c1 + self.a2[i] * c2;
            let ai = self.a1[i] * s1 + self.a2[i] * s2;
            let n0 = br * ar + bi * ai;
            let n1 = bi * ar - br * ai;
            let d = ar * ar + ai * ai;
            out[i] = 20.0 * libm::log10f(libm::hypotf(n0 / d, n1 / d));
        }
        out
    }

    #[inline]
    fn process(&mut self, out: &mut [f32; 2], inp: [f32; 2]) {
        if self.gains_not_one == 0 {
            if !self.opt_reset_done {
                self.x2 = [[0.0; 4]; 2];
                self.x1 = [[0.0; 4]; 2];
                self.y2 = [[0.0; 4]; 2];
                self.y1 = [[0.0; 4]; 2];
                self.opt_reset_done = true;
            }
            for c in 0..2 {
                let y = self.y0[c];
                self.x0[c] = [inp[c], y[0], y[1], y[2]];
                self.y0[c] = self.x0[c];
            }
        } else {
            self.opt_reset_done = false;
            for c in 0..2 {
                self.x2[c] = self.x1[c];
                self.x1[c] = self.x0[c];
                let y = self.y0[c];
                self.x0[c] = [inp[c], y[0], y[1], y[2]];
                self.y2[c] = self.y1[c];
                self.y1[c] = self.y0[c];
                for i in 0..4 {
                    self.y0[c][i] = self.b0[i] * self.x0[c][i] + self.b1[i] * self.x1[c][i] + self.b2[i] * self.x2[c][i]
                        - self.a1[i] * self.y1[c][i]
                        - self.a2[i] * self.y2[c][i];
                }
            }
        }
        out[0] = self.y0[0][3];
        out[1] = self.y0[1][3];
    }
}

/// One track's EQ settings and state (MindMeld `TrackEq`).
#[derive(Clone, Copy)]
pub struct TrackEq {
    sample_rate: f32,
    sample_time: f32,
    dirty: u32,
    band_types: [BandType; 4],
    track_active: bool,
    band_active: [f32; 4],
    freq: [f32; 4],
    gain: [f32; 4],
    q: [f32; 4],
    low_peak: bool,
    high_peak: bool,
    track_gain: f32,
    pub freq_cv_atten: [f32; 4],
    pub gain_cv_atten: [f32; 4],
    pub q_cv_atten: [f32; 4],
    eqs: QuattroBiQuad,
    freq_slew: [f32; 4],
    gain_slew: [f32; 4],
    track_gain_slew: f32,
}

impl TrackEq {
    fn new(sample_rate: f32) -> Self {
        let mut t = TrackEq {
            sample_rate,
            sample_time: 1.0 / sample_rate,
            dirty: 0xF,
            band_types: [BandType::LowShelf, BandType::Peak, BandType::Peak, BandType::HighShelf],
            track_active: true,
            band_active: [1.0; 4],
            freq: DEFAULT_LOG_FREQ,
            gain: [0.0; 4],
            q: DEFAULT_Q,
            low_peak: false,
            high_peak: false,
            track_gain: 0.0,
            freq_cv_atten: [1.0; 4],
            gain_cv_atten: [1.0; 4],
            q_cv_atten: [1.0; 4],
            eqs: QuattroBiQuad::default(),
            freq_slew: [0.0; 4],
            gain_slew: [0.0; 4],
            track_gain_slew: 0.0,
        };
        t.eqs.reset();
        t
    }

    pub fn track_active(&self) -> bool {
        self.track_active
    }
    pub fn band_active(&self, b: usize) -> f32 {
        self.band_active[b]
    }
    pub fn freq(&self, b: usize) -> f32 {
        self.freq[b]
    }
    pub fn gain(&self, b: usize) -> f32 {
        self.gain[b]
    }
    pub fn q(&self, b: usize) -> f32 {
        self.q[b]
    }
    pub fn low_peak(&self) -> bool {
        self.low_peak
    }
    pub fn high_peak(&self) -> bool {
        self.high_peak
    }
    pub fn track_gain(&self) -> f32 {
        self.track_gain
    }
    pub fn band_type(&self, b: usize) -> BandType {
        self.band_types[b]
    }
    /// Per-band magnitude response (dB) at `hz`, for drawing the EQ curve.
    pub fn response_db(&self, hz: f32) -> [f32; 4] {
        self.eqs.response_db(hz / self.sample_rate)
    }

    pub fn set_track_active(&mut self, v: bool) {
        if self.track_active != v {
            self.track_active = v;
            self.dirty = 0xF;
        }
    }
    pub fn set_band_active(&mut self, b: usize, v: f32) {
        if self.band_active[b] != v {
            self.band_active[b] = v;
            self.dirty |= 1 << b;
        }
    }
    pub fn set_freq(&mut self, b: usize, v: f32) {
        if self.freq[b] != v {
            self.freq[b] = v;
            self.dirty |= 1 << b;
        }
    }
    pub fn set_gain(&mut self, b: usize, v: f32) {
        if self.gain[b] != v {
            self.gain[b] = v;
            self.dirty |= 1 << b;
        }
    }
    pub fn set_q(&mut self, b: usize, v: f32) {
        if self.q[b] != v {
            self.q[b] = v;
            self.dirty |= 1 << b;
        }
    }
    pub fn set_low_peak(&mut self, v: bool) {
        if self.low_peak != v {
            self.low_peak = v;
            self.band_types[0] = if v { BandType::Peak } else { BandType::LowShelf };
            self.dirty |= 1;
        }
    }
    pub fn set_high_peak(&mut self, v: bool) {
        if self.high_peak != v {
            self.high_peak = v;
            self.band_types[3] = if v { BandType::Peak } else { BandType::HighShelf };
            self.dirty |= 1 << 3;
        }
    }
    pub fn set_track_gain(&mut self, v: f32) {
        self.track_gain = v;
    }

    fn update_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
        self.sample_time = 1.0 / sr;
        self.dirty = 0xF;
    }

    pub fn is_non_default(&self) -> bool {
        for b in 0..4 {
            if self.band_active[b] != 1.0 || self.freq[b] != DEFAULT_LOG_FREQ[b] || self.gain[b] != 0.0 || self.q[b] != DEFAULT_Q[b] {
                return true;
            }
        }
        self.low_peak || self.high_peak || self.track_gain != 0.0
    }

    #[inline]
    fn process(&mut self, out: &mut [f32; 2], inp: [f32; 2], global_enable: bool) {
        // CV inputs (expander) are not ported, so the "with CV" values are the plain settings.
        let new_freq = self.freq;
        if new_freq != self.freq_slew {
            let d = ANTIPOP_SLEW_LOG_HZ * self.sample_time;
            for b in 0..4 {
                if new_freq[b] != self.freq_slew[b] {
                    self.dirty |= 1 << b;
                }
                let o = self.freq_slew[b];
                self.freq_slew[b] = new_freq[b].max(o - d).min(o + d);
            }
        }
        let mut new_gain = [0.0f32; 4];
        if self.track_active && global_enable {
            for b in 0..4 {
                new_gain[b] = if self.band_active[b] >= 0.5 { self.gain[b] } else { 0.0 };
            }
        }
        if new_gain != self.gain_slew {
            let d = ANTIPOP_SLEW_DB * self.sample_time;
            for b in 0..4 {
                if new_gain[b] != self.gain_slew[b] {
                    self.dirty |= 1 << b;
                }
                let o = self.gain_slew[b];
                self.gain_slew[b] = new_gain[b].max(o - d).min(o + d);
            }
        }
        if self.dirty != 0 {
            for b in 0..4 {
                if self.dirty & (1 << b) != 0 {
                    let nf = 0.5f32.min(pow_scalar_base(10.0, self.freq_slew[b]) / self.sample_rate);
                    let lg = pow_scalar_base(10.0, self.gain_slew[b] / 20.0);
                    let ty = self.band_types[b];
                    self.eqs.set_parameters(b, ty, nf, lg, self.q[b]);
                }
            }
        }
        self.dirty = 0;
        self.eqs.process(out, inp);
        let final_gain = if self.track_active && global_enable { self.track_gain } else { 0.0 };
        if final_gain != self.track_gain_slew {
            let d = ANTIPOP_SLEW_DB * self.sample_time;
            let o = self.track_gain_slew;
            self.track_gain_slew = final_gain.max(o - d).min(o + d);
        }
        if self.track_gain_slew != 0.0 {
            let g = libm::powf(10.0, self.track_gain_slew / 20.0);
            out[0] *= g;
            out[1] *= g;
        }
    }
}

pub struct EqMaster {
    pub mapped_id: i64,
    pub track_labels: alloc::string::String,
    pub track_label_colors: [i8; NUM_TRACKS],
    pub track_vu_colors: [i8; NUM_TRACKS],
    pub tracks: [TrackEq; NUM_TRACKS],
    pub misc_settings: [i8; 4],
    pub misc_settings2: [i8; 4],
    pub show_freq_as_notes: i32,
    /// Selected track's VU: peak L, peak R, mean-square L, mean-square R.
    pub vu: [f32; 4],
    refresh: Refresh,
    sample_rate: f32,
    panel_track: i32,
    panel_shadow: [f32; p::COUNT],
}

fn default_labels() -> alloc::string::String {
    let mut s = alloc::string::String::new();
    for t in 0..16 {
        s.push_str(&alloc::format!("-{:02}-", t + 1));
    }
    for t in 0..4 {
        s.push_str(&alloc::format!("GRP{}", t + 1));
    }
    for t in 0..4 {
        s.push_str(&alloc::format!("AUX{}", t + 1));
    }
    s
}

impl Default for EqMaster {
    fn default() -> Self {
        let mut m = EqMaster {
            mapped_id: 0,
            track_labels: default_labels(),
            track_label_colors: [0; NUM_TRACKS],
            track_vu_colors: [0; NUM_TRACKS],
            tracks: [TrackEq::new(44100.0); NUM_TRACKS],
            misc_settings: [0; 4],
            misc_settings2: [0; 4],
            show_freq_as_notes: 0,
            vu: [0.0; 4],
            refresh: Refresh(0),
            sample_rate: 44100.0,
            panel_track: -1,
            panel_shadow: [0.0; p::COUNT],
        };
        m.reset();
        m
    }
}

fn pack(b: [i8; 4]) -> i32 {
    i32::from_le_bytes([b[0] as u8, b[1] as u8, b[2] as u8, b[3] as u8])
}
fn unpack(v: i32) -> [i8; 4] {
    let b = v.to_le_bytes();
    [b[0] as i8, b[1] as i8, b[2] as i8, b[3] as i8]
}

impl EqMaster {
    fn reset(&mut self) {
        self.mapped_id = 0;
        self.track_labels = default_labels();
        self.track_label_colors = [0; NUM_TRACKS];
        self.track_vu_colors = [0; NUM_TRACKS];
        self.tracks = [TrackEq::new(self.sample_rate); NUM_TRACKS];
        self.misc_settings = [1, 0x4 | 0x2, 1, 7];
        self.misc_settings2 = [0, 2, 0, 0];
        self.show_freq_as_notes = 0;
        self.reset_non_json();
    }
    fn reset_non_json(&mut self) {
        self.vu = [0.0; 4];
        self.panel_track = -1;
    }

    pub fn selected_track(io: &ModuleIo) -> usize {
        ((io.params[p::TRACK] + 0.5) as i32).clamp(0, NUM_TRACKS as i32 - 1) as usize
    }

    /// Upstream widget logic: load the selected track into the controls when it changes,
    /// otherwise write moved controls into the selected track.
    fn sync_panel(&mut self, io: &mut ModuleIo) {
        let trk = Self::selected_track(io);
        if self.panel_track != trk as i32 {
            let t = &self.tracks[trk];
            io.params[p::TRACK_ACTIVE] = if t.track_active { 1.0 } else { 0.0 };
            io.params[p::TRACK_GAIN] = t.track_gain;
            for b in 0..4 {
                io.params[p::FREQ_ACTIVE + b] = if t.band_active[b] >= 0.5 { 1.0 } else { 0.0 };
                io.params[p::FREQ + b] = t.freq[b];
                io.params[p::GAIN + b] = t.gain[b];
                io.params[p::Q + b] = t.q[b];
            }
            io.params[p::LOW_PEAK] = if t.low_peak { 1.0 } else { 0.0 };
            io.params[p::HIGH_PEAK] = if t.high_peak { 1.0 } else { 0.0 };
            self.panel_track = trk as i32;
            self.panel_shadow.copy_from_slice(&io.params[..p::COUNT]);
            return;
        }
        for i in p::TRACK_ACTIVE..p::GLOBAL_BYPASS {
            let v = io.params[i];
            if v == self.panel_shadow[i] {
                continue;
            }
            self.panel_shadow[i] = v;
            let t = &mut self.tracks[trk];
            match i {
                p::TRACK_ACTIVE => t.set_track_active(v >= 0.5),
                p::TRACK_GAIN => t.set_track_gain(v),
                p::LOW_PEAK => t.set_low_peak(v >= 0.5),
                p::HIGH_PEAK => t.set_high_peak(v >= 0.5),
                _ if i < p::FREQ => t.set_band_active(i - p::FREQ_ACTIVE, v),
                _ if i < p::GAIN => t.set_freq(i - p::FREQ, v),
                _ if i < p::Q => t.set_gain(i - p::GAIN, v),
                _ => t.set_q(i - p::Q, v),
            }
        }
    }
}

impl RackModule for EqMaster {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.reset();
    }

    fn on_sample_rate_change(&mut self, sr: f32) {
        self.sample_rate = sr;
        for t in self.tracks.iter_mut() {
            t.update_sample_rate(sr);
        }
    }

    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(0, 0), (1, 1), (2, 2)]
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let selected = Self::selected_track(io);
        if self.refresh.process_inputs() {
            for o in 0..3 {
                io.outputs[o].set_channels(16);
            }
        }
        let global_enable = io.params[p::GLOBAL_BYPASS] < 0.5;
        let mut vu_processed = false;
        for i in 0..3 {
            if !io.inputs[i].is_connected() {
                continue;
            }
            for t in 0..8 {
                let inp = [io.inputs[i].voltages[2 * t], io.inputs[i].voltages[2 * t + 1]];
                let mut out = [0.0f32; 2];
                let trk = (i << 3) + t;
                self.tracks[trk].process(&mut out, inp, global_enable);
                io.outputs[i].set_voltage(out[0], 2 * t);
                io.outputs[i].set_voltage(out[1], 2 * t + 1);
                if trk == selected {
                    const LAMBDA: f32 = 30.0;
                    for c in 0..2 {
                        let sq = (out[c] as f64 * out[c] as f64) as f32;
                        self.vu[2 + c] += (sq - self.vu[2 + c]) * LAMBDA * args.sample_time;
                        let a = out[c].abs();
                        if a >= self.vu[c] {
                            self.vu[c] = a;
                        } else {
                            self.vu[c] += (a - self.vu[c]) * LAMBDA * args.sample_time;
                        }
                    }
                    vu_processed = true;
                }
            }
        }
        if !vu_processed {
            self.vu = [0.0; 4];
        }
        if self.refresh.process_lights() {
            self.sync_panel(io);
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let per_band = |f: &dyn Fn(&TrackEq, usize) -> f32| -> Vec<f32> { self.tracks.iter().flat_map(|t| (0..4).map(move |b| f(t, b))).collect() };
        Some(serde_json::json!({
            "mappedId": self.mapped_id,
            "trackLabels": self.track_labels,
            "trackLabelColors": self.track_label_colors,
            "trackVuColors": self.track_vu_colors,
            "miscSettings": pack(self.misc_settings),
            "miscSettings2": pack(self.misc_settings2),
            "showFreqAsNotes": self.show_freq_as_notes,
            "active": self.tracks.iter().map(|t| t.track_active).collect::<Vec<_>>(),
            "bandActive": per_band(&|t, b| t.band_active[b]),
            "freq": per_band(&|t, b| t.freq[b]),
            "gain": per_band(&|t, b| t.gain[b]),
            "q": per_band(&|t, b| t.q[b]),
            "freqCvAtten": per_band(&|t, b| t.freq_cv_atten[b]),
            "gainCvAtten": per_band(&|t, b| t.gain_cv_atten[b]),
            "qCvAtten": per_band(&|t, b| t.q_cv_atten[b]),
            "lowPeak": self.tracks.iter().map(|t| t.low_peak).collect::<Vec<_>>(),
            "highPeak": self.tracks.iter().map(|t| t.high_peak).collect::<Vec<_>>(),
            "trackGain": self.tracks.iter().map(|t| t.track_gain).collect::<Vec<_>>(),
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        let int = |v: &serde_json::Value| v.as_i64().unwrap_or(0);
        let num = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0) as f32;
        let arr = |k: &str| j.get(k).and_then(|v| v.as_array());
        if let Some(v) = j.get("mappedId") {
            self.mapped_id = int(v);
        }
        if let Some(v) = j.get("trackLabels") {
            let s = v.as_str().unwrap_or("");
            self.track_labels = s.chars().take(NUM_TRACKS * 4).collect();
        }
        if let Some(a) = arr("trackLabelColors") {
            for (t, v) in a.iter().take(NUM_TRACKS).enumerate() {
                self.track_label_colors[t] = int(v) as i8;
            }
        }
        if let Some(a) = arr("trackVuColors") {
            for (t, v) in a.iter().take(NUM_TRACKS).enumerate() {
                self.track_vu_colors[t] = int(v) as i8;
            }
        }
        if let Some(v) = j.get("miscSettings") {
            self.misc_settings = unpack(int(v) as i32);
        }
        if let Some(v) = j.get("miscSettings2") {
            self.misc_settings2 = unpack(int(v) as i32);
        }
        if let Some(v) = j.get("showFreqAsNotes") {
            self.show_freq_as_notes = int(v) as i32;
        }
        if let Some(a) = arr("active") {
            for (t, v) in a.iter().take(NUM_TRACKS).enumerate() {
                self.tracks[t].set_track_active(v.as_bool() == Some(true));
            }
        }
        let bands = |k: &str, this: &mut Self, f: &dyn Fn(&mut TrackEq, usize, f32)| {
            if let Some(a) = j.get(k).and_then(|v| v.as_array()) {
                for (idx, v) in a.iter().take(NUM_TRACKS * 4).enumerate() {
                    f(&mut this.tracks[idx >> 2], idx & 3, num(v));
                }
            }
        };
        bands("bandActive", self, &|t, b, v| t.set_band_active(b, v));
        bands("freq", self, &|t, b, v| t.set_freq(b, v));
        bands("gain", self, &|t, b, v| t.set_gain(b, v));
        bands("q", self, &|t, b, v| t.set_q(b, v));
        bands("freqCvAtten", self, &|t, b, v| t.freq_cv_atten[b] = v);
        bands("gainCvAtten", self, &|t, b, v| t.gain_cv_atten[b] = v);
        bands("qCvAtten", self, &|t, b, v| t.q_cv_atten[b] = v);
        if let Some(a) = arr("lowPeak") {
            for (t, v) in a.iter().take(NUM_TRACKS).enumerate() {
                self.tracks[t].set_low_peak(v.as_bool() == Some(true));
            }
        }
        if let Some(a) = arr("highPeak") {
            for (t, v) in a.iter().take(NUM_TRACKS).enumerate() {
                self.tracks[t].set_high_peak(v.as_bool() == Some(true));
            }
        }
        if let Some(a) = arr("trackGain") {
            for (t, v) in a.iter().take(NUM_TRACKS).enumerate() {
                self.tracks[t].set_track_gain(num(v));
            }
        }
        self.reset_non_json();
    }
}
