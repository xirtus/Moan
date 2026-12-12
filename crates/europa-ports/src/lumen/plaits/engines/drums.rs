// SPDX-License-Identifier: MIT
//! Plaits drum engines: analog/synthetic bass drum, analog/synthetic snare drum and the two
//! hi-hats (Copyright 2016 Emilie Gillet, MIT).

use crate::lumen::plaits::engines::fm::f2u32;
use crate::lumen::plaits::osc::{Oscillator, Shape, SineOscillator};
use crate::lumen::plaits::resources::LUT_SINE;
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters, TriggerState, MAX_BLOCK_SIZE, SAMPLE_RATE};
use crate::lumen::stmlib::*;

/// `trigger & TRIGGER_UNPATCHED`, `trigger & TRIGGER_RISING_EDGE`.
#[inline]
pub(crate) fn trigger_bits(t: TriggerState) -> (bool, bool) {
    let v = t as i32;
    (v & 2 != 0, v & 1 != 0)
}

// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
pub struct Overdrive {
    pre_gain: f32,
    post_gain: f32,
}

impl Overdrive {
    pub fn init(&mut self) {
        self.pre_gain = 0.0;
        self.post_gain = 0.0;
    }
    pub fn process(&mut self, drive: f32, in_out: &mut [f32]) {
        let drive_2 = drive * drive;
        let pre_gain_a = drive * 0.5;
        let pre_gain_b = drive_2 * drive_2 * drive * 24.0;
        let pre_gain = pre_gain_a + (pre_gain_b - pre_gain_a) * drive_2;
        let drive_squashed = drive * (2.0 - drive);
        let post_gain = 1.0 / soft_clip(0.33 + drive_squashed * (pre_gain - 0.33));
        let size = in_out.len();
        let mut prm = ParameterInterpolator::new(self.pre_gain, pre_gain, size);
        let mut pom = ParameterInterpolator::new(self.post_gain, post_gain, size);
        for x in in_out.iter_mut() {
            let pre = prm.next() * *x;
            *x = soft_clip(pre) * pom.next();
        }
        prm.done(&mut self.pre_gain);
        pom.done(&mut self.post_gain);
    }
}

#[inline]
fn diode(mut x: f32) -> f32 {
    if x >= 0.0 {
        x
    } else {
        x *= 2.0;
        0.7 * x / (1.0 + x.abs())
    }
}

#[derive(Clone, Copy, Default)]
pub struct AnalogBassDrum {
    pulse_remaining_samples: i32,
    fm_pulse_remaining_samples: i32,
    pulse: f32,
    pulse_height: f32,
    pulse_lp: f32,
    fm_pulse_lp: f32,
    retrig_pulse: f32,
    lp_out: f32,
    tone_lp: f32,
    sustain_gain: f32,
    resonator: Svf,
    oscillator: SineOscillator,
}

