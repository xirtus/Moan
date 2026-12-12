// SPDX-License-Identifier: GPL-3.0-or-later
//! Meridian addressable sequencers: ports of Bogaudio addressable_sequence and AddrSeq
//! (Copyright (C) 2021 Matt Demanett, GPL-3.0-or-later).

use super::base::{BgImpl, Ctx, NegativeTrigger, Trigger, MAX_CHANNELS};
use super::dsp::{self, f2i32, Timer};
use super::origin;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, Port, ProcessArgs};

#[cfg(feature = "std")]
type JMap = serde_json::Map<alloc::string::String, serde_json::Value>;

/// `AddressableSequenceModule` state.
pub struct AddressableSequence {
    pub poly_input_id: i64,
    pub clock_input_id: i64,
    pub select_input_id: i64,
    clock: [Trigger; MAX_CHANNELS],
    negative_clock: [NegativeTrigger; MAX_CHANNELS],
    reset: [Trigger; MAX_CHANNELS],
    select_trigger: [Trigger; MAX_CHANNELS],
    timer: [Timer; MAX_CHANNELS],
    step: [i32; MAX_CHANNELS],
    select: [f32; MAX_CHANNELS],
    pub select_on_clock: bool,
    pub triggered_select: bool,
    pub reverse_on_negative_clock: bool,
    pub wrap_select_at_steps: bool,
}

impl AddressableSequence {
    pub fn new(clock_input_id: usize, select_input_id: usize) -> Self {
        AddressableSequence {
            poly_input_id: clock_input_id as i64,
            clock_input_id: clock_input_id as i64,
            select_input_id: select_input_id as i64,
            clock: [Trigger::default(); MAX_CHANNELS],
            negative_clock: [NegativeTrigger::default(); MAX_CHANNELS],
            reset: [Trigger::default(); MAX_CHANNELS],
            select_trigger: [Trigger::default(); MAX_CHANNELS],
            timer: [Timer::default(); MAX_CHANNELS],
            step: [0; MAX_CHANNELS],
            select: [0.0; MAX_CHANNELS],
            select_on_clock: false,
            triggered_select: false,
            reverse_on_negative_clock: false,
            wrap_select_at_steps: false,
        }
    }
    pub fn reset(&mut self) {
        for i in 0..MAX_CHANNELS {
            self.step[i] = 0;
            self.select[i] = 0.0;
            self.clock[i].reset();
            self.negative_clock[i].reset();
            self.reset[i].reset();
            self.select_trigger[i].reset();
        }
    }
    pub fn sample_rate_change(&mut self, sr: f32) {
        for t in self.timer.iter_mut() {
            t.set_params(sr, 0.001);
        }
    }
    pub fn channels(&self, io: &ModuleIo) -> usize {
        if self.poly_input_id == self.select_input_id {
            io.inputs[self.select_input_id as usize].channels()
        } else {
            io.inputs[self.clock_input_id as usize].channels()
        }
    }
    #[cfg(feature = "std")]
    pub fn save(&self, root: &mut JMap) {
        root.insert("poly_input".into(), self.poly_input_id.into());
        root.insert("select_on_clock".into(), self.select_on_clock.into());
        root.insert("triggered_select".into(), self.triggered_select.into());
        root.insert("reverse_on_negative_clock".into(), self.reverse_on_negative_clock.into());
        root.insert("wrap_select_at_steps".into(), self.wrap_select_at_steps.into());
    }
    #[cfg(feature = "std")]
    pub fn load(&mut self, root: &serde_json::Value) {
        if let Some(v) = root.get("poly_input") {
            self.poly_input_id = dsp::json::int(v);
        }
        if let Some(v) = root.get("select_on_clock") {
            self.select_on_clock = v.as_bool() == Some(true);
        }
        if let Some(v) = root.get("triggered_select") {
            self.triggered_select = v.as_bool() == Some(true);
        }
        if let Some(v) = root.get("reverse_on_negative_clock") {
            self.reverse_on_negative_clock = v.as_bool() == Some(true);
        }
        if let Some(v) = root.get("wrap_select_at_steps") {
            self.wrap_select_at_steps = v.as_bool() == Some(true);
        }
    }

