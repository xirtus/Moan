//! Native Studio adapter for docs/monolith. Preserve the public plug-in parameter
//! prefix. Extra controls address the existing Monolith preset, steps and cables.
use super::{ParamSpec as Spec, PresetMeta, SympEvent, SympInstrument};
use symp_dsp::semimod::*;

pub(super) struct Studio(pub SympMonolithEngine);

const SOURCES: [PatchSrc; 16] = {
    use PatchSrc::*;
    [
        None, Osc1, Osc2, Osc3, Osc4, Lfo, SampleHold, FilterEnv, AmpEnv, Noise, SeqPitch, SeqVel,
        KeyTrack, Velocity, ModWheel, Filter1Out,
    ]
};
const DESTS: [PatchDst; 16] = {
    use PatchDst::*;
    [
        None, Osc1Pitch, Osc2Pitch, Osc3Pitch, Osc4Pitch, Osc2Fm, Pwm, Cutoff1, Cutoff2, Resonance,
        MixDrive, DelayTime, DelayFbk, SpringMix, VcaAmp, Pan,
    ]
};
const WAVES: [MonolithWave; 4] = [
    MonolithWave::Triangle,
    MonolithWave::Sawtooth,
    MonolithWave::Square,
    MonolithWave::Pulse,
];
const LFOS: [LfoWave; 4] = [
    LfoWave::Triangle,
    LfoWave::Sawtooth,
    LfoWave::Square,
    LfoWave::SampleHold,
];
const SPECS: [Spec; 96] = {
    let mut a = [MONOLITH_PARAM_SPECS[0]; 96];
    let mut i = 0;
    while i < 32 {
        a[i] = MONOLITH_PARAM_SPECS[i];
        i += 1
    }
    i = 0;
    while i < 8 {
        let cable = [
            "Cable 1", "Cable 2", "Cable 3", "Cable 4", "Cable 5", "Cable 6", "Cable 7", "Cable 8",
        ][i];
        let step = [
            "Step 1", "Step 2", "Step 3", "Step 4", "Step 5", "Step 6", "Step 7", "Step 8",
        ][i];
        let k = 32 + 3 * i;
        a[k] = Spec::new(k as u32, "Source", cable, 0., 15., 0., "", true);
        a[k + 1] = Spec::new(k as u32 + 1, "Destination", cable, 0., 15., 0., "", true);
        a[k + 2] = Spec::new(k as u32 + 2, "Amount", cable, -1., 1., 0., "", false);
        a[56 + i] = Spec::new(56 + i as u32, "Pitch", step, -24., 24., 0., "st", false);
        a[64 + i] = Spec::new(64 + i as u32, "Velocity", step, 0., 1., 0.8, "", false);
        if i < 4 {
            let osc = [
                "Oscillator 1",
                "Oscillator 2",
                "Oscillator 3",
                "Oscillator 4",
            ][i];
            a[72 + i] = Spec::new(72 + i as u32, "Waveform", osc, 0., 3., 1., "", true);
            a[76 + i] = Spec::new(76 + i as u32, "Octave", osc, -2., 1., -1., "", true);
        }
        i += 1;
    }
    a[80] = Spec::new(80, "Osc 1 Detune", "Osc", -12., 12., 0., "st", false);
    a[81] = Spec::new(81, "LFO Wave", "Mod", 0., 3., 0., "", true);
    a[82] = Spec::new(82, "LFO to Pitch", "Mod", 0., 12., 0., "st", false);
    a[83] = Spec::new(83, "LFO to PWM", "Mod", 0., 1., 0., "", false);
    a[84] = Spec::new(84, "Filter Sustain", "Env", 0., 1., 0.5, "", false);
    a[85] = Spec::new(85, "Filter Release", "Env", 0.005, 6., 0.35, "s", false);
    a[86] = Spec::new(86, "Amp Decay", "Env", 0.005, 5., 0.32, "s", false);
    a[87] = Spec::new(87, "Amp Sustain", "Env", 0., 1., 0.8, "", false);
    a[88] = Spec::new(88, "BBD Feedback", "FX", 0., 0.97, 0.35, "", false);
    a[89] = Spec::new(89, "BBD Tone", "FX", 100., 18000., 3200., "Hz", false);
    a[90] = Spec::new(90, "BBD Mode", "FX", 0., 1., 0., "", true);
    a[91] = Spec::new(91, "Spring Decay", "FX", 0., 1., 0.55, "", false);
    a[92] = Spec::new(92, "Main Volume", "Output", 0., 1.25, 0.72, "", false);
    a[93] = Spec::new(93, "Seq Pitch Envelope", "Seq", -48., 48., 0., "st", false);
    a[94] = Spec::new(94, "Seq Pitch Decay", "Seq", 1., 1000., 45., "ms", false);
    a[95] = Spec::new(95, "Pink Noise", "Mixer", 0., 1., 0., "", false);
    a
};

