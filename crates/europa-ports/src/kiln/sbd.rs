// SPDX-License-Identifier: GPL-3.0-or-later
//! Kiln Synth Kick: port of WSTD-Drums / DrumKit `SyntheticBassDrum` (CC0-1.0). A sine or
//! square body with a pitch envelope, a sub-octave square, drive and a pink-noise click.
//! Upstream seeds the click noise from the system; ours uses a fixed seed so renders repeat.

use super::{EarAdsr, Lfo, PinkNoise, Cv, WSTD};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

mod id {
    pub const PITCH: usize = 0;
    pub const PITCH_DECAY: usize = 1;
    pub const AMP_DECAY: usize = 2;
    pub const SUBOCT_MIX: usize = 3;
    pub const DRIVE: usize = 4;
    pub const CLICK: usize = 5;
    pub const SUBOCT: usize = 6;
    pub const WAVE: usize = 7;
    pub const IN_GATE: usize = 0;
    pub const IN_PITCH: usize = 1;
    pub const IN_PITCH_DECAY: usize = 2;
    pub const IN_AMP_DECAY: usize = 3;
}

const BASE_FREQ: f32 = 60.0;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.kiln.synth_kick",
    name: "Kiln Synth Kick",
    family: "Kiln",
    description: "Synthesised kick: sine or square body, pitch sweep, sub octave, drive and noise click",
    tags: &["drum", "kick"],
    hp: 6,
    params: &[
        ParamSpec::knob("Pitch", -5.0, 5.0, 0.0),
        ParamSpec::knob("Pitch decay", -0.2, 1.2, 0.5).unit(" s", 0.0, 1.0, 0.0),
        ParamSpec::knob("Amp decay", -5.0, 5.0, 0.0).unit(" s", 0.0, 1.0, 0.0),
        ParamSpec::knob("Sub mix", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Drive", 0.0, 10.0, 5.0),
        ParamSpec::knob("Click level", 0.0, 2.5, 1.25).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::switch("Sub octave", 0.0, 2.0, 0.0, &["0", "-1", "-2"]),
        ParamSpec::switch("Wave", 0.0, 1.0, 1.0, &["Square", "Sine"]),
    ],
    inputs: &["Gate", "Pitch CV", "Pitch decay CV", "Amp decay CV"],
    outputs: &["Out"],
    lights: 0,
    origin: Origin { model: "SyntheticBassDrum", ..WSTD },
};

pub struct Sbd {
    lfo: Lfo,
    sublfo: Lfo,
    freq_adsr: EarAdsr,
    amp_adsr: EarAdsr,
    noise: PinkNoise,
    cv: Cv,
    gate_count: u32,
    play_noise: bool,
}

impl Default for Sbd {
    fn default() -> Self {
        Sbd {
            lfo: Lfo::default(),
            sublfo: Lfo::default(),
            freq_adsr: EarAdsr::default(),
            amp_adsr: EarAdsr::default(),
            noise: PinkNoise::default(),
            cv: Cv::new(0.5),
            gate_count: 0,
            play_noise: false,
        }
    }
}

fn set_env(env: &mut EarAdsr, decay: f32, sr: f32) {
    env.set_attack_rate((0.01 * sr as f64) as f32);
    env.set_decay_rate(decay * sr);
    env.set_release_rate(sr);
    env.set_sustain_level(0.6);
}

impl RackModule for Sbd {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let sr = args.sample_rate;
        let mut noise_val = 0.0;
        let fcv = if io.inputs[id::IN_PITCH_DECAY].is_connected() { io.inputs[id::IN_PITCH_DECAY].voltages[0] } else { 0.0 };
        let fd = (io.params[id::PITCH_DECAY] + fcv).clamp(0.0, 2.2);
        set_env(&mut self.freq_adsr, fd, sr);
        let acv = if io.inputs[id::IN_AMP_DECAY].is_connected() { io.inputs[id::IN_AMP_DECAY].voltages[0] } else { 0.0 };
        let ad = (io.params[id::AMP_DECAY] + acv).clamp(0.0, 2.2);
        set_env(&mut self.amp_adsr, ad, sr);

        let freq = BASE_FREQ + 5.0 * (io.params[id::PITCH] + io.inputs[id::IN_PITCH].voltages[0]);
        let suboct = io.params[id::SUBOCT];
        self.lfo.set_frequency(freq);
        self.sublfo.set_frequency(freq / if suboct != 0.0 { suboct * 2.0 } else { 1.0 });

        self.cv.update(io.inputs[id::IN_GATE].voltages[0]);
        if self.cv.new_trigger() {
            self.gate_count = 0;
            self.freq_adsr.reset();
            self.amp_adsr.reset();
            self.freq_adsr.gate(true);
            self.amp_adsr.gate(true);
            self.play_noise = true;
        }
        self.gate_count = self.gate_count.wrapping_add(1);
        if self.gate_count as f32 >= sr / 44.0 {
            self.gate_count = 0;
            self.freq_adsr.gate(false);
            self.amp_adsr.gate(false);
        }
        if self.gate_count as f32 >= sr / 660.0 {
            self.play_noise = false;
        }

        self.lfo.step(args.sample_time);
        self.sublfo.step(args.sample_time);
        self.lfo.set_frequency(freq * (1.0 - self.freq_adsr.process()));
        let body = if io.params[id::WAVE] != 0.0 { self.lfo.sin() } else { self.lfo.sqr() };
        let sub = self.sublfo.sqr();
        let mix = io.params[id::SUBOCT_MIX];
        let mut mixed = sub * mix + (1.0 - mix) * body;
        let drive = io.params[id::DRIVE];
        if self.play_noise {
            noise_val = self.noise.step_value() * io.params[id::CLICK];
        }
        mixed += noise_val;
        io.outputs[0].voltages[0] = ((mixed * self.amp_adsr.process()) * drive).clamp(-5.0, 5.0);
    }
}