impl AnalogBassDrum {
    pub fn init(&mut self) {
        self.pulse_remaining_samples = 0;
        self.fm_pulse_remaining_samples = 0;
        self.pulse = 0.0;
        self.pulse_height = 0.0;
        self.pulse_lp = 0.0;
        self.fm_pulse_lp = 0.0;
        self.retrig_pulse = 0.0;
        self.lp_out = 0.0;
        self.tone_lp = 0.0;
        self.sustain_gain = 0.0;
        self.resonator.init();
        self.oscillator.init();
    }
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, sustain: bool, trigger: bool, accent: f32, f0: f32, tone: f32, decay: f32, attack_fm_amount: f32, self_fm_amount: f32, out: &mut [f32]) {
        let trigger_pulse_duration = (1.0e-3 * SAMPLE_RATE as f64) as i32;
        let fm_pulse_duration = (6.0e-3 * SAMPLE_RATE as f64) as i32;
        let pulse_decay_time = (0.2e-3 * SAMPLE_RATE as f64) as f32;
        let pulse_filter_time = (0.1e-3 * SAMPLE_RATE as f64) as f32;
        let retrig_pulse_duration = 0.05f32 * SAMPLE_RATE;
        let scale = 0.001 / f0;
        let q = 1500.0 * semitones_to_ratio(decay * 80.0);
        let tone_f = (4.0 * f0 * semitones_to_ratio(tone * 108.0)).min(1.0);
        let exciter_leak = 0.08 * (tone + 0.25);
        if trigger {
            self.pulse_remaining_samples = trigger_pulse_duration;
            self.fm_pulse_remaining_samples = fm_pulse_duration;
            self.pulse_height = 3.0 + 7.0 * accent;
            self.lp_out = 0.0;
        }
        let mut sg = ParameterInterpolator::new(self.sustain_gain, accent * decay, out.len());
        for o in out.iter_mut() {
            let mut pulse;
            if self.pulse_remaining_samples != 0 {
                self.pulse_remaining_samples -= 1;
                pulse = if self.pulse_remaining_samples != 0 { self.pulse_height } else { self.pulse_height - 1.0 };
                self.pulse = pulse;
            } else {
                self.pulse *= 1.0 - 1.0 / pulse_decay_time;
                pulse = self.pulse;
            }
            if sustain {
                pulse = 0.0;
            }
            one_pole(&mut self.pulse_lp, pulse, 1.0 / pulse_filter_time);
            pulse = diode((pulse - self.pulse_lp) + pulse * 0.044);

            let mut fm_pulse = 0.0;
            if self.fm_pulse_remaining_samples != 0 {
                self.fm_pulse_remaining_samples -= 1;
                fm_pulse = 1.0;
                self.retrig_pulse = if self.fm_pulse_remaining_samples != 0 { 0.0 } else { -0.8 };
            } else {
                self.retrig_pulse *= 1.0 - 1.0 / retrig_pulse_duration;
            }
            if sustain {
                fm_pulse = 0.0;
            }
            one_pole(&mut self.fm_pulse_lp, fm_pulse, 1.0 / pulse_filter_time);

            let punch = 0.7 + diode(10.0 * self.lp_out - 1.0);
            let attack_fm = self.fm_pulse_lp * 1.7 * attack_fm_amount;
            let self_fm = punch * 0.08 * self_fm_amount;
            let f = constrain(f0 * (1.0 + attack_fm + self_fm), 0.0, 0.4);
            let resonator_out;
            if sustain {
                let (s, c) = self.oscillator.next_sin_cos(f, sg.next());
                resonator_out = s;
                self.lp_out = c;
            } else {
                self.resonator.set_f_q(FreqApprox::Dirty, f, 1.0 + q * f);
                let (bp, lp) = self.resonator.process2(FilterMode::BandPass, FilterMode::LowPass, (pulse - self.retrig_pulse * 0.2) * scale);
                resonator_out = bp;
                self.lp_out = lp;
            }
            one_pole(&mut self.tone_lp, pulse * exciter_leak + resonator_out, tone_f);
            *o = self.tone_lp;
        }
        sg.done(&mut self.sustain_gain);
    }
}

#[derive(Clone, Copy, Default)]
struct SyntheticBassDrumClick {
    lp: f32,
    hp: f32,
    filter: Svf,
}

impl SyntheticBassDrumClick {
    fn init(&mut self) {
        self.lp = 0.0;
        self.hp = 0.0;
        self.filter.init();
        self.filter.set_f_q(FreqApprox::Fast, 5000.0 / SAMPLE_RATE, 2.0);
    }
    fn process(&mut self, input: f32) -> f32 {
        slope(&mut self.lp, input, 0.5, 0.1);
        one_pole(&mut self.hp, self.lp, 0.04);
        self.filter.process(FilterMode::LowPass, self.lp - self.hp)
    }
}

#[derive(Clone, Copy, Default)]
struct SyntheticBassDrumAttackNoise {
    lp: f32,
    hp: f32,
}

