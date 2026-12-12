// SPDX-License-Identifier: GPL-3.0-or-later
//! Kiln Bass Kick: port of WSTD-Drums / DrumKit `MarionetteBass` (CC0-1.0). A sampled kick
//! blended with a sine at the sample's pitch and a sub-octave sine/square, with pitch and amp
//! envelopes (or external envelope inputs). Kept from upstream: the decay-direction switches
//! are read from the decay knobs, and the envelope output is never driven.

use super::samples::KICK;
use super::{cvtt, param_value, Cv, Envelope, Lfo, SampleCtx, WSTD};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

mod id {
    pub const PITCH_DECAY: usize = 0;
    pub const PITCH_SUSTAIN: usize = 1;
    pub const PITCH_RELEASE: usize = 2;
    pub const AMP_DECAY: usize = 4;
    pub const AMP_SUSTAIN: usize = 5;
    pub const AMP_RELEASE: usize = 6;
    pub const BLEND: usize = 8;
    pub const TUNE: usize = 9;
    pub const SUBOCT_MIX: usize = 10;
    pub const SUBOCT_WAVE: usize = 11;
    pub const SUBOCT_OCT: usize = 12;
    pub const KICK: usize = 13;
    pub const IN_GATE: usize = 0;
    pub const IN_PITCH_ENV: usize = 1;
    pub const IN_PITCH_DECAY: usize = 2;
    pub const IN_PITCH_SUSTAIN: usize = 3;
    pub const IN_PITCH_RELEASE: usize = 4;
    pub const IN_AMP_ENV: usize = 5;
    pub const IN_AMP_DECAY: usize = 7;
    pub const IN_AMP_SUSTAIN: usize = 8;
    pub const IN_AMP_RELEASE: usize = 9;
    pub const IN_BLEND: usize = 10;
    pub const IN_TUNE: usize = 11;
    pub const IN_SUBOCT_MIX: usize = 12;
    pub const IN_SUBOCT_WAVE: usize = 13;
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.kiln.bass_kick",
    name: "Kiln Bass Kick",
    family: "Kiln",
    description: "Sampled kick blended with a tuned sine and a sub octave, with pitch and amp envelopes",
    tags: &["drum", "kick"],
    hp: 12,
    params: &[
        ParamSpec::knob("Pitch decay", 0.1, 2.2, 0.4).unit(" s", 0.0, 1.0, 0.0),
        ParamSpec::knob("Pitch sustain", 0.1, 0.9, 0.2),
        ParamSpec::knob("Pitch release", 0.1, 2.9, 0.3).unit(" s", 0.0, 1.0, 0.0),
        ParamSpec::switch("Pitch decay direction", 0.0, 1.0, 0.0, &["Down", "Up"]),
        ParamSpec::knob("Amp decay", 0.1, 2.2, 0.4).unit(" s", 0.0, 1.0, 0.0),
        ParamSpec::knob("Amp sustain", 0.1, 0.9, 0.5),
        ParamSpec::knob("Amp release", 0.1, 2.9, 0.4).unit(" s", 0.0, 1.0, 0.0),
        ParamSpec::switch("Amp decay direction", 0.0, 1.0, 0.0, &["Down", "Up"]),
        ParamSpec::knob("Blend", 0.0, 10.0, 5.0).unit("%", 0.0, 10.0, 0.0),
        ParamSpec::knob("Tune", 0.2, 1.8, 1.0),
        ParamSpec::knob("Sub mix", 0.0, 5.0, 2.5).unit("%", 0.0, 10.0, 0.0),
        ParamSpec::knob("Sub square/sine", 0.0, 10.0, 5.0),
        ParamSpec::switch("Sub octave", 0.0, 2.0, 1.0, &["0", "-1", "-2"]),
        ParamSpec::knob("Sample", 1.0, 2.0, 1.0).snapped(),
    ],
    inputs: &[
        "Gate",
        "Pitch envelope",
        "Pitch decay CV",
        "Pitch sustain CV",
        "Pitch release CV",
        "Amp envelope",
        "Amp attack CV",
        "Amp decay CV",
        "Amp sustain CV",
        "Amp release CV",
        "Blend CV",
        "Tune CV",
        "Sub mix CV",
        "Sub wave CV",
    ],
    outputs: &["Out", "Envelope"],
    lights: 0,
    origin: Origin { model: "MarionetteBass", ..WSTD },
};

