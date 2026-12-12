// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/spring_reverb/SpringReverbProc.h/.cpp` (Surge XT, GPL-3.0-or-later; Jatin
//! Chowdhury). A spring reverb loosely after Välimäki, Parker & Abel, "Parametric spring
//! reverberation effect" (JAES 2010) and Parker, "Efficient Dispersion Generation Structures for
//! Spring Reverb Emulation" (EURASIP 2011).
use super::reflection_network::ReflectionNetwork;
use super::schroeder_allpass::SchroederAllpass2;
use crate::local_bb::fasttanh;
use crate::shared::delay_line::{DelayLine, F32x4, InterpLagrange3rd};
use crate::shared::smoothed_value::SmoothedLinear;
use crate::shared::state_variable_filter::{StateVariableFilter, SvfType};
use crate::tape::degrade::UniformRng;
use alloc::boxed::Box;
use alloc::vec::Vec;
use symp_riptide_core::consts::BLOCK_SIZE;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

const SMALL_SHAKE_SECONDS: f32 = 0.0005;
const LARGE_SHAKE_SECONDS: f32 = 0.001;
pub const ALLPASS_STAGES: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub size: f32,
    pub decay: f32,
    pub reflections: f32,
    pub spin: f32,
    pub damping: f32,
    pub chaos: f32,
    pub shake: bool,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            size: 0.5,
            decay: 0.5,
            reflections: 1.0,
            spin: 0.5,
            damping: 0.5,
            chaos: 0.0,
            shake: false,
        }
    }
}

pub struct SpringReverbProc {
    delay: DelayLine<f32, InterpLagrange3rd>,
    feedback_gain: f32,
    dc_blocker: StateVariableFilter,
    vec_apfs: Box<[SchroederAllpass2<F32x4>]>,
    urng01: UniformRng, // A uniform 0,1 RNG
    chaos_smooth: SmoothedLinear,
    // SIMD register for parallel allpass filter
    // format:
    //   [0]: y_left (feedforward path output)
    //   [1]: z_left (feedback path)
    //   [2-3]: same for right channel
    simd_state: [f32; 4],
    fs: f32,
    lpf: StateVariableFilter,
    reflection_network: ReflectionNetwork, // early reflections
    shake_counter: i32,
    shake_buffer: Vec<f32>,
    shake_buffer_size: i32,
    short_shake_buffer: [f32; BLOCK_SIZE],
}

impl SpringReverbProc {
    pub fn new(seed: u32) -> Self {
        SpringReverbProc {
            delay: DelayLine::new(1 << 18),
            feedback_gain: 0.0,
            dc_blocker: StateVariableFilter::new(),
            vec_apfs: (0..ALLPASS_STAGES)
                .map(|_| SchroederAllpass2::default())
                .collect(),
            urng01: UniformRng::new(seed, 0.0, 1.0),
            chaos_smooth: SmoothedLinear::default(),
            simd_state: [0.0; 4],
            fs: 48000.0,
            lpf: StateVariableFilter::new(),
            reflection_network: ReflectionNetwork::default(),
            shake_counter: -1,
            // capacity for up to 192 kHz so prepare() (also reached from a deferred suspend) does
            // not allocate
            shake_buffer: Vec::with_capacity(
                (192_000.0 * LARGE_SHAKE_SECONDS * 3.0) as usize + BLOCK_SIZE,
            ),
            shake_buffer_size: 0,
            short_shake_buffer: [0.0; BLOCK_SIZE],
        }
    }

    pub fn prepare(&mut self, sample_rate: f32, samples_per_block: usize) {
        self.fs = sample_rate;
        self.delay.prepare(2);
        self.dc_blocker.prepare(sample_rate, 2);
        self.dc_blocker.set_cutoff_frequency(40.0);

        for apf in self.vec_apfs.iter_mut() {
            apf.prepare(sample_rate);
        }

        self.lpf.prepare(sample_rate, 2);
        self.reflection_network
            .prepare(sample_rate, samples_per_block);

        self.chaos_smooth.reset_sr(sample_rate as f64, 0.05);

        self.shake_counter = -1;
        self.shake_buffer_size = (self.fs * LARGE_SHAKE_SECONDS * 3.0) as i32 + BLOCK_SIZE as i32;
        self.shake_buffer
            .resize(self.shake_buffer_size as usize, 0.0);

        self.simd_state = [0.0; 4];
    }