impl SyntheticBassDrumAttackNoise {
    fn render(&mut self) -> f32 {
        let sample = Random::get_float();
        one_pole(&mut self.lp, sample, 0.05);
        one_pole(&mut self.hp, self.lp, 0.005);
        self.lp - self.hp
    }
}

#[derive(Clone, Copy, Default)]
pub struct SyntheticBassDrum {
    f0: f32,
    phase: f32,
    phase_noise: f32,
    fm: f32,
    fm_lp: f32,
    body_env: f32,
    body_env_lp: f32,
    transient_env: f32,
    transient_env_lp: f32,
    sustain_gain: f32,
    tone_lp: f32,
    click: SyntheticBassDrumClick,
    noise: SyntheticBassDrumAttackNoise,
    body_env_pulse_width: i32,
    fm_pulse_width: i32,
}

impl SyntheticBassDrum {
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.phase_noise = 0.0;
        self.f0 = 0.0;
        self.fm = 0.0;
        self.fm_lp = 0.0;
        self.body_env_lp = 0.0;
        self.body_env = 0.0;
        self.body_env_pulse_width = 0;
        self.fm_pulse_width = 0;
        self.tone_lp = 0.0;
        self.sustain_gain = 0.0;
        self.click.init();
        self.noise.lp = 0.0;
        self.noise.hp = 0.0;
    }
    #[inline]
    fn distorted_sine(phase: f32, phase_noise: f32, dirtiness: f32) -> f32 {
        let (_, phase) = integral_fractional(phase + phase_noise * dirtiness);
        let triangle = (if phase < 0.5 { phase } else { 1.0 - phase }) * 4.0 - 1.0;
        let sine = 2.0 * triangle / (1.0 + triangle.abs());
        let clean_sine = interpolate_wrap(&LUT_SINE, phase + 0.75, 1024.0);
        sine + (1.0 - dirtiness) * (clean_sine - sine)
    }
    #[inline]
    fn transistor_vca(mut s: f32, gain: f32) -> f32 {
        s = (s - 0.6) * gain;
        3.0 * s / (2.0 + s.abs()) + gain * 0.3
    }
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, sustain: bool, trigger: bool, accent: f32, f0: f32, tone: f32, mut decay: f32, mut dirtiness: f32, fm_envelope_amount: f32, mut fm_envelope_decay: f32, out: &mut [f32]) {
        decay *= decay;
        fm_envelope_decay *= fm_envelope_decay;
        let size = out.len();
        let mut f0_mod = ParameterInterpolator::new(self.f0, f0, size);
        dirtiness *= (1.0 - 8.0 * f0).max(0.0);
        let fm_decay = 1.0 - 1.0 / (0.008 * (1.0 + fm_envelope_decay * 4.0) * SAMPLE_RATE);
        let body_env_decay = 1.0 - 1.0 / (0.02 * SAMPLE_RATE) * semitones_to_ratio(-decay * 60.0);
        let transient_env_decay = 1.0 - 1.0 / (0.005 * SAMPLE_RATE);
        let tone_f = (4.0 * f0 * semitones_to_ratio(tone * 108.0)).min(1.0);
        let transient_level = tone;
        if trigger {
            self.fm = 1.0;
            self.transient_env = 0.3 + 0.7 * accent;
            self.body_env = self.transient_env;
            self.body_env_pulse_width = (SAMPLE_RATE * 0.001) as i32;
            self.fm_pulse_width = (SAMPLE_RATE * 0.0013) as i32;
        }
        let mut sg = ParameterInterpolator::new(self.sustain_gain, accent * decay, size);
        for o in out.iter_mut() {
            one_pole(&mut self.phase_noise, Random::get_float() - 0.5, 0.002);
            let mut mix = 0.0f32;
            if sustain {
                self.phase += f0_mod.next();
                if self.phase >= 1.0 {
                    self.phase -= 1.0;
                }
                let body = Self::distorted_sine(self.phase, self.phase_noise, dirtiness);
                mix -= Self::transistor_vca(body, sg.next());
            } else {
                if self.fm_pulse_width != 0 {
                    self.fm_pulse_width -= 1;
                    self.phase = 0.25;
                } else {
                    self.fm *= fm_decay;
                    let fm = 1.0 + fm_envelope_amount * 3.5 * self.fm_lp;
                    self.phase += (f0_mod.next() * fm).min(0.5);
                    if self.phase >= 1.0 {
                        self.phase -= 1.0;
                    }
                }
                if self.body_env_pulse_width != 0 {
                    self.body_env_pulse_width -= 1;
                } else {
                    self.body_env *= body_env_decay;
                    self.transient_env *= transient_env_decay;
                }
                let envelope_lp_f = 0.1;
                one_pole(&mut self.body_env_lp, self.body_env, envelope_lp_f);
                one_pole(&mut self.transient_env_lp, self.transient_env, envelope_lp_f);
                one_pole(&mut self.fm_lp, self.fm, envelope_lp_f);
                let body = Self::distorted_sine(self.phase, self.phase_noise, dirtiness);
                let click = self.click.process(if self.body_env_pulse_width != 0 { 0.0 } else { 1.0 });
                let transient = click + self.noise.render();
                mix -= Self::transistor_vca(body, self.body_env_lp);
                mix -= transient * self.transient_env_lp * transient_level;
            }
            one_pole(&mut self.tone_lp, mix, tone_f);
            *o = self.tone_lp;
        }
        f0_mod.done(&mut self.f0);
        sg.done(&mut self.sustain_gain);
    }
}

