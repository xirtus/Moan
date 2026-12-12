// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/speech/lpc_speech_synth.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). Vocal tract synthesis with an LPC10 lattice filter.
use crate::plaits::resources::LUT_LPC_EXCITATION_PULSE;
use crate::plaits::stmlib::*;

pub const K_LPC_ORDER: usize = 10;
pub const K_LPC_SPEECH_SYNTH_DEFAULT_F0: f32 = 100.0;
const LUT_LPC_EXCITATION_PULSE_SIZE: i32 = 640;

/// `LPCSpeechSynth::Frame` (14 bytes; stored in the voice's shared RAM).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Frame {
    pub energy: u8,
    pub period: u8,
    pub k0: i16,
    pub k1: i16,
    pub k2: i8,
    pub k3: i8,
    pub k4: i8,
    pub k5: i8,
    pub k6: i8,
    pub k7: i8,
    pub k8: i8,
    pub k9: i8,
}
const _: () = assert!(core::mem::size_of::<Frame>() == 14);

impl Frame {
    pub const fn new(
        energy: u8,
        period: u8,
        k: (i16, i16, i8, i8, i8, i8, i8, i8, i8, i8),
    ) -> Frame {
        Frame {
            energy,
            period,
            k0: k.0,
            k1: k.1,
            k2: k.2,
            k3: k.3,
            k4: k.4,
            k5: k.5,
            k6: k.6,
            k7: k.7,
            k8: k.8,
            k9: k.9,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct LpcSpeechSynth {
    phase: f32,
    frequency: f32,
    noise_energy: f32,
    pulse_energy: f32,
    next_sample: f32,
    excitation_pulse_sample_index: i32,
    k: [f32; K_LPC_ORDER],
    s: [f32; K_LPC_ORDER + 1],
}

#[inline(always)]
fn blend_coefficient(scale: f32, a: f32, b: f32, blend: f32) -> f32 {
    let a_f = a / scale;
    let b_f = b / scale;
    a_f + (b_f - a_f) * blend
}

impl LpcSpeechSynth {
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.frequency = 0.0125;
        self.noise_energy = 0.0;
        self.pulse_energy = 0.0;
        self.next_sample = 0.0;
        self.excitation_pulse_sample_index = 0;
        self.k = [0.0; K_LPC_ORDER];
        self.s = [0.0; K_LPC_ORDER + 1];
    }

    pub fn render(
        &mut self,
        prosody_amount: f32,
        pitch_shift: f32,
        excitation: &mut [f32],
        output: &mut [f32],
    ) {
        let base_f0 = K_LPC_SPEECH_SYNTH_DEFAULT_F0 / 8000.0;
        let d = self.frequency - base_f0;
        let f = constrain((base_f0 + d * prosody_amount) * pitch_shift, 0.0, 0.5);

        let mut next_sample = self.next_sample;
        let k = self.k;
        for (ex, out) in excitation.iter_mut().zip(output.iter_mut()) {
            self.phase += f;

            let mut this_sample = next_sample;
            next_sample = 0.0;

            if self.phase >= 1.0 {
                self.phase -= 1.0;
                let reset_time = self.phase / f;
                let reset_sample = (32.0 * reset_time) as i32;

                let mut discontinuity = 0.0f32;
                if self.excitation_pulse_sample_index < LUT_LPC_EXCITATION_PULSE_SIZE {
                    self.excitation_pulse_sample_index -= reset_sample;
                    let s = LUT_LPC_EXCITATION_PULSE[self.excitation_pulse_sample_index as usize];
                    discontinuity = s as f32 / 128.0 * self.pulse_energy;
                }

                this_sample += -discontinuity * this_blep_sample(reset_time);
                next_sample += -discontinuity * next_blep_sample(reset_time);

                self.excitation_pulse_sample_index = reset_sample;
            }

            let mut e = [0.0f32; 11];
            e[10] = if random::get_sample() > 0 {
                self.noise_energy
            } else {
                -self.noise_energy
            };
            if self.excitation_pulse_sample_index < LUT_LPC_EXCITATION_PULSE_SIZE {
                let s = LUT_LPC_EXCITATION_PULSE[self.excitation_pulse_sample_index as usize];
                next_sample += s as f32 / 128.0 * self.pulse_energy;
                self.excitation_pulse_sample_index += 32;
            }
            e[10] += this_sample;
            e[10] *= 1.5;

            for i in (0..K_LPC_ORDER).rev() {
                e[i] = e[i + 1] - k[i] * self.s[i];
            }

            e[0] = constrain(e[0], -2.0, 2.0);

            for i in (1..K_LPC_ORDER).rev() {
                self.s[i] = self.s[i - 1] + k[i - 1] * e[i - 1];
            }
            self.s[0] = e[0];

            *ex = e[10];
            *out = e[0];
        }
        self.next_sample = next_sample;
    }

    /// `PlayFrame(const Frame* frames, float frame, bool interpolate)`.
    pub fn play_frame(&mut self, frames: &[Frame], frame: f32, interpolate: bool) {
        let (fi, mut ff) = integral_fractional(frame);
        if !interpolate {
            ff = 0.0;
        }
        // `frames[frame_integral + 1]` may be one past the last frame in C++ (harmless there
        // since the blend is 0 or the RAM continues); clamp here.
        let i = fi as usize;
        let j = (i + 1).min(frames.len() - 1);
        self.play_frame_blend(frames[i], frames[j], ff);
    }

    fn play_frame_blend(&mut self, f1: Frame, f2: Frame, blend: f32) {
        let frequency_1 = if f1.period == 0 {
            self.frequency
        } else {
            1.0 / f1.period as f32
        };
        let frequency_2 = if f2.period == 0 {
            self.frequency
        } else {
            1.0 / f2.period as f32
        };
        self.frequency = frequency_1 + (frequency_2 - frequency_1) * blend;

        let energy_1 = f1.energy as f32 / 256.0;
        let energy_2 = f2.energy as f32 / 256.0;
        let noise_energy_1 = if f1.period == 0 { energy_1 } else { 0.0 };
        let noise_energy_2 = if f2.period == 0 { energy_2 } else { 0.0 };
        self.noise_energy = noise_energy_1 + (noise_energy_2 - noise_energy_1) * blend;

        let pulse_energy_1 = if f1.period != 0 { energy_1 } else { 0.0 };
        let pulse_energy_2 = if f2.period != 0 { energy_2 } else { 0.0 };
        self.pulse_energy = pulse_energy_1 + (pulse_energy_2 - pulse_energy_1) * blend;

        self.k[0] = blend_coefficient(32768.0, f1.k0 as f32, f2.k0 as f32, blend);
        self.k[1] = blend_coefficient(32768.0, f1.k1 as f32, f2.k1 as f32, blend);
        self.k[2] = blend_coefficient(128.0, f1.k2 as f32, f2.k2 as f32, blend);
        self.k[3] = blend_coefficient(128.0, f1.k3 as f32, f2.k3 as f32, blend);
        self.k[4] = blend_coefficient(128.0, f1.k4 as f32, f2.k4 as f32, blend);
        self.k[5] = blend_coefficient(128.0, f1.k5 as f32, f2.k5 as f32, blend);
        self.k[6] = blend_coefficient(128.0, f1.k6 as f32, f2.k6 as f32, blend);
        self.k[7] = blend_coefficient(128.0, f1.k7 as f32, f2.k7 as f32, blend);
        self.k[8] = blend_coefficient(128.0, f1.k8 as f32, f2.k8 as f32, blend);
        self.k[9] = blend_coefficient(128.0, f1.k9 as f32, f2.k9 as f32, blend);
    }
}
