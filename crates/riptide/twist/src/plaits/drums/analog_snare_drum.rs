// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/drums/analog_snare_drum.h` (Copyright 2016 Emilie Gillet, MIT licence).
//! 808 snare drum model, revisited.
use crate::plaits::oscillator::sine_oscillator::SineOscillator;
use crate::plaits::stmlib::*;
use crate::plaits::K_SAMPLE_RATE;

pub const K_NUM_MODES: usize = 5;

#[derive(Clone, Copy, Default)]
pub struct AnalogSnareDrum {
    pulse_remaining_samples: i32,
    pulse: f32,
    pulse_height: f32,
    pulse_lp: f32,
    noise_envelope: f32,
    sustain_gain: f32,
    resonator: [Svf; K_NUM_MODES],
    noise_filter: Svf,
    /// Replace the resonators in "free running" (sustain) mode.
    oscillator: [SineOscillator; K_NUM_MODES],
}

const K_MODE_FREQUENCIES: [f32; K_NUM_MODES] = [1.00, 2.00, 3.18, 4.16, 5.62];

impl AnalogSnareDrum {
    pub fn init(&mut self) {
        self.pulse_remaining_samples = 0;
        self.pulse = 0.0;
        self.pulse_height = 0.0;
        self.pulse_lp = 0.0;
        self.noise_envelope = 0.0;
        self.sustain_gain = 0.0;
        for i in 0..K_NUM_MODES {
            self.resonator[i].init();
            self.oscillator[i].init();
        }
        self.noise_filter.init();
    }

    pub fn render(
        &mut self,
        sustain: bool,
        trigger: bool,
        accent: f32,
        f0: f32,
        tone: f32,
        decay: f32,
        snappy: f32,
        out: &mut [f32],
    ) {
        let decay_xt = decay * (1.0 + decay * (decay - 1.0));
        let k_trigger_pulse_duration: i32 = (1.0e-3 * K_SAMPLE_RATE as f64) as i32;
        let k_pulse_decay_time: f32 = (0.1e-3 * K_SAMPLE_RATE as f64) as f32;
        let q = 2000.0 * semitones_to_ratio(decay_xt * 84.0);
        let noise_envelope_decay =
            1.0 - 0.0017 * semitones_to_ratio(-decay * (50.0 + snappy * 10.0));
        let exciter_leak = snappy * (2.0 - snappy) * 0.1;

        let snappy = constrain(snappy * 1.1 - 0.05, 0.0, 1.0);

        if trigger {
            self.pulse_remaining_samples = k_trigger_pulse_duration;
            self.pulse_height = 3.0 + 7.0 * accent;
            self.noise_envelope = 2.0;
        }

        let mut f = [0.0f32; K_NUM_MODES];
        let mut gain = [0.0f32; K_NUM_MODES];

        for i in 0..K_NUM_MODES {
            f[i] = (f0 * K_MODE_FREQUENCIES[i]).min(0.499);
            self.resonator[i].set_f_q(
                FrequencyApproximation::Fast,
                f[i],
                1.0 + f[i] * (if i == 0 { q } else { q * 0.25 }),
            );
        }

        let mut tone = tone;
        if tone < 0.666667 {
            // 808-style (2 modes)
            tone *= 1.5;
            gain[0] = 1.5 + (1.0 - tone) * (1.0 - tone) * 4.5;
            gain[1] = 2.0 * tone + 0.15;
            for g in gain[2..].iter_mut() {
                *g = 0.0;
            }
        } else {
            // What the 808 could have been if there were extra modes!
            tone = (tone - 0.666667) * 3.0;
            gain[0] = 1.5 - tone * 0.5;
            gain[1] = 2.15 - tone * 0.7;
            for g in gain[2..].iter_mut() {
                *g = tone;
                tone *= tone;
            }
        }

        let f_noise = constrain(f0 * 16.0, 0.0, 0.499);
        self.noise_filter
            .set_f_q(FrequencyApproximation::Fast, f_noise, 1.0 + f_noise * 1.5);

        let mut sustain_gain =
            ParameterInterpolator::new(self.sustain_gain, accent * decay, out.len());

        for o in out.iter_mut() {
            // Q45 / Q46
            let pulse;
            if self.pulse_remaining_samples != 0 {
                self.pulse_remaining_samples -= 1;
                pulse = if self.pulse_remaining_samples != 0 {
                    self.pulse_height
                } else {
                    self.pulse_height - 1.0
                };
                self.pulse = pulse;
            } else {
                self.pulse *= 1.0 - 1.0 / k_pulse_decay_time;
                pulse = self.pulse;
            }

            let sustain_gain_value = sustain_gain.next();

            // R189 / C57 / R190 + C58 / C59 / R197 / R196 / IC14
            one_pole(&mut self.pulse_lp, pulse, 0.75);

            let mut shell = 0.0f32;
            for i in 0..K_NUM_MODES {
                let excitation = if i == 0 {
                    (pulse - self.pulse_lp) + 0.006 * pulse
                } else {
                    0.026 * pulse
                };
                shell += gain[i]
                    * (if sustain {
                        self.oscillator[i].next(f[i]) * sustain_gain_value * 0.25
                    } else {
                        self.resonator[i].process(FilterMode::BandPass, excitation)
                            + excitation * exciter_leak
                    });
            }
            shell = soft_clip(shell);

            // C56 / R194 / Q48 / C54 / R188 / D54
            let mut noise = 2.0 * random::get_float() - 1.0;
            if noise < 0.0 {
                noise = 0.0;
            }
            self.noise_envelope *= noise_envelope_decay;
            noise *= (if sustain {
                sustain_gain_value
            } else {
                self.noise_envelope
            }) * snappy
                * 2.0;

            // C66 / R201 / C67 / R202 / R203 / Q49
            noise = self.noise_filter.process(FilterMode::BandPass, noise);

            // IC13
            *o = noise + shell * (1.0 - snappy);
        }
        self.sustain_gain = sustain_gain.value;
    }
}
