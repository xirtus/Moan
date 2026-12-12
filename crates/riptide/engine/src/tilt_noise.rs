// SPDX-License-Identifier: GPL-3.0-or-later
//! Voice noise generator with a tilt (red..violet) colour: scalar port of sst-effects
//! `voice-effects/generator/TiltNoise.h` and sst-filters `FastTiltNoiseFilter.h` as Surge XT's
//! `SurgeVoice` drives them through `TiltNoiseAdapter` (Surge XT and sst libraries,
//! GPL-3.0-or-later, (c) Surge Synth Team; FastTiltNoiseFilter after Andy Simper's SVF).
//!
//! The SSE version runs 11 shelving SVFs as a 12-lane pipeline (3 x 4 lanes, lane 11 unused);
//! here those lanes are plain arrays with the same arithmetic.
use symp_riptide_core::bb::block_interpolators::LipolSse;
use symp_riptide_core::bb::fast_math::fasttan;
use symp_riptide_core::consts::{BLOCK_SIZE_OS, BLOCK_SIZE_OS_QUAD};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

const LANES: usize = 12;
const K: f32 = 1.86;
/// Lanes that are high shelves (gain +g); the rest are low shelves (gain -g).
/// Upstream mask: lanes 0-3 low, 4-5 high, 6-7 low, 8-11 high.
const HIGH: [bool; LANES] = [false, false, false, false, true, true, false, false, true, true, true, true];

#[derive(Clone, Debug)]
struct FastTiltNoiseFilter {
    queue: [f32; LANES],
    g: [f32; LANES],
    a1: [f32; LANES],
    a2: [f32; LANES],
    a3: [f32; LANES],
    m0: [f32; LANES],
    m1: [f32; LANES],
    m2: [f32; LANES],
    eq1: [f32; LANES],
    eq2: [f32; LANES],
    d0: [f32; LANES],
    d1: [f32; LANES],
    d2: [f32; LANES],
    first_block: bool,
}

impl FastTiltNoiseFilter {
    fn new() -> Self {
        FastTiltNoiseFilter {
            queue: [0.0; LANES],
            g: [0.0; LANES],
            a1: [0.0; LANES],
            a2: [0.0; LANES],
            a3: [0.0; LANES],
            m0: [0.0; LANES],
            m1: [0.0; LANES],
            m2: [0.0; LANES],
            eq1: [0.0; LANES],
            eq2: [0.0; LANES],
            d0: [0.0; LANES],
            d1: [0.0; LANES],
            d2: [0.0; LANES],
            first_block: true,
        }
    }

    fn init(&mut self, storage: &Storage, startup_noise: &[f32; 11], initial_gain: f32) {
        let sr_inv = storage.samplerate_inv;
        for i in 0..LANES {
            self.g[i] = if i < 11 {
                let freq = 2.0f32.powi(i as i32 + 1) * 10.0;
                fasttan(core::f32::consts::PI * freq * sr_inv)
            } else {
                0.0
            };
            let gk = self.g[i] + K;
            self.a1[i] = 1.0 / (1.0 + self.g[i] * gk);
            self.a2[i] = self.g[i] * self.a1[i];
            self.a3[i] = self.g[i] * self.a2[i];
        }
        self.set_coeff(storage, initial_gain);
        for &n in startup_noise.iter() {
            let mut v = n;
            self.step(&mut v);
        }
    }

    fn set_coeff(&mut self, storage: &Storage, gain: f32) {
        let neg = storage.db_to_linear(-gain);
        let pos = storage.db_to_linear(gain);
        for i in 0..LANES {
            if HIGH[i] {
                let a = pos;
                self.m0[i] = a * a;
                self.m1[i] = K * (1.0 - a) * a;
                self.m2[i] = 1.0 - a * a;
            } else {
                let a = neg;
                self.m0[i] = 1.0;
                self.m1[i] = K * (a - 1.0);
                self.m2[i] = a * a - 1.0;
            }
        }
    }

    #[inline]
    fn step(&mut self, vin: &mut f32) {
        // Shift the sample train one stage along.
        for i in (1..LANES).rev() {
            self.queue[i] = self.queue[i - 1];
        }
        self.queue[0] = *vin;
        for i in 0..LANES {
            let v3 = self.queue[i] - self.eq2[i];
            let v1 = self.a1[i] * self.eq1[i] + self.a2[i] * v3;
            let v2 = self.eq2[i] + (self.a2[i] * self.eq1[i] + self.a3[i] * v3);
            self.eq1[i] = 2.0 * v1 - self.eq1[i];
            self.eq2[i] = 2.0 * v2 - self.eq2[i];
            self.queue[i] = self.m0[i] * self.queue[i] + (self.m1[i] * v1 + self.m2[i] * v2);
        }
        *vin = self.queue[10];
    }

