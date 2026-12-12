// SPDX-License-Identifier: GPL-3.0-or-later
//! Tide Hall: port of ihtsyn `MVerb` (GPL-3.0-or-later, https://github.com/ihtsyn/ihtsyn-vcv),
//! built on Martin Eastwood's MVerb (Copyright (c) 2010 Martin Eastwood, GPL-3.0-or-later).
//! A Dattorro-style plate/hall: band-limited input, early reflections, predelay, four input
//! diffusers and a cross-coupled tank with damping, plus freeze.
//! Kept from upstream: the module is silent for its first 44 100 frames, it starts from its own
//! internal settings rather than the knob defaults, and the eight-tap early reflections read
//! their fourth tap twice.

use alloc::vec;
use alloc::vec::Vec;

use crate::dsp::SchmittTrigger;
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const BUFFER_SIZE: i64 = 96000;
const MAX_FEEDBACK: f32 = 0.99;

mod id {
    pub const MIX: usize = 0;
    pub const PREDELAY: usize = 1;
    pub const EARLYMIX: usize = 2;
    pub const ROOMSIZE: usize = 3;
    pub const DENSITY: usize = 4;
    pub const FILTER: usize = 5;
    pub const DECAY: usize = 6;
    pub const DAMP: usize = 7;
    pub const GAIN: usize = 8;
    pub const FREEZE: usize = 9;
    pub const IN_L: usize = 0;
    pub const IN_R: usize = 1;
    pub const IN_FREEZE: usize = 2;
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.tide.hall",
    name: "Tide Hall",
    family: "Tide",
    description: "Stereo hall/plate reverb with early reflections, predelay, size, density, damping and freeze",
    tags: &["reverb", "effect", "stereo"],
    hp: 10,
    params: &[
        ParamSpec::knob("Dry/wet", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Predelay", 0.0, 1.0, 0.5).unit(" ms", 0.0, 200.0, 0.0),
        ParamSpec::knob("Early/late", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Size", 0.0, 1.0, 0.6).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Density", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Bandwidth", 0.0, 1.0, 0.68).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Decay", 0.0, 1.0, 0.6).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Damping", 0.0, 1.0, 0.8).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Gain", 0.0, 1.0, 0.5).unit("%", 0.0, 200.0, 0.0),
        ParamSpec::button("Freeze"),
    ],
    inputs: &["Left", "Right", "Freeze"],
    outputs: &["Left", "Right"],
    lights: 1,
    origin: Origin { plugin: "ihtsyn", model: "MVerb", license: "GPL-3.0-or-later", copyright: "Copyright (c) 2010 Martin Eastwood; ihtsyn" },
};

/// `mv_allpass`.
struct Allpass {
    buffer: Vec<f32>,
    index: i64,
    length: i64,
    feedback: f32,
}

impl Allpass {
    fn new() -> Self {
        let mut a = Allpass { buffer: vec![0.0; BUFFER_SIZE as usize + 1], index: 0, length: 0, feedback: 0.5 };
        a.set_length(BUFFER_SIZE - 1);
        a
    }
    fn process(&mut self, input: f32) -> f32 {
        let i = self.index as usize;
        let output = self.buffer[i] - input * self.feedback;
        self.buffer[i] = input + output * self.feedback;
        self.index += 1;
        if self.index >= self.length {
            self.index = 0;
        }
        output
    }
    fn set_length(&mut self, l: i64) {
        self.length = l.clamp(0, BUFFER_SIZE);
    }
    fn zero(&mut self) {
        self.buffer.fill(0.0);
        self.index = 0;
    }
}

/// `mv_staticdelayline` (N = 1), `mv_staticdelayline4tap` / `mv_staticallpass4tap` (N = 4) and
/// `mv_staticdelayline8tap` (N = 8).
struct Taps<const N: usize> {
    buffer: Vec<f32>,
    write: i64,
    read: [i64; N],
    length: i64,
}