#[derive(Default)]
pub struct BassDrumEngine {
    analog: AnalogBassDrum,
    synthetic: SyntheticBassDrum,
    overdrive: Overdrive,
}

impl Engine for BassDrumEngine {
    fn init(&mut self) {
        self.analog.init();
        self.synthetic.init();
        self.overdrive.init();
    }
    fn reset(&mut self) {}
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        let f0 = note_to_frequency(p.note);
        let attack_fm_amount = (p.harmonics * 4.0).min(1.0);
        let self_fm_amount = (p.harmonics * 4.0 - 1.0).min(1.0).max(0.0);
        let drive = (p.harmonics * 2.0 - 1.0).max(0.0) * (1.0 - 16.0 * f0).max(0.0);
        let (sustain, rising) = trigger_bits(p.trigger);
        self.analog.render(sustain, rising, p.accent, f0, p.timbre, p.morph, attack_fm_amount, self_fm_amount, out);
        self.overdrive.process(0.5 + 0.5 * drive, out);
        self.synthetic.render(
            sustain,
            rising,
            p.accent,
            f0,
            p.timbre,
            p.morph,
            if sustain { p.harmonics } else { 0.4 - 0.25 * p.morph * p.morph },
            (p.harmonics * 2.0).min(1.0),
            (p.harmonics * 2.0 - 1.0).max(0.0),
            aux,
        );
    }
}

// ---------------------------------------------------------------------------------------------

const SNARE_MODES: usize = 5;
const MODE_FREQUENCIES: [f32; SNARE_MODES] = [1.00, 2.00, 3.18, 4.16, 5.62];

#[derive(Clone, Copy, Default)]
pub struct AnalogSnareDrum {
    pulse_remaining_samples: i32,
    pulse: f32,
    pulse_height: f32,
    pulse_lp: f32,
    noise_envelope: f32,
    sustain_gain: f32,
    resonator: [Svf; SNARE_MODES],
    noise_filter: Svf,
    oscillator: [SineOscillator; SNARE_MODES],
}