    /// `nextStep`.
    #[allow(clippy::too_many_arguments)]
    pub fn next_step(&mut self, c: usize, reset_input: Option<&Port>, clock_input: &Port, steps_param: Option<f32>, direction_param: f32, select_param: Option<f32>, select_input: &Port, n: i32) -> i32 {
        let mut reset = false;
        if let Some(r) = reset_input {
            reset = self.reset[c].process(r.poly_voltage(c));
            if reset {
                self.timer[c].reset();
            }
        }
        let timer = self.timer[c].next();
        let clock_voltage = clock_input.poly_voltage(c);
        let clock = self.clock[c].process(clock_voltage) && !timer;
        let negative_clock = self.negative_clock[c].process(clock_voltage) && self.reverse_on_negative_clock && !timer && !clock;

        let mut steps = n;
        if let Some(sp) = steps_param {
            let mut s = dsp::clamp(sp, 1.0, 8.0);
            s -= 1.0;
            s /= 7.0;
            s *= (n - 1) as f32;
            s += 1.0;
            steps = f2i32(s);
        }
        let reverse = 1 - 2 * (direction_param == 0.0) as i32;
        self.step[c] = (self.step[c] + reverse * clock as i32 + -reverse * negative_clock as i32) % steps;
        self.step[c] += (self.step[c] < 0) as i32 * steps;
        self.step[c] -= self.step[c] * reset as i32;

        let mut select = n as f32;
        if let Some(sp) = select_param {
            let s = dsp::clamp(sp, 0.0, 7.0) / 7.0;
            select = s * (n - 1) as f32;
        }
        if self.triggered_select {
            if self.select_trigger[c].process(select_input.poly_voltage(c)) {
                self.select[c] = ((1 + f2i32(self.select[c])) % (f2i32(select) + 1)) as f32;
            }
            self.select[c] -= self.select[c] * reset as u8 as f32;
        } else {
            select += (dsp::clamp(select_input.poly_voltage(c), -9.99, 9.99) / 10.0) * n as f32;
            if !self.select_on_clock || clock {
                self.select[c] = select;
            }
        }
        let s = (self.step[c] + f2i32(self.select[c])) % if self.wrap_select_at_steps { steps } else { n };
        if s < 0 {
            n + s
        } else {
            s
        }
    }
    pub fn set_step(&mut self, c: usize, i: i32, n: i32) -> i32 {
        self.step[c] = i % n;
        self.step[c]
    }
}

// ------------------------------------------------------------------------------------------------
// AddrSeq

pub static ADDRSEQ_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.addrseq",
    name: "Meridian Address Sequencer",
    family: "Meridian",
    description: "8-step voltage sequencer with clock, reset and addressable step select",
    tags: &["sequencer", "poly"],
    hp: 6,
    params: &[
        ParamSpec::knob("Steps", 1.0, 8.0, 8.0),
        ParamSpec::switch("Direction", 0.0, 1.0, 1.0, &["Reverse", "Forward"]),
        ParamSpec::knob("Select step", 0.0, 7.0, 0.0),
        ParamSpec::knob("Step 1", -1.0, 1.0, 0.0).unit(" V", 0.0, 10.0, 0.0),
        ParamSpec::knob("Step 2", -1.0, 1.0, 0.0).unit(" V", 0.0, 10.0, 0.0),
        ParamSpec::knob("Step 3", -1.0, 1.0, 0.0).unit(" V", 0.0, 10.0, 0.0),
        ParamSpec::knob("Step 4", -1.0, 1.0, 0.0).unit(" V", 0.0, 10.0, 0.0),
        ParamSpec::knob("Step 5", -1.0, 1.0, 0.0).unit(" V", 0.0, 10.0, 0.0),
        ParamSpec::knob("Step 6", -1.0, 1.0, 0.0).unit(" V", 0.0, 10.0, 0.0),
        ParamSpec::knob("Step 7", -1.0, 1.0, 0.0).unit(" V", 0.0, 10.0, 0.0),
        ParamSpec::knob("Step 8", -1.0, 1.0, 0.0).unit(" V", 0.0, 10.0, 0.0),
    ],
    inputs: &["Clock", "Reset", "Select CV"],
    outputs: &["Sequence"],
    lights: 8,
    origin: origin("Bogaudio-AddrSeq"),
};

pub struct AddrSeqM {
    seq: AddressableSequence,
    pub range_offset: f32,
    pub range_scale: f32,
    light_sum: [f32; 8],
}

impl Default for AddrSeqM {
    fn default() -> Self {
        AddrSeqM { seq: AddressableSequence::new(0, 2), range_offset: 0.0, range_scale: 10.0, light_sum: [0.0; 8] }
    }
}

impl BgImpl for AddrSeqM {
    fn spec(&self) -> &'static ModuleSpec {
        &ADDRSEQ_SPEC
    }
    fn reset(&mut self, _ctx: &Ctx, _io: &mut ModuleIo) {
        self.seq.reset();
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        self.seq.sample_rate_change(ctx.sample_rate);
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        self.seq.channels(io)
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs, c: usize) {
        const N: i32 = 8;
        if c == 0 {
            self.light_sum = [0.0; 8];
        }
        let (steps_p, dir_p, sel_p) = (io.params[0], io.params[1], io.params[2]);
        let step = self.seq.next_step(c, Some(&io.inputs[1]), &io.inputs[0], Some(steps_p), dir_p, Some(sel_p), &io.inputs[2], N) as usize;
        let mut out = io.params[3 + step];
        out += self.range_offset;
        out *= self.range_scale;
        io.outputs[0].set_channels(ctx.channels);
        io.outputs[0].set_voltage(out, c);
        self.light_sum[step] += 1.0;
        if c == ctx.channels - 1 {
            for i in 0..8 {
                io.lights[i] = self.light_sum[i] * ctx.inverse_channels;
            }
        }
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        self.seq.save(root);
        root.insert("range_offset".into(), (self.range_offset as f64).into());
        root.insert("range_scale".into(), (self.range_scale as f64).into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        self.seq.load(root);
        if let Some(v) = root.get("range_offset") {
            self.range_offset = dsp::json::real(v);
        }
        if let Some(v) = root.get("range_scale") {
            self.range_scale = dsp::json::real(v);
        }
    }
}
