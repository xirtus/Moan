// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/speech/sam_speech_synth.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). SAM-inspired speech synth (as used in Shruthi/Ambika/Braids).
use crate::plaits::resources::LUT_SINE;
use crate::plaits::stmlib::*;
use crate::plaits::K_SAMPLE_RATE;

pub const K_SAM_NUM_FORMANTS: usize = 3;
pub const K_SAM_NUM_VOWELS: usize = 9;
pub const K_SAM_NUM_CONSONANTS: usize = 8;
pub const K_SAM_NUM_PHONEMES: usize = K_SAM_NUM_VOWELS + K_SAM_NUM_CONSONANTS;

/// `{ frequency, amplitude }` per formant.
type Phoneme = [(u8, u8); K_SAM_NUM_FORMANTS];

static PHONEMES: [Phoneme; K_SAM_NUM_PHONEMES] = [
    [(60, 15), (90, 13), (200, 1)],
    [(40, 13), (114, 12), (139, 6)],
    [(33, 14), (155, 12), (209, 7)],
    [(22, 13), (189, 10), (247, 8)],
    [(51, 15), (99, 12), (195, 1)],
    [(29, 13), (65, 8), (180, 0)],
    [(13, 12), (103, 3), (182, 0)],
    [(20, 15), (114, 3), (213, 0)],
    [(13, 7), (164, 3), (222, 14)],
    [(13, 9), (121, 9), (254, 0)],
    [(40, 12), (112, 10), (114, 5)],
    [(24, 13), (54, 8), (157, 0)],
    [(33, 14), (155, 12), (166, 7)],
    [(36, 14), (83, 8), (249, 1)],
    [(40, 14), (114, 12), (139, 6)],
    [(13, 5), (58, 5), (182, 5)],
    [(13, 7), (164, 10), (222, 14)],
];

static FORMANT_AMPLITUDE_LUT: [f32; 16] = [
    0.03125000, 0.03756299, 0.04515131, 0.05427259, 0.06523652, 0.07841532, 0.09425646, 0.11329776,
    0.13618570, 0.16369736, 0.19676682, 0.23651683, 0.28429697, 0.34172946, 0.41076422, 0.49374509,
];

#[derive(Clone, Copy, Default)]
pub struct SamSpeechSynth {
    phase: f32,
    frequency: f32,
    pulse_next_sample: f32,
    pulse_lp: f32,
    formant_phase: [u32; 3],
    consonant_samples: usize,
    consonant_index: f32,
}

impl SamSpeechSynth {
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.frequency = 0.0;
        self.pulse_next_sample = 0.0;
        self.pulse_lp = 0.0;
        self.formant_phase = [0; 3];
        self.consonant_samples = 0;
        self.consonant_index = 0.0;
    }

    fn interpolate_phoneme_data(
        phoneme: f32,
        formant_shift: f32,
        formant_frequency: &mut [u32; 3],
        formant_amplitude: &mut [f32; 3],
    ) {
        let (pi, pf) = integral_fractional(phoneme);
        let p_1 = &PHONEMES[pi as usize];
        let p_2 = &PHONEMES[(pi as usize + 1).min(K_SAM_NUM_PHONEMES - 1)];
        let formant_shift = 1.0 + formant_shift * 2.5;
        for i in 0..K_SAM_NUM_FORMANTS {
            let f_1 = p_1[i].0 as f32;
            let f_2 = p_2[i].0 as f32;
            let mut f = f_1 + (f_2 - f_1) * pf;
            f *= 8.0 * formant_shift * 4294967296.0 / K_SAMPLE_RATE;
            formant_frequency[i] = f as u32;

            let a_1 = FORMANT_AMPLITUDE_LUT[p_1[i].1 as usize];
            let a_2 = FORMANT_AMPLITUDE_LUT[p_2[i].1 as usize];
            formant_amplitude[i] = a_1 + (a_2 - a_1) * pf;
        }
    }

    pub fn render(
        &mut self,
        consonant: bool,
        frequency: f32,
        vowel: f32,
        formant_shift: f32,
        excitation: &mut [f32],
        output: &mut [f32],
    ) {
        let size = output.len();
        let frequency = if frequency >= 0.0625 {
            0.0625
        } else {
            frequency
        };

        if consonant {
            self.consonant_samples = (K_SAMPLE_RATE * 0.05) as usize;
            let r = ((vowel + 3.0 * frequency + 7.0 * formant_shift) * 8.0) as i32;
            self.consonant_index = (r % K_SAM_NUM_CONSONANTS as i32) as f32;
        }
        self.consonant_samples -= self.consonant_samples.min(size);

        let phoneme = if self.consonant_samples != 0 {
            self.consonant_index + K_SAM_NUM_VOWELS as f32
        } else {
            vowel * (K_SAM_NUM_VOWELS as f32 - 1.0001)
        };

        let mut formant_frequency = [0u32; K_SAM_NUM_FORMANTS];
        let mut formant_amplitude = [0.0f32; K_SAM_NUM_FORMANTS];

        Self::interpolate_phoneme_data(
            phoneme,
            formant_shift,
            &mut formant_frequency,
            &mut formant_amplitude,
        );

        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut pulse_next_sample = self.pulse_next_sample;

        for (e, o) in excitation.iter_mut().zip(output.iter_mut()) {
            let mut pulse_this_sample = pulse_next_sample;
            pulse_next_sample = 0.0;
            let frequency = fm.next();
            self.phase += frequency;

            if self.phase >= 1.0 {
                self.phase -= 1.0;
                let t = self.phase / frequency;
                self.formant_phase[0] = (t * formant_frequency[0] as f32) as u32;
                self.formant_phase[1] = (t * formant_frequency[1] as f32) as u32;
                self.formant_phase[2] = (t * formant_frequency[2] as f32) as u32;
                pulse_this_sample -= this_blep_sample(t);
                pulse_next_sample -= next_blep_sample(t);
            } else {
                for i in 0..3 {
                    self.formant_phase[i] =
                        self.formant_phase[i].wrapping_add(formant_frequency[i]);
                }
            }
            pulse_next_sample += self.phase;

            let d = pulse_this_sample - 0.5 - self.pulse_lp;
            self.pulse_lp += (16.0 * frequency).min(1.0) * d;
            *e = d;

            let mut s = 0.0f32;
            s += LUT_SINE[(self.formant_phase[0] >> 22) as usize] * formant_amplitude[0];
            s += LUT_SINE[(self.formant_phase[1] >> 22) as usize] * formant_amplitude[1];
            s += LUT_SINE[(self.formant_phase[2] >> 22) as usize] * formant_amplitude[2];
            s *= 1.0 - self.phase;
            *o = s;
        }
        self.pulse_next_sample = pulse_next_sample;
        self.frequency = fm.value;
    }
}