impl AnalogSnareDrum {
    pub fn init(&mut self) {
        self.pulse_remaining_samples = 0;
        self.pulse = 0.0;
        self.pulse_height = 0.0;
        self.pulse_lp = 0.0;
        self.noise_envelope = 0.0;
        self.sustain_gain = 0.0;
        for i in 0..SNARE_MODES {
            self.resonator[i].init();
            self.oscillator[i].init();
        }
        self.noise_filter.init();
    }
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, sustain: bool, trigger: bool, accent: f32, f0: f32, mut tone: f32, decay: f32, mut snappy: f32, out: &mut [f32]) {
        let decay_xt = decay * (1.0 + decay * (decay - 1.0));
        let trigger_pulse_duration = (1.0e-3 * SAMPLE_RATE as f64) as i32;
        let pulse_decay_time = (0.1e-3 * SAMPLE_RATE as f64) as f32;
        let q = 2000.0 * semitones_to_ratio(decay_xt * 84.0);
        let noise_envelope_decay = 1.0 - 0.0017 * semitones_to_ratio(-decay * (50.0 + snappy * 10.0));
        let exciter_leak = snappy * (2.0 - snappy) * 0.1;
        snappy = constrain(snappy * 1.1 - 0.05, 0.0, 1.0);
        if trigger {
            self.pulse_remaining_samples = trigger_pulse_duration;
            self.pulse_height = 3.0 + 7.0 * accent;
            self.noise_envelope = 2.0;
        }
        let mut f = [0.0f32; SNARE_MODES];
        let mut gain = [0.0f32; SNARE_MODES];
        for i in 0..SNARE_MODES {
            f[i] = (f0 * MODE_FREQUENCIES[i]).min(0.499);
            self.resonator[i].set_f_q(FreqApprox::Fast, f[i], 1.0 + f[i] * (if i == 0 { q } else { q * 0.25 }));
        }
        if tone < 0.666667 {
            tone *= 1.5;
            gain[0] = 1.5 + (1.0 - tone) * (1.0 - tone) * 4.5;
            gain[1] = 2.0 * tone + 0.15;
        } else {
            tone = (tone - 0.666667) * 3.0;
            gain[0] = 1.5 - tone * 0.5;
            gain[1] = 2.15 - tone * 0.7;
            for g in gain.iter_mut().skip(2) {
                *g = tone;
                tone *= tone;
            }
        }
        let f_noise = constrain(f0 * 16.0, 0.0, 0.499);
        self.noise_filter.set_f_q(FreqApprox::Fast, f_noise, 1.0 + f_noise * 1.5);
        let mut sg = ParameterInterpolator::new(self.sustain_gain, accent * decay, out.len());
        for o in out.iter_mut() {
            let pulse;
            if self.pulse_remaining_samples != 0 {
                self.pulse_remaining_samples -= 1;
                pulse = if self.pulse_remaining_samples != 0 { self.pulse_height } else { self.pulse_height - 1.0 };
                self.pulse = pulse;
            } else {
                self.pulse *= 1.0 - 1.0 / pulse_decay_time;
                pulse = self.pulse;
            }
            let sgv = sg.next();
            one_pole(&mut self.pulse_lp, pulse, 0.75);
            let mut shell = 0.0f32;
            for i in 0..SNARE_MODES {
                let excitation = if i == 0 { (pulse - self.pulse_lp) + 0.006 * pulse } else { 0.026 * pulse };
                shell += gain[i]
                    * if sustain {
                        self.oscillator[i].next(f[i]) * sgv * 0.25
                    } else {
                        self.resonator[i].process(FilterMode::BandPass, excitation) + excitation * exciter_leak
                    };
            }
            shell = soft_clip(shell);
            let mut noise = 2.0 * Random::get_float() - 1.0;
            if noise < 0.0 {
                noise = 0.0;
            }
            self.noise_envelope *= noise_envelope_decay;
            noise *= (if sustain { sgv } else { self.noise_envelope }) * snappy * 2.0;
            noise = self.noise_filter.process(FilterMode::BandPass, noise);
            *o = noise + shell * (1.0 - snappy);
        }
        sg.done(&mut self.sustain_gain);
    }
}

#[derive(Clone, Copy, Default)]
pub struct SyntheticSnareDrum {
    phase: [f32; 2],
    drum_amplitude: f32,
    snare_amplitude: f32,
    fm: f32,
    sustain_gain: f32,
    hold_counter: i32,
    drum_lp: OnePole,
    snare_hp: OnePole,
    snare_lp: Svf,
}