pub struct Marionette {
    gate: Cv,
    freq_adsr: Envelope,
    amp_adsr: Envelope,
    ctx: SampleCtx,
    lfo: Lfo,
    sublfo: Lfo,
}

impl Default for Marionette {
    fn default() -> Self {
        let mut freq_adsr = Envelope::default();
        freq_adsr.release_curved = true;
        freq_adsr.decay_curved = true;
        let ctx = SampleCtx { pos: KICK[0].len() as f64 + 1.0, sample: Some(&KICK[0]) };
        Marionette { gate: Cv::new(0.5), freq_adsr, amp_adsr: Envelope::default(), ctx, lfo: Lfo::default(), sublfo: Lfo::default() }
    }
}

fn envelope(io: &ModuleIo, env: &mut Envelope, sr: f32, p: [usize; 3], i: [usize; 3]) -> f32 {
    let decay = param_value(io, p[0], i[0], 0.0, 2.2);
    let sustain = param_value(io, p[1], i[1], 0.1, 0.9);
    let release = param_value(io, p[2], i[2], 0.1, 2.9);
    env.set_attack_time(1.0);
    env.set_decay_time(decay * sr);
    env.set_release_time(release * sr);
    env.set_sustain_level(sustain);
    env.set_sustain_time(4400.0);
    let v = env.step();
    if io.params[p[0]] == 1.0 {
        1.0 - v
    } else {
        v
    }
}

impl RackModule for Marionette {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let sr = args.sample_rate;
        if io.inputs[id::IN_GATE].is_connected() {
            self.gate.update(io.inputs[id::IN_GATE].voltages[0]);
        }
        if self.gate.new_trigger() {
            self.freq_adsr.trigger();
            self.amp_adsr.trigger();
            self.ctx.reset();
        }
        let which = cvtt(io.params[id::KICK]) as u8;
        let sample = if which == 1 { &KICK[0] } else { &KICK[1] };
        self.ctx.sample = Some(sample);

        let step_value = if io.inputs[id::IN_PITCH_ENV].is_connected() {
            io.inputs[id::IN_PITCH_ENV].voltages[0] / 5.0
        } else {
            envelope(io, &mut self.freq_adsr, sr, [id::PITCH_DECAY, id::PITCH_SUSTAIN, id::PITCH_RELEASE], [id::IN_PITCH_DECAY, id::IN_PITCH_SUSTAIN, id::IN_PITCH_RELEASE])
        };
        let tune = param_value(io, id::TUNE, id::IN_TUNE, 0.2, 1.8);
        let sample_value = self.ctx.step(step_value * tune, sr);
        let volume = if io.inputs[id::IN_AMP_ENV].is_connected() {
            io.inputs[id::IN_AMP_ENV].voltages[0] / 5.0
        } else {
            envelope(io, &mut self.amp_adsr, sr, [id::AMP_DECAY, id::AMP_SUSTAIN, id::AMP_RELEASE], [id::IN_AMP_DECAY, id::IN_AMP_SUSTAIN, id::IN_AMP_RELEASE])
        };

        // subOctValue
        let sub_freq = sample.pitch * step_value * tune * 2.0;
        let suboct = io.params[id::SUBOCT_OCT];
        self.sublfo.set_frequency(sub_freq / if suboct != 0.0 { suboct * 2.0 } else { 1.0 });
        self.sublfo.step(args.sample_time);
        let sqr = self.sublfo.sqr();
        let sin = self.sublfo.sin();
        let blend = param_value(io, id::SUBOCT_WAVE, id::IN_SUBOCT_WAVE, 0.0, 10.0);
        let sub_value = (sin * (blend / 10.0) + sqr * (1.0 - blend / 10.0)) * volume;
        let sub_mix = param_value(io, id::SUBOCT_MIX, id::IN_SUBOCT_MIX, 0.0, 10.0);

        self.lfo.set_frequency(sample.pitch * step_value * 2.0 * tune);
        self.lfo.step(args.sample_time);
        let lfo_value = self.lfo.sin();
        let mix = param_value(io, id::BLEND, id::IN_BLEND, 0.0, 10.0);
        let blended = sample_value * (mix / 10.0) + lfo_value * (1.0 - mix / 10.0);
        let sub_blended = sub_value * (sub_mix / 10.0) + blended * (1.0 - sub_mix / 10.0);
        io.outputs[0].voltages[0] = sub_blended * 5.0 * volume;
    }
}
