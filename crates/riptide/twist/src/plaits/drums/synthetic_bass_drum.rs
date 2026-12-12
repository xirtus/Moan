// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/drums/synthetic_bass_drum.h` (Copyright 2016 Emilie Gillet, MIT
//! licence). Naive bass drum model (modulated oscillator with FM + envelope).
//! Inadvertently 909-ish.
use crate::plaits::resources::LUT_SINE;
use crate::plaits::stmlib::*;
use crate::plaits::K_SAMPLE_RATE;

#[derive(Clone, Copy, Default)]
pub struct SyntheticBassDrumClick {
    lp: f32,
    hp: f32,
    filter: Svf,
}

impl SyntheticBassDrumClick {
    pub fn init(&mut self) {
        self.lp = 0.0;
        self.hp = 0.0;
        self.filter.init();
        self.filter
            .set_f_q(FrequencyApproximation::Fast, 5000.0 / K_SAMPLE_RATE, 2.0);
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        slope(&mut self.lp, input, 0.5, 0.1);
        one_pole(&mut self.hp, self.lp, 0.04);
        self.filter.process(FilterMode::LowPass, self.lp - self.hp)
    }
}

#[derive(Clone, Copy, Default)]
pub struct SyntheticBassDrumAttackNoise {
    lp: f32,
    hp: f32,
}

impl SyntheticBassDrumAttackNoise {
    pub fn init(&mut self) {
        self.lp = 0.0;
        self.hp = 0.0;
    }

    #[inline]
    pub fn render(&mut self) -> f32 {
        let sample = random::get_float();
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

#[inline(always)]
fn distorted_sine(phase: f32, phase_noise: f32, dirtiness: f32) -> f32 {
    let phase = phase + phase_noise * dirtiness;
    let (_, phase) = integral_fractional(phase);
    let triangle = (if phase < 0.5 { phase } else { 1.0 - phase }) * 4.0 - 1.0;
    let sine = 2.0 * triangle / (1.0 + triangle.abs());
    let clean_sine = interpolate_wrap(&LUT_SINE, phase + 0.75, 1024.0);
    sine + (1.0 - dirtiness) * (clean_sine - sine)
}

#[inline(always)]
fn transistor_vca(s: f32, gain: f32) -> f32 {
    let s = (s - 0.6) * gain;
    3.0 * s / (2.0 + s.abs()) + gain * 0.3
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
        // transient_env_ / transient_env_lp_ are not set by `Init` in C++: they start at zero
        // (`Default`) and keep their value across re-inits, as in Surge.
        self.click.init();
        self.noise.init();
    }

    pub fn render(
        &mut self,
        sustain: bool,
        trigger: bool,
        accent: f32,
        f0: f32,
        tone: f32,
        decay: f32,
        dirtiness: f32,
        fm_envelope_amount: f32,
        fm_envelope_decay: f32,
        out: &mut [f32],
    ) {
        let size = out.len();
        let decay = decay * decay;
        let fm_envelope_decay = fm_envelope_decay * fm_envelope_decay;

        let mut f0_mod = ParameterInterpolator::new(self.f0, f0, size);

        let dirtiness = dirtiness * (1.0 - 8.0 * f0).max(0.0);

        let fm_decay = 1.0 - 1.0 / (0.008 * (1.0 + fm_envelope_decay * 4.0) * K_SAMPLE_RATE);

        let body_env_decay = 1.0 - 1.0 / (0.02 * K_SAMPLE_RATE) * semitones_to_ratio(-decay * 60.0);
        let transient_env_decay = 1.0 - 1.0 / (0.005 * K_SAMPLE_RATE);
        let tone_f = (4.0 * f0 * semitones_to_ratio(tone * 108.0)).min(1.0);
        let transient_level = tone;

        if trigger {
            self.fm = 1.0;
            self.transient_env = 0.3 + 0.7 * accent;
            self.body_env = self.transient_env;
            self.body_env_pulse_width = (K_SAMPLE_RATE * 0.001) as i32;
            self.fm_pulse_width = (K_SAMPLE_RATE * 0.0013) as i32;
        }

        let mut sustain_gain = ParameterInterpolator::new(self.sustain_gain, accent * decay, size);

        for o in out.iter_mut() {
            one_pole(&mut self.phase_noise, random::get_float() - 0.5, 0.002);

            let mut mix = 0.0f32;

            if sustain {
                self.phase += f0_mod.next();
                if self.phase >= 1.0 {
                    self.phase -= 1.0;
                }
                let body = distorted_sine(self.phase, self.phase_noise, dirtiness);
                mix -= transistor_vca(body, sustain_gain.next());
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

                let envelope_lp_f = 0.1f32;
                one_pole(&mut self.body_env_lp, self.body_env, envelope_lp_f);
                one_pole(
                    &mut self.transient_env_lp,
                    self.transient_env,
                    envelope_lp_f,
                );
                one_pole(&mut self.fm_lp, self.fm, envelope_lp_f);

                let body = distorted_sine(self.phase, self.phase_noise, dirtiness);
                let transient = self.click.process(if self.body_env_pulse_width != 0 {
                    0.0
                } else {
                    1.0
                }) + self.noise.render();

                mix -= transistor_vca(body, self.body_env_lp);
                mix -= transient * self.transient_env_lp * transient_level;
            }

            one_pole(&mut self.tone_lp, mix, tone_f);
            *o = self.tone_lp;
        }
        self.f0 = f0_mod.value;
        self.sustain_gain = sustain_gain.value;
    }
}