impl SyntheticSnareDrum {
    pub fn init(&mut self) {
        self.phase = [0.0; 2];
        self.drum_amplitude = 0.0;
        self.snare_amplitude = 0.0;
        self.fm = 0.0;
        self.hold_counter = 0;
        self.sustain_gain = 0.0;
        self.drum_lp.init();
        self.snare_hp.init();
        self.snare_lp.init();
    }
    #[inline]
    fn distorted_sine(phase: f32) -> f32 {
        let triangle = (if phase < 0.5 { phase } else { 1.0 - phase }) * 4.0 - 1.3;
        2.0 * triangle / (1.0 + triangle.abs())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, sustain: bool, trigger: bool, accent: f32, f0: f32, mut fm_amount: f32, decay: f32, mut snappy: f32, out: &mut [f32]) {
        let decay_xt = decay * (1.0 + decay * (decay - 1.0));
        fm_amount *= fm_amount;
        let drum_decay = 1.0 - 1.0 / (0.015 * SAMPLE_RATE) * semitones_to_ratio(-decay_xt * 72.0 - fm_amount * 12.0 + snappy * 7.0);
        let snare_decay = 1.0 - 1.0 / (0.01 * SAMPLE_RATE) * semitones_to_ratio(-decay * 60.0 - snappy * 7.0);
        let fm_decay = 1.0 - 1.0 / (0.007 * SAMPLE_RATE);
        snappy = constrain(snappy * 1.1 - 0.05, 0.0, 1.0);
        let drum_level = sqrt(1.0 - snappy);
        let snare_level = sqrt(snappy);
        let snare_f_min = (10.0 * f0).min(0.5);
        let snare_f_max = (35.0 * f0).min(0.5);
        self.snare_hp.set_f(FreqApprox::Fast, snare_f_min);
        self.snare_lp.set_f_q(FreqApprox::Fast, snare_f_max, 0.5 + 2.0 * snappy);
        self.drum_lp.set_f(FreqApprox::Fast, 3.0 * f0);
        if trigger {
            self.drum_amplitude = 0.3 + 0.7 * accent;
            self.snare_amplitude = self.drum_amplitude;
            self.fm = 1.0;
            self.phase = [0.0; 2];
            self.hold_counter = ((0.04 + decay * 0.03) * SAMPLE_RATE) as i32;
        }
        let size = out.len();
        let mut sg = ParameterInterpolator::new(self.sustain_gain, accent * decay, size);
        for (i, o) in out.iter_mut().enumerate() {
            let remaining = size - 1 - i;
            if sustain {
                self.snare_amplitude = sg.next();
                self.drum_amplitude = self.snare_amplitude;
                self.fm = 0.0;
            } else {
                self.drum_amplitude *= if self.drum_amplitude > 0.03 || (remaining & 1) == 0 { drum_decay } else { 1.0 };
                if self.hold_counter != 0 {
                    self.hold_counter -= 1;
                } else {
                    self.snare_amplitude *= snare_decay;
                }
                self.fm *= fm_decay;
            }
            let mut reset_noise = 0.0f32;
            let mut reset_noise_amount = constrain((0.125 - f0) * 8.0, 0.0, 1.0);
            reset_noise_amount *= reset_noise_amount;
            reset_noise_amount *= fm_amount;
            reset_noise += if self.phase[0] > 0.5 { -1.0 } else { 1.0 };
            reset_noise += if self.phase[1] > 0.5 { -1.0 } else { 1.0 };
            reset_noise *= reset_noise_amount * 0.025;
            let f = f0 * (1.0 + fm_amount * (4.0 * self.fm));
            self.phase[0] += f;
            self.phase[1] += f * 1.47;
            if reset_noise_amount > 0.1 {
                if self.phase[0] >= 1.0 + reset_noise {
                    self.phase[0] = 1.0 - self.phase[0];
                }
                if self.phase[1] >= 1.0 + reset_noise {
                    self.phase[1] = 1.0 - self.phase[1];
                }
            } else {
                if self.phase[0] >= 1.0 {
                    self.phase[0] -= 1.0;
                }
                if self.phase[1] >= 1.0 {
                    self.phase[1] -= 1.0;
                }
            }
            let mut drum = -0.1f32;
            drum += Self::distorted_sine(self.phase[0]) * 0.60;
            drum += Self::distorted_sine(self.phase[1]) * 0.25;
            drum *= self.drum_amplitude * drum_level;
            drum = self.drum_lp.process(FilterMode::LowPass, drum);
            let noise = Random::get_float();
            let mut snare = self.snare_lp.process(FilterMode::LowPass, noise);
            snare = self.snare_hp.process(FilterMode::HighPass, snare);
            snare = (snare + 0.1) * (self.snare_amplitude + self.fm) * snare_level;
            *o = snare + drum;
        }
        sg.done(&mut self.sustain_gain);
    }
}