    fn set_coeff_for_block(&mut self, storage: &Storage, gain: f32) {
        let (p0, p1, p2) = (self.m0, self.m1, self.m2);
        self.set_coeff(storage, gain);
        let (prior0, prior1, prior2) = if self.first_block {
            self.first_block = false;
            (self.m0, self.m1, self.m2)
        } else {
            (p0, p1, p2)
        };
        let obs = 1.0 / BLOCK_SIZE_OS as f32;
        for i in 0..LANES {
            self.d0[i] = (self.m0[i] - prior0[i]) * obs;
            self.d1[i] = (self.m1[i] - prior1[i]) * obs;
            self.d2[i] = (self.m2[i] - prior2[i]) * obs;
        }
        self.m0 = prior0;
        self.m1 = prior1;
        self.m2 = prior2;
    }

    fn process_block(&mut self, input: &[f32; BLOCK_SIZE_OS], output: &mut [f32; BLOCK_SIZE_OS]) {
        for i in 0..BLOCK_SIZE_OS {
            output[i] = input[i];
            self.step(&mut output[i]);
            for l in 0..LANES {
                self.m0[l] += self.d0[l];
                self.m1[l] += self.d1[l];
                self.m2[l] += self.d2[l];
            }
        }
    }
}

type Lerp = LipolSse<BLOCK_SIZE_OS, true, BLOCK_SIZE_OS_QUAD>;

#[derive(Clone, Debug)]
pub struct TiltNoise {
    fl: FastTiltNoiseFilter,
    fr: FastTiltNoiseFilter,
    level_lerp: Lerp,
    atten_lerp: Lerp,
}

impl Default for TiltNoise {
    fn default() -> Self {
        Self::new()
    }
}

impl TiltNoise {
    pub fn new() -> Self {
        TiltNoise { fl: FastTiltNoiseFilter::new(), fr: FastTiltNoiseFilter::new(), level_lerp: Lerp::new(), atten_lerp: Lerp::new() }
    }

    /// `tilt` is the voice's noise colour (-1..1) scaled to dB (-6..6) as the adapter does.
    pub fn init_voice_effect(&mut self, storage: &Storage, tilt: f32) {
        *self = Self::new();
        let slope = tilt.clamp(-6.0, 6.0) / 2.0;
        let mut nl = [0.0f32; 11];
        let mut nr = [0.0f32; 11];
        for i in 0..11 {
            nl[i] = storage.rand_pm1();
            nr[i] = storage.rand_pm1();
        }
        self.fl.init(storage, &nl, slope);
        self.fr.init(storage, &nr, slope);
    }

    fn atten(&mut self, storage: &Storage, tilt: f32) -> [f32; BLOCK_SIZE_OS] {
        let mut t = tilt;
        if t > 0.0 {
            t *= -4.0;
        }
        self.atten_lerp.set_target(storage.db_to_linear(t));
        let mut a = [0.0f32; BLOCK_SIZE_OS];
        self.atten_lerp.store_block(&mut a);
        a
    }

    /// Upstream `processStereo` (width is fixed at 1 by the adapter, which is the identity).
    pub fn process_stereo(&mut self, storage: &Storage, level: f32, tilt: f32, stereo: bool, out_l: &mut [f32; BLOCK_SIZE_OS], out_r: &mut [f32; BLOCK_SIZE_OS]) {
        let atten = self.atten(storage, tilt);
        self.level_lerp.set_target(level * level * level);
        let mut nl = [0.0f32; BLOCK_SIZE_OS];
        let mut nr = [0.0f32; BLOCK_SIZE_OS];
        for i in 0..BLOCK_SIZE_OS {
            nl[i] = storage.rand_pm1() * atten[i];
            nr[i] = if stereo { storage.rand_pm1() * atten[i] } else { nl[i] };
        }
        let slope = tilt.clamp(-6.0, 6.0) / 2.0;
        self.fl.set_coeff_for_block(storage, slope);
        self.fr.set_coeff_for_block(storage, slope);
        self.fl.process_block(&nl, out_l);
        self.fr.process_block(&nr, out_r);
        self.level_lerp.multiply_2_blocks(out_l, out_r);
    }

    /// Upstream `processMonoToMono`.
    pub fn process_mono(&mut self, storage: &Storage, level: f32, tilt: f32, out: &mut [f32; BLOCK_SIZE_OS]) {
        self.level_lerp.set_target(level * level * level);
        let atten = self.atten(storage, tilt);
        let mut n = [0.0f32; BLOCK_SIZE_OS];
        for i in 0..BLOCK_SIZE_OS {
            n[i] = storage.rand_pm1() * atten[i];
        }
        let slope = tilt.clamp(-6.0, 6.0) / 2.0;
        self.fl.set_coeff_for_block(storage, slope);
        self.fl.process_block(&n, out);
        self.level_lerp.multiply_block(out);
    }
}
