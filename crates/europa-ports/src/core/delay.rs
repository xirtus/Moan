// SPDX-License-Identifier: GPL-3.0-or-later
//! Core Delay: port of VCV Fundamental `Delay` 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).
//! Tape-style delay: changing the time re-pitches the echoes (a sinc resampler reads the
//! history at a variable rate), with feedback, tone tilt, mix and clock sync.

use crate::dsp::ringbuffer::DoubleRingBuffer;
use crate::dsp::src_sinc::{SincMono, SrcData};
use crate::dsp::{crossfade, exp2_taylor5, powf_std, RcFilter, SchmittTrigger, Timer};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

mod id {
    pub const TIME: usize = 0;
    pub const FEEDBACK: usize = 1;
    pub const TONE: usize = 2;
    pub const MIX: usize = 3;
    pub const TIME_CV: usize = 4;
    pub const FEEDBACK_CV: usize = 5;
    pub const TONE_CV: usize = 6;
    pub const MIX_CV: usize = 7;
    pub const IN_TIME: usize = 0;
    pub const IN_FEEDBACK: usize = 1;
    pub const IN_TONE: usize = 2;
    pub const IN_MIX: usize = 3;
    pub const IN: usize = 4;
    pub const IN_CLOCK: usize = 5;
    pub const OUT_MIX: usize = 0;
    pub const OUT_WET: usize = 1;
}

const HISTORY_SIZE: usize = 1 << 21;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.delay",
    name: "Core Delay",
    family: "Core",
    description: "Tape-style delay (time changes re-pitch the echoes) with feedback, tone and clock sync",
    tags: &["delay", "effect"],
    hp: 9,
    params: &[
        // log10(1 ms * 1000) / 4 .. log10(10 s * 1000) / 4, default log10(500) / 4
        ParamSpec::knob("Time", 0.0, 1.0, 0.674_742_5).unit(" s", 10.0 / 1e-3, 1e-3, 0.0),
        ParamSpec::knob("Feedback", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Tone", 0.0, 1.0, 0.5).unit("%", 0.0, 200.0, -100.0),
        ParamSpec::knob("Mix", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Time CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Feedback CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Tone CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Mix CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &["Time", "Feedback", "Tone", "Mix", "Audio", "Clock"],
    outputs: &["Mix", "Wet"],
    lights: 1,
    origin: Origin { model: "Delay", ..FUNDAMENTAL },
};

pub struct Delay {
    history: DoubleRingBuffer,
    out_buffer: DoubleRingBuffer,
    src: SincMono,
    last_wet: f32,
    lowpass: RcFilter,
    highpass: RcFilter,
    clock_freq: f32,
    clock_timer: Timer,
    clock_trigger: SchmittTrigger,
    clock_phase: f32,
}

impl Default for Delay {
    fn default() -> Self {
        Delay {
            history: DoubleRingBuffer::new(HISTORY_SIZE, 16),
            out_buffer: DoubleRingBuffer::new(16, 16),
            src: SincMono::new(),
            last_wet: 0.0,
            lowpass: RcFilter::default(),
            highpass: RcFilter::default(),
            clock_freq: 1.0,
            clock_timer: Timer::default(),
            clock_trigger: SchmittTrigger::default(),
            clock_phase: 0.0,
        }
    }
}

impl RackModule for Delay {
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(4, 1), (4, 0)]
    }
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn params_from_json_prelude(&mut self, io: &mut ModuleIo) {
        io.params[id::FEEDBACK_CV] = 1.0;
        io.params[id::TONE_CV] = 1.0;
        io.params[id::MIX_CV] = 1.0;
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if io.inputs[id::IN_CLOCK].is_connected() {
            self.clock_timer.process(args.sample_time);
            if self.clock_trigger.process_th(io.inputs[id::IN_CLOCK].voltages[0], 0.1, 2.0) {
                let f = 1.0 / self.clock_timer.time;
                self.clock_timer.reset();
                if (0.001..=1000.0).contains(&f) {
                    self.clock_freq = f;
                }
            }
        } else {
            self.clock_freq = 2.0;
        }

        let input = io.inputs[id::IN].voltage_sum();
        let feedback = (io.params[id::FEEDBACK] + io.inputs[id::IN_FEEDBACK].voltages[0] / 10.0 * io.params[id::FEEDBACK_CV]).clamp(0.0, 1.0);
        let dry = input + self.last_wet * feedback;

        // log2(1000) - log2(10000) * time
        let mut pitch = 9.965_784 - 13.287_712 * io.params[id::TIME];
        pitch += io.inputs[id::IN_TIME].voltages[0] * io.params[id::TIME_CV];
        let freq = self.clock_freq / 2.0 * exp2_taylor5(pitch);
        let mut index = args.sample_rate / freq;
        index -= 16.0 + 4.0;
        index = index.clamp(2.0, (HISTORY_SIZE - 1) as f32);

        if !self.history.full() {
            self.history.push(dry);
        }
        if self.out_buffer.empty() {
            let consume = index - self.history.size() as f32;
            let ratio = powf_std(4.0, (consume / 10000.0).clamp(-1.0, 1.0)) as f64;
            let n_in = self.history.size().min(16);
            let cap = self.out_buffer.capacity();
            let mut data_in = [0.0f32; 16];
            data_in[..n_in].copy_from_slice(&self.history.start_data()[..n_in]);
            let out = &mut self.out_buffer.end_data()[..cap];
            let mut d = SrcData {
                data_in: &data_in[..n_in],
                data_out: out,
                src_ratio: ratio,
                end_of_input: false,
                input_frames_used: 0,
                output_frames_gen: 0,
            };
            self.src.process(&mut d);
            let (used, gen) = (d.input_frames_used, d.output_frames_gen);
            self.history.start_incr(used);
            self.out_buffer.end_incr(gen);
        }
        let mut wet = 0.0;
        if !self.out_buffer.empty() {
            wet = self.out_buffer.shift();
        }
        wet = wet.clamp(-100.0, 100.0);

        let color = (io.params[id::TONE] + io.inputs[id::IN_TONE].voltages[0] / 10.0 * io.params[id::TONE_CV]).clamp(0.0, 1.0);
        let color_freq = powf_std(100.0, 2.0 * color - 1.0);
        let lp_freq = (20000.0 * color_freq).clamp(20.0, 20000.0);
        self.lowpass.set_cutoff_freq(lp_freq / args.sample_rate);
        self.lowpass.process(wet);
        wet = self.lowpass.lowpass();
        let hp_freq = (20.0 * color_freq).clamp(20.0, 20000.0);
        // upstream sets this one in radians (setCutoff), not as a frequency ratio
        self.highpass.set_cutoff(hp_freq / args.sample_rate);
        self.highpass.process(wet);
        wet = self.highpass.highpass();
        io.outputs[id::OUT_WET].voltages[0] = wet;
        self.last_wet = wet;

        let mix = (io.params[id::MIX] + io.inputs[id::IN_MIX].voltages[0] / 10.0 * io.params[id::MIX_CV]).clamp(0.0, 1.0);
        io.outputs[id::OUT_MIX].voltages[0] = crossfade(input, wet, mix);

        self.clock_phase += freq * args.sample_time;
        if self.clock_phase >= 1.0 {
            self.clock_phase -= 1.0;
            io.lights[0] = 1.0;
        } else {
            io.set_smooth_light(0, 0.0, args.sample_time);
        }
    }
}