impl<const N: usize> Taps<N> {
    fn new() -> Self {
        let mut t = Taps { buffer: vec![0.0; BUFFER_SIZE as usize + 1], write: 0, read: [0; N], length: 0 };
        t.set_length(BUFFER_SIZE - 1);
        t
    }
    fn advance(&mut self) {
        self.write += 1;
        if self.write >= self.length {
            self.write = 0;
        }
        for r in self.read.iter_mut() {
            *r += 1;
            if *r >= self.length {
                *r = 0;
            }
        }
    }
    /// Plain delay (4- and 8-tap lines).
    fn delay(&mut self, input: f32) -> f32 {
        let output = self.at(self.read[0]);
        self.buffer[self.write as usize] = input;
        self.advance();
        output
    }
    /// `mv_staticdelayline`, which also guards against negative indices.
    fn delay1(&mut self, input: f32) -> f32 {
        if self.read[0] < 0 {
            self.read[0] = 0;
        }
        if self.write < 0 {
            self.write = 0;
        }
        let output = self.buffer[self.read[0] as usize];
        self.buffer[self.write as usize] = input;
        self.write += 1;
        if self.write >= self.length {
            self.write = 0;
        }
        self.read[0] += 1;
        if self.read[0] >= self.length {
            self.read[0] = 0;
        }
        output
    }
    /// `mv_staticallpass4tap`.
    fn allpass(&mut self, input: f32, feedback: f32) -> f32 {
        let output = self.at(self.read[0]) - input * feedback;
        self.buffer[self.write as usize] = input + output * feedback;
        self.advance();
        output
    }
    fn set_index(&mut self, taps: [f64; N]) {
        for (r, t) in self.read.iter_mut().zip(taps) {
            *r = self.write - t as i64;
            if *r < 0 {
                *r += self.length;
            }
        }
    }
    /// A read index can go negative for a few samples after the size shrinks a lot; upstream
    /// then reads outside its buffer (undefined behaviour). We read silence instead.
    #[inline]
    fn at(&self, idx: i64) -> f32 {
        if idx < 0 {
            0.0
        } else {
            self.buffer[idx as usize]
        }
    }
    fn get(&self, i: usize) -> f32 {
        self.at(self.read[i])
    }
    fn set_length(&mut self, l: i64) {
        let pre = self.length;
        let l = l.clamp(0, BUFFER_SIZE);
        self.length = l;
        let diff = l - pre;
        for r in self.read.iter_mut() {
            *r += diff;
            if *r < 0 {
                *r += l;
            }
            if *r > l {
                *r -= l;
            }
        }
    }
    fn zero(&mut self) {
        self.buffer.fill(0.0);
    }
}

/// `mv_statevariable<float, 4>` (low-pass output; 4× iterated per sample).
#[derive(Clone, Copy)]
struct Svf {
    sample_rate: f32,
    frequency: f32,
    q: f32,
    f: f32,
    low: f32,
    band: f32,
}

impl Svf {
    fn new() -> Self {
        let mut s = Svf { sample_rate: 44100.0 * 4.0, frequency: 1000.0, q: 2.0, f: 0.0, low: 0.0, band: 0.0 };
        s.update();
        s
    }
    fn update(&mut self) {
        let x = (3.141592654 * self.frequency as f64 / self.sample_rate as f64) as f32;
        self.f = (2.0 * libm::sin(x as f64) as f32 as f64) as f32;
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr * 4.0;
        self.update();
    }
    fn set_frequency(&mut self, f: f32) {
        self.frequency = f;
        self.update();
    }
    fn reset(&mut self) {
        self.low = 0.0;
        self.band = 0.0;
    }
    fn process(&mut self, input: f32) -> f32 {
        for _ in 0..4 {
            self.low = (self.low as f64 + ((self.f * self.band) as f64 + 1e-25)) as f32;
            let high = input - self.low - self.q * self.band;
            self.band += self.f * high;
        }
        self.low
    }
}