impl SympInstrument for Studio {
    fn instrument_id(&self) -> &'static str {
        self.0.instrument_id()
    }
    fn display_name(&self) -> &'static str {
        self.0.display_name()
    }
    fn category(&self) -> &'static str {
        self.0.category()
    }
    fn param_specs(&self) -> &'static [Spec] {
        &SPECS
    }
    fn preset_count(&self) -> usize {
        self.0.preset_count()
    }
    fn preset_meta(&self, i: usize) -> PresetMeta {
        self.0.preset_meta(i)
    }
    fn load_preset(&mut self, i: usize) {
        self.0.load_preset(i)
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.0.set_sample_rate(sr)
    }
    fn reset(&mut self) {
        self.0.reset()
    }
    fn process(&mut self, events: &[SympEvent], l: &mut [f32], r: &mut [f32]) {
        self.0.process(events, l, r)
    }
    fn get_param(&self, id: u32) -> f32 {
        let p = self.0.preset();
        let i = id as usize;
        match i {
            32..=55 => {
                let c = p.cables[(i - 32) / 3];
                match (i - 32) % 3 {
                    0 => c.src as u8 as f32,
                    1 => c.dst as u8 as f32,
                    _ => c.amount,
                }
            }
            56..=63 => p.seq_pitch[i - 56],
            64..=71 => p.seq_vel[i - 64],
            72..=75 => p.oscs[i - 72].wave as u8 as f32,
            76..=79 => p.oscs[i - 76].octave as f32,
            80 => p.oscs[0].detune_semi,
            81 => p.lfo_wave as u8 as f32,
            82 => p.lfo_to_pitch,
            83 => p.lfo_to_pwm,
            84 => p.filter_adsr[2],
            85 => p.filter_adsr[3],
            86 => p.amp_adsr[1],
            87 => p.amp_adsr[2],
            88 => p.bbd_feedback,
            89 => p.bbd_tone_hz,
            90 => p.bbd_mode as u8 as f32,
            91 => p.spring_decay,
            92 => p.master_gain,
            93 => p.seq_pitch_env_semi,
            94 => p.seq_pitch_decay_ms,
            95 => p.noise_pink,
            _ => self.0.get_param(id),
        }
    }
    fn set_param(&mut self, id: u32, v: f32) {
        let i = id as usize;
        let Some(spec) = SPECS.get(i) else { return };
        if !v.is_finite() || self.get_param(id) == v {
            return;
        }
        let v = spec.clamp(v);
        if i < 32 {
            return self.0.set_param(id, v);
        }
        if i < 56 {
            let n = (i - 32) / 3;
            let mut c = self.0.get_cable(n);
            match (i - 32) % 3 {
                0 => c.src = SOURCES[v as usize],
                1 => c.dst = DESTS[v as usize],
                _ => c.amount = v,
            }
            return self.0.set_cable(n, c);
        }
        let mut p = *self.0.preset();
        if i < 72 {
            let n = i % 8;
            return self.0.set_seq_step(
                n,
                if i < 64 { v } else { p.seq_pitch[n] },
                if i >= 64 { v } else { p.seq_vel[n] },
            );
        }
        match i {
            72..=75 => p.oscs[i - 72].wave = WAVES[v as usize],
            76..=79 => p.oscs[i - 76].octave = v as i8,
            80 => p.oscs[0].detune_semi = v,
            81 => p.lfo_wave = LFOS[v as usize],
            82 => p.lfo_to_pitch = v,
            83 => p.lfo_to_pwm = v,
            84 => p.filter_adsr[2] = v,
            85 => p.filter_adsr[3] = v,
            86 => p.amp_adsr[1] = v,
            87 => p.amp_adsr[2] = v,
            88 => p.bbd_feedback = v,
            89 => p.bbd_tone_hz = v,
            90 => {
                p.bbd_mode = if v > 0. {
                    DelayMode::PingPong
                } else {
                    DelayMode::Stereo
                }
            }
            91 => p.spring_decay = v,
            92 => p.master_gain = v,
            93 => p.seq_pitch_env_semi = v,
            94 => p.seq_pitch_decay_ms = v,
            95 => p.noise_pink = v,
            _ => return,
        }
        self.0.set_custom_preset(p);
    }
}
#[test]
fn monolith_bank_and_extended_controls() {
    let mut inst = super::instantiate_instrument("org.symp.monolith", 48000.).unwrap();
    assert_eq!(inst.preset_count(), 240);
    for n in 0..inst.preset_count() {
        inst.load_preset(n);
        for (i, s) in inst.param_specs().iter().enumerate() {
            assert_eq!(s.id, i as u32);
            let v = inst.get_param(s.id);
            if i >= 32 {
                assert_eq!(s.clamp(v), v, "preset {n} param {i}");
            }
        }
    }
    for s in inst.param_specs() {
        for v in [s.min, s.max] {
            inst.set_param(s.id, v);
            assert_eq!(inst.get_param(s.id), v, "{}", s.name);
        }
    }
}

#[test]
fn monolith_audio_preserves_stock_and_responds_to_patching() {
    use super::SympEventKind;
    fn render(inst: &mut dyn SympInstrument) -> Vec<f32> {
        let mut l = vec![0.; 4096];
        let mut r = vec![0.; 4096];
        inst.process(
            &[SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOn {
                    note: 60,
                    velocity: 0.9,
                },
            }],
            &mut l,
            &mut r,
        );
        assert!(l.iter().all(|x| x.is_finite()));
        l
    }
    let stock = render(&mut SympMonolithEngine::new(48000.));
    let make = || super::instantiate_instrument("org.symp.monolith", 48000.).unwrap();
    let mut a = make();
    for s in a.param_specs() {
        a.set_param(s.id, a.get_param(s.id))
    }
    assert_eq!(stock, render(&mut *a));
    for edits in [
        &[(53, 5.), (54, 7.), (55, 1.)][..],
        &[(27, 1.), (56, 12.), (64, 1.)],
        &[(92, 0.)],
    ] {
        let mut b = make();
        for &(id, v) in edits {
            b.set_param(id, v);
        }
        let delta = render(&mut *b)
            .iter()
            .zip(&stock)
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>();
        assert!(delta > 0.01, "{edits:?} {delta}");
    }
}
