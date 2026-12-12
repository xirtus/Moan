// SPDX-License-Identifier: GPL-3.0-or-later
//! Tide Poly: port of stocaudio `Polydelay` (GPL-3.0-or-later, (c) Alessandro Petrone,
//! https://github.com/aptrn/stocaudio-modules). A polyphonic stereo tape-style delay: each
//! poly channel gets its own echo, and Spread pushes the channels' delay times apart.
//! Upstream quirks are kept: the right output's dry signal is the left input, the right time
//! CV is not scaled by 1/10, and the outputs hold their last value while the resampler fills.

use alloc::boxed::Box;

use crate::dsp::ringbuffer::DoubleRingBuffer;
use crate::dsp::src_sinc::{SincMono, SrcData};
use crate::dsp::{powf_std, rescale};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const HISTORY_SIZE: usize = 1 << 21;

mod id {
    pub const TIME: usize = 0;
    pub const TIMEL_CV: usize = 1;
    pub const TIMER_CV: usize = 2;
    pub const SPREAD: usize = 3;
    pub const MIX: usize = 4;
    pub const FEED: usize = 5;
    pub const MIX_CV: usize = 6;
    pub const FEED_CV: usize = 7;
    pub const IN_L: usize = 0;
    pub const IN_R: usize = 1;
    pub const IN_TIMEL: usize = 2;
    pub const IN_TIMER: usize = 3;
    pub const IN_MIX: usize = 4;
    pub const IN_FEED: usize = 5;
    pub const OUT_L: usize = 0;
    pub const OUT_R: usize = 1;
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.tide.poly",
    name: "Tide Poly",
    family: "Tide",
    description: "Polyphonic stereo tape delay: one echo per poly voice, with spread between the voices' delay times",
    tags: &["delay", "effect", "polyphonic", "stereo"],
    hp: 6,
    params: &[
        ParamSpec::knob("Delay time", 0.0, 1.0, 0.5),
        ParamSpec::knob("Time CV amount left", -1.0, 1.0, 0.0),
        ParamSpec::knob("Time CV amount right", -1.0, 1.0, 0.0),
        ParamSpec::knob("Poly time spread", 0.0, 1.0, 0.0),
        ParamSpec::knob("Dry/wet", 0.0, 1.0, 0.5),
        ParamSpec::knob("Feedback", -1.0, 1.0, 0.0),
        ParamSpec::knob("Dry/wet CV amount", -1.0, 1.0, 0.0),
        ParamSpec::knob("Feedback CV amount", -1.0, 1.0, 0.0),
    ],
    inputs: &["Left", "Right", "Time CV left", "Time CV right", "Dry/wet CV", "Feedback CV"],
    outputs: &["Left", "Right"],
    lights: 0,
    origin: Origin { plugin: "stocaudio", model: "Polydelay", license: "GPL-3.0-or-later", copyright: "Copyright (c) Alessandro Petrone" },
};

struct Line {
    history: DoubleRingBuffer,
    out: DoubleRingBuffer,
    src: SincMono,
    last: f32,
}

impl Line {
    fn new() -> Self {
        Line { history: DoubleRingBuffer::new(HISTORY_SIZE, 16), out: DoubleRingBuffer::new(16, 16), src: SincMono::new(), last: 0.0 }
    }

    /// One sample of upstream's per-channel loop body. Returns the wet sample if one was ready.
    fn step(&mut self, input: f32, delay_param: f32, spread: f32, c: usize, sample_rate: f32) -> Option<f32> {
        let mut delay = delay_param.clamp(0.0, 1.0);
        delay = (1e-3 * libm::pow(10.0f32 as f64 / 1e-3, delay as f64)) as f32;
        delay += rescale(spread, 0.0, 1.0, 0.0, delay) * c as f32;
        let index = libm::roundf(delay * sample_rate);
        if !self.history.full() {
            self.history.push(input);
        }
        let consume = index - self.history.size() as f32;
        if self.out.empty() {
            let mut ratio = 1.0f64;
            if consume.abs() >= 16.0 {
                ratio = powf_std(10.0, (consume / 10000.0).clamp(-1.0, 1.0)) as f64;
            }
            let n_in = self.history.size().min(16);
            let cap = self.out.capacity();
            let mut data_in = [0.0f32; 16];
            data_in[..n_in].copy_from_slice(&self.history.start_data()[..n_in]);
            let out = &mut self.out.end_data()[..cap];
            let mut d = SrcData { data_in: &data_in[..n_in], data_out: out, src_ratio: ratio, end_of_input: false, input_frames_used: 0, output_frames_gen: 0 };
            self.src.process(&mut d);
            let (used, gen) = (d.input_frames_used, d.output_frames_gen);
            self.history.start_incr(used);
            self.out.end_incr(gen);
        }
        let mut wet = None;
        if !self.out.empty() {
            wet = Some(self.out.shift());
        }
        self.last = wet.unwrap_or(0.0);
        wet
    }
}

/// Lines are allocated the first time a channel is used (8 MB each).
#[derive(Default)]
pub struct Polydelay {
    left: [Option<Box<Line>>; 16],
    right: [Option<Box<Line>>; 16],
}

fn line(slot: &mut Option<Box<Line>>) -> &mut Line {
    slot.get_or_insert_with(|| Box::new(Line::new()))
}

impl RackModule for Polydelay {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[id::IN_L].channels();
        io.outputs[id::OUT_L].set_channels(channels);
        let stereo = io.inputs[id::IN_R].is_connected();
        if stereo {
            let n = io.inputs[id::IN_R].channels();
            io.outputs[id::OUT_R].set_channels(n);
        } else {
            io.outputs[id::OUT_R].set_channels(channels);
        }
        let spread = io.params[id::SPREAD];
        let mix = (io.params[id::MIX] + io.params[id::MIX_CV] * io.inputs[id::IN_MIX].voltages[0]).clamp(0.0, 1.0);

        for c in 0..channels {
            let feedback = io.params[id::FEED] + io.params[id::FEED_CV] * io.inputs[id::IN_FEED].poly_voltage(c);
            let l = line(&mut self.left[c]);
            let input = io.inputs[id::IN_L].voltages[c] + l.last * feedback;
            let modulation = if !io.inputs[id::IN_TIMEL].is_connected() {
                io.params[id::TIMEL_CV] * 0.5
            } else {
                io.params[id::TIMEL_CV] * (io.inputs[id::IN_TIMEL].poly_voltage(c) / 10.0)
            };
            if let Some(wet) = l.step(input, io.params[id::TIME] + modulation, spread, c, args.sample_rate) {
                let proc = io.inputs[id::IN_L].voltages[c] * (1.0 - mix) + wet * mix;
                io.outputs[id::OUT_L].set_voltage(proc, c);
            }
        }
        for c in 0..channels {
            let feedback = io.params[id::FEED] + io.params[id::FEED_CV] * io.inputs[id::IN_FEED].voltages[c];
            let r = line(&mut self.right[c]);
            let src = if stereo { id::IN_R } else { id::IN_L };
            let input = io.inputs[src].voltages[c] + r.last * feedback;
            let modulation = if !io.inputs[id::IN_TIMER].is_connected() {
                io.params[id::TIMER_CV] * 0.5
            } else {
                io.params[id::TIMER_CV] * io.inputs[id::IN_TIMER].voltages[c]
            };
            if let Some(wet) = r.step(input, io.params[id::TIME] + modulation, spread, c, args.sample_rate) {
                let proc = io.inputs[id::IN_L].voltages[c] * (1.0 - mix) + wet * mix;
                io.outputs[id::OUT_R].set_voltage(proc, c);
            }
        }
    }
}