/// `mv_reverb_original<float>`.
struct Reverb {
    allpass: [Allpass; 4],
    allpass_four_tap: [Taps<4>; 4],
    four_tap_feedback: [f32; 4],
    lowpass: [Svf; 2],
    damping: [Svf; 2],
    predelay: Taps<1>,
    static_delay: [Taps<4>; 4],
    early: [Taps<8>; 2],
    sr: f32,
    predelay_time: f32,
    mix: f32,
    earlymix: f32,
    gain: f32,
    decay: f32,
    density1: f32,
    density2: f32,
    roomsize: f32,
    prev_left: f32,
    prev_right: f32,
}

impl Reverb {
    fn new() -> Self {
        let sr = 44100.0f32;
        let decay = ((0.9995f32 * 0.5) as f64 + 0.004) as f32;
        let mut r = Reverb {
            allpass: [Allpass::new(), Allpass::new(), Allpass::new(), Allpass::new()],
            allpass_four_tap: [Taps::new(), Taps::new(), Taps::new(), Taps::new()],
            four_tap_feedback: [0.5; 4],
            lowpass: [Svf::new(); 2],
            damping: [Svf::new(); 2],
            predelay: Taps::new(),
            static_delay: [Taps::new(), Taps::new(), Taps::new(), Taps::new()],
            early: [Taps::new(), Taps::new()],
            sr,
            predelay_time: (0.5 * 200.0 * (sr / 1000.0) as f64) as f32,
            mix: 0.0,
            earlymix: 0.0,
            gain: 0.0,
            decay,
            density1: ((0.995f32 * 0.5) as f64 + 0.0045) as f32,
            density2: (decay as f64 + 0.15) as f32,
            roomsize: (0.95 * 0.5 * 0.5 + 0.05) as f32,
            prev_left: 0.0,
            prev_right: 0.0,
        };
        r.reset();
        r
    }

    /// `x * m_samplerate * m_roomsize` in double, as upstream's length arguments.
    fn srr(&self, x: f64) -> f64 {
        x * self.sr as f64 * self.roomsize as f64
    }

    fn room_lengths(&mut self) {
        let l = [self.srr(0.020), self.srr(0.060), self.srr(0.030), self.srr(0.089)];
        for k in 0..4 {
            self.allpass_four_tap[k].set_length(l[k] as i64);
        }
        let t1 = [0.0, self.srr(0.006), self.srr(0.041), 0.0];
        let t3 = [0.0, self.srr(0.031), self.srr(0.011), 0.0];
        self.allpass_four_tap[1].set_index(t1);
        self.allpass_four_tap[3].set_index(t3);
        let l = [self.srr(0.15), self.srr(0.12), self.srr(0.14), self.srr(0.11)];
        for k in 0..4 {
            self.static_delay[k].set_length(l[k] as i64);
        }
        self.static_tap_indices();
    }

    fn static_tap_indices(&mut self) {
        let s = [
            [0.0, self.srr(0.067), self.srr(0.011), self.srr(0.121)],
            [0.0, self.srr(0.036), self.srr(0.089), 0.0],
            [0.0, self.srr(0.0089), self.srr(0.099), 0.0],
            [0.0, self.srr(0.067), self.srr(0.0041), 0.0],
        ];
        for k in 0..4 {
            self.static_delay[k].set_index(s[k]);
        }
    }