    pub fn set_params(&mut self, params: &Params, num_samples: usize) {
        let fs = self.fs;
        let ms_to_samples = |ms: f32| (ms / 1000.0) * fs;

        if params.shake && self.shake_counter < 0 {
            // start shaking
            let shake_amount = self.urng01.next();
            let mut shake_seconds =
                SMALL_SHAKE_SECONDS + (LARGE_SHAKE_SECONDS - SMALL_SHAKE_SECONDS) * shake_amount;
            shake_seconds *= 1.0 + 0.5 * params.size;
            self.shake_counter = (self.fs * shake_seconds) as i32;
            self.shake_buffer_size = self.shake_counter + BLOCK_SIZE as i32;
            for x in self.shake_buffer.iter_mut() {
                *x = 0.0;
            }
            for i in 0..self.shake_counter.max(0) as usize {
                self.shake_buffer[i] = 2.0
                    * (2.0 * core::f32::consts::PI * i as f32 / (2.0 * self.shake_counter as f32))
                        .sin();
            }
        } else if !params.shake && self.shake_counter == 0 {
            // reset shake for next time
            self.shake_counter = -1;
        }

        const LOW_T60: f32 = 0.5;
        const HIGH_T60: f32 = 4.5;
        let decay_corr = 0.7 * (1.0 - params.size * params.size);
        let t60_seconds = LOW_T60 * (HIGH_T60 / LOW_T60).powf(0.95 * params.decay - decay_corr);

        let mut delay_samples = 1000.0 + (params.size * 0.099).powf(1.0) * fs;
        self.chaos_smooth
            .set_target_value(self.urng01.next() * delay_samples * 0.07);
        delay_samples += params.chaos.powf(3.0) * self.chaos_smooth.skip(num_samples as i32);
        self.delay.set_delay(delay_samples);

        self.feedback_gain = 0.001f32.powf(delay_samples / (t60_seconds * fs));

        let apf_g = 0.5 - 0.4 * params.spin;
        let apf_g_vec = F32x4([apf_g, -apf_g, apf_g, -apf_g]);
        let apf_delay = ms_to_samples(0.35 + 3.0 * params.size);
        for apf in self.vec_apfs.iter_mut() {
            apf.set_params(apf_delay, apf_g_vec);
        }

        const DAMP_FREQ_LOW: f32 = 4000.0;
        const DAMP_FREQ_HIGH: f32 = 18000.0;
        let damp_freq = DAMP_FREQ_LOW * (DAMP_FREQ_HIGH / DAMP_FREQ_LOW).powf(1.0 - params.damping);
        self.lpf.set_cutoff_frequency(damp_freq);

        let refl_skew = 0.95 * params.reflections * params.reflections;
        self.reflection_network
            .set_params(params.size, t60_seconds, refl_skew, params.damping);
    }

    #[inline]
    fn do_spring_input(&mut self, ch: usize, input: f32, n: usize) -> f32 {
        let output = fasttanh(input - self.feedback_gain * self.delay.pop_sample(ch));
        self.dc_blocker
            .process_sample(SvfType::Highpass, ch, output)
            + self.short_shake_buffer[n]
    }

    #[inline]
    fn do_apf_process(&mut self) {
        let mut y = F32x4(self.simd_state);
        for apf in self.vec_apfs.iter_mut() {
            y = apf.process_sample(y);
        }
        self.simd_state = y.0;
    }

    #[inline]
    fn do_spring_output(&mut self, ch: usize) {
        let ch_idx = 2 * ch;
        self.delay.push_sample(ch, self.simd_state[1 + ch_idx]);
        self.simd_state[ch_idx] -= self.reflection_network.pop_sample(ch);
        self.reflection_network
            .push_sample(ch, self.simd_state[ch_idx]);
        self.simd_state[ch_idx] =
            self.lpf
                .process_sample(SvfType::Lowpass, ch, self.simd_state[ch_idx]);
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32; BLOCK_SIZE],
        right: &mut [f32; BLOCK_SIZE],
        num_samples: usize,
    ) {
        self.short_shake_buffer = [0.0; BLOCK_SIZE];

        // add shakeBuffer
        if self.shake_counter > 0 {
            let start_sample =
                (self.shake_buffer_size - self.shake_counter - BLOCK_SIZE as i32) as usize;
            self.short_shake_buffer[..num_samples]
                .copy_from_slice(&self.shake_buffer[start_sample..start_sample + num_samples]);
            self.shake_counter = (self.shake_counter - num_samples as i32).max(0);
        }

        for n in 0..num_samples {
            self.simd_state[0] = self.do_spring_input(0, left[n], n);
            self.simd_state[2] = self.do_spring_input(1, right[n], n);

            self.do_apf_process();

            self.do_spring_output(0);
            self.do_spring_output(1);

            left[n] = self.simd_state[0]; // write to output
            self.simd_state[1] = self.simd_state[0]; // write to feedback path
            right[n] = self.simd_state[2];
            self.simd_state[3] = self.simd_state[2];
        }
    }
}
