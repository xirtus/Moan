// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/oscillator/string_synth_oscillator.h` (Copyright 2016 Emilie Gillet,
//! MIT licence). A mixture of 7 sawtooth and square waveforms in the style of divide-down
//! organs:
//!
//! [0]     [1]        [2]     [3]        [4]     [5]        [6]
//! Saw 8', Square 8', Saw 4', Square 4', Saw 2', Square 2', Saw 1'
//!
//! Internally, this renders 4 band-limited sawtooths, from 8' to 1' from a single phase
//! counter. The square waveforms are obtained by algebraic manipulations on the sawtooths,
//! using the identity: Square 16' = 2 Sawtooth 16' - Sawtooth 8'
use crate::plaits::stmlib::*;

#[derive(Clone, Copy, Default)]
pub struct StringSynthOscillator {
    phase: f32,
    next_sample: f32,
    segment: i32,
    frequency: f32,
    saw_8_gain: f32,
    saw_4_gain: f32,
    saw_2_gain: f32,
    saw_1_gain: f32,
}

impl StringSynthOscillator {
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.next_sample = 0.0;
        // C++ stores `segment_ = 0.0f` into an int.
        self.segment = 0;
        self.frequency = 0.001;
        self.saw_8_gain = 0.0;
        self.saw_4_gain = 0.0;
        self.saw_2_gain = 0.0;
        self.saw_1_gain = 0.0;
    }

    pub fn render(
        &mut self,
        frequency: f32,
        unshifted_registration: &[f32],
        gain: f32,
        out: &mut [f32],
    ) {
        let size = out.len();
        let mut frequency = frequency * 8.0;

        // Deal with very high frequencies by shifting everything 1 or 2 octave
        // down: Instead of playing the 1nd harmonic of a 8kHz wave, we play the
        // second harmonic of a 4kHz wave.
        let mut shift = 0usize;
        while frequency > 0.5 {
            shift += 2;
            frequency *= 0.5;
        }
        // Frequency is just too high.
        if shift >= 8 {
            return;
        }

        let mut registration = [0.0f32; 7];
        registration[shift..7].copy_from_slice(&unshifted_registration[0..7 - shift]);

        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut saw_8_gain_modulation = ParameterInterpolator::new(
            self.saw_8_gain,
            (registration[0] + 2.0 * registration[1]) * gain,
            size,
        );
        let mut saw_4_gain_modulation = ParameterInterpolator::new(
            self.saw_4_gain,
            (registration[2] - registration[1] + 2.0 * registration[3]) * gain,
            size,
        );
        let mut saw_2_gain_modulation = ParameterInterpolator::new(
            self.saw_2_gain,
            (registration[4] - registration[3] + 2.0 * registration[5]) * gain,
            size,
        );
        let mut saw_1_gain_modulation = ParameterInterpolator::new(
            self.saw_1_gain,
            (registration[6] - registration[5]) * gain,
            size,
        );

        let mut phase = self.phase;
        let mut next_sample = self.next_sample;
        let mut segment = self.segment;
        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;

            let frequency = fm.next();
            let saw_8_gain = saw_8_gain_modulation.next();
            let saw_4_gain = saw_4_gain_modulation.next();
            let saw_2_gain = saw_2_gain_modulation.next();
            let saw_1_gain = saw_1_gain_modulation.next();

            phase += frequency;
            let mut next_segment = phase as i32;
            if next_segment != segment {
                let mut discontinuity = 0.0f32;
                if next_segment == 8 {
                    phase -= 8.0;
                    next_segment -= 8;
                    discontinuity -= saw_8_gain;
                }
                if (next_segment & 3) == 0 {
                    discontinuity -= saw_4_gain;
                }
                if (next_segment & 1) == 0 {
                    discontinuity -= saw_2_gain;
                }
                discontinuity -= saw_1_gain;
                if discontinuity != 0.0 {
                    let fraction = phase - next_segment as f32;
                    let t = fraction / frequency;
                    this_sample += this_blep_sample(t) * discontinuity;
                    next_sample += next_blep_sample(t) * discontinuity;
                }
            }
            segment = next_segment;

            next_sample += (phase - 4.0) * saw_8_gain * 0.125;
            next_sample += (phase - (segment & 4) as f32 - 2.0) * saw_4_gain * 0.25;
            next_sample += (phase - (segment & 6) as f32 - 1.0) * saw_2_gain * 0.5;
            next_sample += (phase - (segment & 7) as f32 - 0.5) * saw_1_gain;
            *o += 2.0 * this_sample;
        }
        self.next_sample = next_sample;
        self.phase = phase;
        self.segment = segment;
        self.frequency = fm.value;
        self.saw_8_gain = saw_8_gain_modulation.value;
        self.saw_4_gain = saw_4_gain_modulation.value;
        self.saw_2_gain = saw_2_gain_modulation.value;
        self.saw_1_gain = saw_1_gain_modulation.value;
    }
}