    fn set_roomsize(&mut self, roomsize: f32) {
        self.roomsize = (0.95 * roomsize as f64 * roomsize as f64 + 0.05) as f32;
        self.room_lengths();
    }
    fn set_predelay(&mut self, p: f32) {
        self.predelay_time = p * 200.0 * (self.sr / 1000.0);
        self.predelay.set_length(self.predelay_time as i64);
    }
    fn hz(&self, x: f32) -> f32 {
        ((x * self.sr) as f64 * 0.49 + 10.0) as f32
    }
    fn set_lowpass(&mut self, f: f32) {
        let hz = self.hz(f);
        self.lowpass[0].set_frequency(hz);
        self.lowpass[1].set_frequency(hz);
    }
    fn set_damping(&mut self, f: f32) {
        let hz = self.hz(f);
        self.damping[0].set_frequency(hz);
        self.damping[1].set_frequency(hz);
    }
    fn set_decay(&mut self, d: f32) {
        self.decay = ((0.9995f32 * d) as f64 + 0.004) as f32;
        self.density2 = (self.decay as f64 + 0.15) as f32;
        self.density2 = self.density2.clamp(0.25, 0.5);
        self.four_tap_feedback[1] = self.density2;
        self.four_tap_feedback[3] = self.density2;
    }
    fn set_density(&mut self, d: f32) {
        self.density1 = ((0.995f32 * d) as f64 + 0.0045) as f32;
        self.four_tap_feedback[0] = self.density1;
        self.four_tap_feedback[2] = self.density1;
    }

    fn reset(&mut self) {
        let sr = self.sr;
        for f in self.lowpass.iter_mut().chain(self.damping.iter_mut()) {
            f.set_sample_rate(sr);
            f.reset();
        }
        self.predelay.zero();
        self.predelay.set_length(self.predelay_time as i64);
        let lens = [0.0048, 0.0036, 0.0127, 0.0093];
        let fbs = [0.75, 0.75, 0.625, 0.625];
        for k in 0..4 {
            self.allpass[k].zero();
            self.allpass[k].set_length((lens[k] * sr as f64) as i32 as i64);
            self.allpass[k].feedback = fbs[k];
        }
        for t in self.allpass_four_tap.iter_mut() {
            t.zero();
        }
        let l = [self.srr(0.020), self.srr(0.060), self.srr(0.030), self.srr(0.089)];
        for k in 0..4 {
            self.allpass_four_tap[k].set_length(l[k] as i64);
        }
        self.four_tap_feedback = [self.density1, self.density2, self.density1, self.density2];
        self.allpass_four_tap[0].set_index([0.0; 4]);
        let t1 = [0.0, self.srr(0.006), self.srr(0.041), 0.0];
        self.allpass_four_tap[1].set_index(t1);
        self.allpass_four_tap[2].set_index([0.0; 4]);
        let t3 = [0.0, self.srr(0.031), self.srr(0.011), 0.0];
        self.allpass_four_tap[3].set_index(t3);
        for t in self.static_delay.iter_mut() {
            t.zero();
        }
        let l = [self.srr(0.15), self.srr(0.12), self.srr(0.14), self.srr(0.11)];
        for k in 0..4 {
            self.static_delay[k].set_length(l[k] as i64);
        }
        self.static_tap_indices();
        // (the shimmer/twisted second delay bank is not used by this module)
        let s = sr as f64;
        self.early[0].zero();
        self.early[1].zero();
        self.early[0].set_length((0.089 * s) as i64);
        self.early[0].set_index([0.0, 0.0199 * s, 0.0219 * s, 0.0354 * s, 0.0389 * s, 0.0414 * s, 0.0692 * s, 0.0]);
        self.early[1].set_length((0.069 * s) as i64);
        self.early[1].set_index([0.0, 0.0099 * s, 0.011 * s, 0.0182 * s, 0.0189 * s, 0.0213 * s, 0.0431 * s, 0.0]);
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.reset();
    }

    fn early_tap(&self, k: usize, i: usize) -> f64 {
        // upstream's switch: index 4 reads tap 4 again, 5..7 read taps 5..7
        let idx = if i >= 4 { i - 1 } else { i };
        self.early[k].get(idx) as f64
    }