#[derive(Default)]
pub struct SnareDrumEngine {
    analog: AnalogSnareDrum,
    synthetic: SyntheticSnareDrum,
}

impl Engine for SnareDrumEngine {
    fn init(&mut self) {
        self.analog.init();
        self.synthetic.init();
    }
    fn reset(&mut self) {}
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        let f0 = note_to_frequency(p.note);
        let (sustain, rising) = trigger_bits(p.trigger);
        self.analog.render(sustain, rising, p.accent, f0, p.timbre, p.morph, p.harmonics, out);
        self.synthetic.render(sustain, rising, p.accent, f0, p.timbre, p.morph, p.harmonics, aux);
    }
}

// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct SquareNoise {
    phase: [u32; 6],
}

impl SquareNoise {
    fn render(&mut self, f0: f32, out: &mut [f32]) {
        const RATIOS: [f32; 6] = [1.0, 1.304, 1.466, 1.787, 1.932, 2.536];
        let mut increment = [0u32; 6];
        let mut phase = self.phase;
        for i in 0..6 {
            let mut f = f0 * RATIOS[i];
            if f >= 0.499 {
                f = 0.499;
            }
            increment[i] = f2u32(f * 4294967296.0);
        }
        for o in out.iter_mut() {
            let mut noise = 0u32;
            for i in 0..6 {
                phase[i] = phase[i].wrapping_add(increment[i]);
                noise += phase[i] >> 31;
            }
            *o = 0.33 * noise as f32 - 1.0;
        }
        self.phase = phase;
    }
}

#[derive(Clone, Copy, Default)]
struct RingModNoise {
    oscillator: [Oscillator; 6],
}