    fn process(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let left = in_l;
        let right = in_r;
        let bl = self.lowpass[0].process(left);
        let br = self.lowpass[1].process(right);
        let bl64 = bl as f64;
        let br64 = br as f64;
        let er_l = {
            let d = self.early[0].delay((bl64 * 0.5 + br64 * 0.3) as f32) as f64;
            (d + self.early_tap(0, 2) * 0.6
                + self.early_tap(0, 3) * 0.4
                + self.early_tap(0, 4) * 0.3
                + self.early_tap(0, 5) * 0.3
                + self.early_tap(0, 6) * 0.1
                + self.early_tap(0, 7) * 0.1
                + (bl64 * 0.4 + br64 * 0.2) * 0.5) as f32
        };
        let er_r = {
            let d = self.early[1].delay((bl64 * 0.3 + br64 * 0.5) as f32) as f64;
            (d + self.early_tap(1, 2) * 0.6
                + self.early_tap(1, 3) * 0.4
                + self.early_tap(1, 4) * 0.3
                + self.early_tap(1, 5) * 0.3
                + self.early_tap(1, 6) * 0.1
                + self.early_tap(1, 7) * 0.1
                + (bl64 * 0.2 + br64 * 0.4) * 0.5) as f32
        };
        let pre = self.predelay.delay1((br + bl) * 0.5);
        let mut smeared = pre;
        for a in self.allpass.iter_mut() {
            smeared = a.process(smeared);
        }
        let fb = self.four_tap_feedback;
        let mut lt = self.allpass_four_tap[0].allpass(smeared + self.prev_right, fb[0]);
        lt = self.static_delay[0].delay(lt);
        lt = self.damping[0].process(lt);
        lt = self.allpass_four_tap[1].allpass(lt, fb[1]);
        lt = self.static_delay[1].delay(lt);
        let mut rt = self.allpass_four_tap[2].allpass(smeared + self.prev_left, fb[2]);
        rt = self.static_delay[2].delay(rt);
        rt = self.damping[1].process(rt);
        rt = self.allpass_four_tap[3].allpass(rt, fb[3]);
        rt = self.static_delay[3].delay(rt);
        self.prev_left = lt * self.decay;
        self.prev_right = rt * self.decay;

        let sd = |k: usize, i: usize| 0.6 * self.static_delay[k].get(i) as f64;
        let ap = |k: usize, i: usize| 0.6 * self.allpass_four_tap[k].get(i) as f64;
        let mut acc_l = (sd(2, 1) + sd(2, 2) - ap(3, 1) + sd(3, 1) - sd(0, 1) - ap(1, 1) - sd(1, 1)) as f32;
        let mut acc_r = (sd(0, 2) + sd(0, 3) - ap(1, 2) + sd(1, 2) - sd(2, 3) - ap(3, 2) - sd(3, 2)) as f32;
        acc_l = acc_l * self.earlymix + (1.0 - self.earlymix) * er_l;
        acc_r = acc_r * self.earlymix + (1.0 - self.earlymix) * er_r;
        let l = (left + self.mix * (acc_l - left)) * self.gain;
        let r = (right + self.mix * (acc_r - right)) * self.gain;
        (l, r)
    }
}

pub struct MVerb {
    verb: alloc::boxed::Box<Reverb>,
    mix: f32,
    predelay: f32,
    earlymix: f32,
    roomsize: f32,
    density: f32,
    filter: f32,
    decay: f32,
    damping: f32,
    gain: f32,
    sample_count: i64,
    frozen: bool,
    button: SchmittTrigger,
    sample_rate: f32,
    inited: bool,
}

impl Default for MVerb {
    fn default() -> Self {
        MVerb {
            verb: alloc::boxed::Box::new(Reverb::new()),
            mix: 0.5,
            predelay: 0.5,
            earlymix: 0.5,
            roomsize: 0.5,
            density: 0.5,
            filter: 0.5,
            decay: 0.5,
            damping: 0.5,
            gain: 0.5,
            sample_count: 0,
            frozen: false,
            button: SchmittTrigger::default(),
            sample_rate: 44100.0,
            inited: false,
        }
    }
}

impl MVerb {
    /// Upstream `initializelocal` (run by the constructor and on reset).
    fn initialize(&mut self, sr: f32) {
        self.sample_rate = sr;
        let v = &mut self.verb;
        v.set_sample_rate(sr);
        v.reset();
        v.mix = self.mix;
        v.set_predelay(self.predelay);
        v.earlymix = self.earlymix;
        v.gain = self.gain * 2.0;
        v.set_roomsize(self.roomsize);
        v.set_density(self.density);
        v.set_lowpass(self.filter);
        v.set_decay(self.decay);
        v.set_damping(self.damping);
        self.inited = true;
    }
}

impl RackModule for MVerb {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(0, 0), (1, 1)]
    }
    fn on_sample_rate_change(&mut self, sr: f32) {
        // the upstream constructor already ran initializelocal at the engine's rate
        if !self.inited {
            self.initialize(sr);
        }
        self.sample_rate = sr;
        self.verb.set_sample_rate(sr);
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        let sr = self.sample_rate;
        self.initialize(sr);
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if !self.inited {
            self.on_sample_rate_change(args.sample_rate);
        }
        self.sample_count += 1;
        if self.sample_count < 44100 {
            return;
        }
        let (mut in_l, mut in_r) = (0.0, 0.0);
        if !self.frozen {
            let old = [self.mix, self.predelay, self.earlymix, self.roomsize, self.density, self.filter, self.decay, self.damping, self.gain];
            self.mix = io.params[id::MIX];
            self.predelay = io.params[id::PREDELAY];
            self.earlymix = io.params[id::EARLYMIX];
            self.roomsize = io.params[id::ROOMSIZE];
            self.density = io.params[id::DENSITY];
            self.filter = io.params[id::FILTER];
            self.decay = io.params[id::DECAY];
            self.damping = io.params[id::DAMP];
            self.gain = io.params[id::GAIN];
            let (lc, rc) = (io.inputs[id::IN_L].is_connected(), io.inputs[id::IN_R].is_connected());
            if lc && !rc {
                in_l = io.inputs[id::IN_L].voltage_sum();
                in_r = in_l;
            } else if !lc && rc {
                in_l = io.inputs[id::IN_R].voltage_sum();
                in_r = in_l;
            } else if lc && rc {
                in_l = io.inputs[id::IN_L].voltage_sum();
                in_r = io.inputs[id::IN_R].voltage_sum();
            }
            let v = &mut self.verb;
            if old[0] != self.mix {
                v.mix = self.mix;
            }
            if old[1] != self.predelay {
                v.set_predelay(self.predelay);
            }
            if old[2] != self.earlymix {
                v.earlymix = self.earlymix;
            }
            if old[3] != self.roomsize {
                v.set_roomsize(self.roomsize);
            }
            if old[4] != self.density {
                v.set_density(self.density);
            }
            if old[5] != self.filter {
                v.set_lowpass(self.filter);
            }
            if old[6] != self.decay {
                v.set_decay(self.decay);
            }
            if old[7] != self.damping {
                v.set_damping(self.damping);
            }
            if old[8] != self.gain {
                v.gain = self.gain * 2.0;
            }
        }
        let trig = io.params[id::FREEZE] + if io.inputs[id::IN_FREEZE].voltages[0] > 1.0 { 1.0 } else { 0.0 };
        if self.button.process(trig) {
            self.frozen = !self.frozen;
            let damp = if self.frozen { MAX_FEEDBACK } else { self.damping };
            self.verb.set_damping(damp);
            let decay = if self.frozen { MAX_FEEDBACK } else { self.decay };
            self.verb.set_decay(decay);
        }
        io.lights[0] = if self.frozen { 1.0 } else { 0.0 };
        let (l, r) = if !self.frozen { self.verb.process(in_l, in_r) } else { self.verb.process(0.0, 0.0) };
        io.outputs[0].voltages[0] = l;
        io.outputs[1].voltages[0] = r;
    }
}