impl RingModNoise {
    fn render(&mut self, f0: f32, t1: &mut [f32], t2: &mut [f32], out: &mut [f32]) {
        let ratio = f0 / (0.01 + f0);
        let f1a = 200.0 / SAMPLE_RATE * ratio;
        let f1b = 7530.0 / SAMPLE_RATE * ratio;
        let f2a = 510.0 / SAMPLE_RATE * ratio;
        let f2b = 8075.0 / SAMPLE_RATE * ratio;
        let f3a = 730.0 / SAMPLE_RATE * ratio;
        let f3b = 10500.0 / SAMPLE_RATE * ratio;
        out.fill(0.0);
        for (k, (fa, fb)) in [(f1a, f1b), (f2a, f2b), (f3a, f3b)].into_iter().enumerate() {
            self.oscillator[2 * k].render(Shape::Square, fa, 0.5, None, t1);
            self.oscillator[2 * k + 1].render(Shape::Saw, fb, 0.5, None, t2);
            for i in 0..out.len() {
                out[i] += t1[i] * t2[i];
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct HiHat<const SQUARE: bool> {
    envelope: f32,
    noise_clock: f32,
    noise_sample: f32,
    sustain_gain: f32,
    square_noise: SquareNoise,
    ring_noise: RingModNoise,
    noise_coloration_svf: Svf,
    hpf: Svf,
}

impl<const SQUARE: bool> HiHat<SQUARE> {
    fn init(&mut self) {
        self.envelope = 0.0;
        self.noise_clock = 0.0;
        self.noise_sample = 0.0;
        self.sustain_gain = 0.0;
        if SQUARE {
            self.square_noise.phase = [0; 6];
        } else {
            for o in self.ring_noise.oscillator.iter_mut() {
                o.init();
            }
        }
        self.noise_coloration_svf.init();
        self.hpf.init();
    }
    /// SQUARE = `HiHat<SquareNoise, SwingVCA, true>`; else `HiHat<RingModNoise, LinearVCA, false>`.
    #[allow(clippy::too_many_arguments)]
    fn render(&mut self, sustain: bool, trigger: bool, accent: f32, f0: f32, tone: f32, decay: f32, mut noisiness: f32, t1: &mut [f32], t2: &mut [f32], out: &mut [f32]) {
        let envelope_decay = 1.0 - 0.003 * semitones_to_ratio(-decay * 84.0);
        let cut_decay = 1.0 - 0.0025 * semitones_to_ratio(-decay * 36.0);
        if trigger {
            self.envelope = (1.5 + 0.5 * (1.0 - decay)) * (0.3 + 0.7 * accent);
        }
        if SQUARE {
            self.square_noise.render(2.0 * f0, out);
        } else {
            self.ring_noise.render(2.0 * f0, t1, t2, out);
        }
        let cutoff = constrain(150.0 / SAMPLE_RATE * semitones_to_ratio(tone * 72.0), 0.0, 16000.0 / SAMPLE_RATE);
        self.noise_coloration_svf.set_f_q(FreqApprox::Accurate, cutoff, if SQUARE { 3.0 + 6.0 * tone } else { 1.0 });
        self.noise_coloration_svf.process_in_place(FilterMode::BandPass, out);
        noisiness *= noisiness;
        let noise_f = constrain(f0 * (16.0 + 16.0 * (1.0 - noisiness)), 0.0, 0.5);
        for x in out.iter_mut() {
            self.noise_clock += noise_f;
            if self.noise_clock >= 1.0 {
                self.noise_clock -= 1.0;
                self.noise_sample = Random::get_float() - 0.5;
            }
            *x += noisiness * (self.noise_sample - *x);
        }
        let mut sg = ParameterInterpolator::new(self.sustain_gain, accent * decay, out.len());
        for x in out.iter_mut() {
            self.envelope *= if self.envelope > 0.5 { envelope_decay } else { cut_decay };
            let gain = if sustain { sg.next() } else { self.envelope };
            *x = if SQUARE {
                let mut s = *x;
                s *= if s > 0.0 { 10.0 } else { 0.1 };
                s = s / (1.0 + s.abs());
                (s + 1.0) * gain
            } else {
                *x * gain
            };
        }
        sg.done(&mut self.sustain_gain);
        self.hpf.set_f_q(FreqApprox::Accurate, cutoff, 0.5);
        self.hpf.process_in_place(FilterMode::HighPass, out);
    }
}

#[derive(Default)]
pub struct HiHatEngine {
    hi_hat_1: HiHat<true>,
    hi_hat_2: HiHat<false>,
    temp: [[f32; MAX_BLOCK_SIZE]; 2],
}

impl Engine for HiHatEngine {
    fn init(&mut self) {
        self.hi_hat_1.init();
        self.hi_hat_2.init();
    }
    fn reset(&mut self) {}
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        let size = out.len();
        let f0 = note_to_frequency(p.note);
        let (sustain, rising) = trigger_bits(p.trigger);
        let [t1, t2] = &mut self.temp;
        self.hi_hat_1.render(sustain, rising, p.accent, f0, p.timbre, p.morph, p.harmonics, &mut t1[..size], &mut t2[..size], out);
        self.hi_hat_2.render(sustain, rising, p.accent, f0, p.timbre, p.morph, p.harmonics, &mut t1[..size], &mut t2[..size], aux);
    }
}
