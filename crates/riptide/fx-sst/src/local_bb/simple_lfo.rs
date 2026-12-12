// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/SimpleLFO.h`, `dsp/CorrelatedNoise.h` and `dsp/RNG.h`
//! (Copyright 2019-2026 Paul Walker and the Surge Synth Team, GPL-3.0-or-later).
//! TODO(dedupe): move to core::bb.
//!
//! `SstRng` reproduces `std::minstd_rand` with libc++'s `uniform_real_distribution<float>`.
//! Upstream seeds it from the system clock; here the caller passes a seed (taken from the
//! storage RNG) so renders are reproducible.
use super::fast_math::{cubic_ipol, fastsin};
use core::f64::consts::PI;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

#[derive(Clone, Debug)]
pub struct SstRng {
    state: u32,
}

impl SstRng {
    pub fn new(seed: u32) -> Self {
        let mut r = SstRng { state: 1 };
        r.reseed(seed);
        r
    }
    pub fn reseed(&mut self, seed: u32) {
        let s = seed % 2147483647;
        self.state = if s == 0 { 1 } else { s };
    }
    #[inline]
    pub fn next(&mut self) -> u32 {
        self.state = ((self.state as u64 * 48271) % 2147483647) as u32;
        self.state
    }
    /// libc++ `generate_canonical<float, 24>` over minstd: one draw, divided by 2^31.
    #[inline]
    fn canonical(&mut self) -> f32 {
        let sp = (self.next() - 1) as f32;
        sp / 2147483648.0f32
    }
    #[inline]
    pub fn unif01(&mut self) -> f32 {
        (1.0f32 - 0.0) * self.canonical() + 0.0
    }
    #[inline]
    pub fn unif_pm1(&mut self) -> f32 {
        (1.0f32 - -1.0) * self.canonical() + -1.0
    }
}

/// `correlated_noise_o2mk2_supplied_value`. Upstream uses `_mm_rsqrt_ss` (approximate); this
/// uses an exact `1 / sqrt`.
#[inline]
pub fn correlated_noise_o2mk2(
    lastval: &mut f32,
    lastval2: &mut f32,
    correlation: f32,
    rand11: f32,
) -> f32 {
    let mut wf = correlation;
    let mut wfabs = wf.abs() * 0.8;
    wfabs = 2.0 * wfabs - wfabs * wfabs;
    wf = if wf > 0.0 { wfabs } else { -wfabs };
    let m = 1.0 / (1.0 - wfabs).sqrt();
    *lastval2 = rand11 * (1.0 - wfabs) - wf * *lastval2;
    *lastval = *lastval2 * (1.0 - wfabs) - wf * *lastval;
    *lastval * m
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoShape {
    Sine = 0,
    Ramp,
    DownRamp,
    Tri,
    Pulse,
    SmoothNoise,
    ShNoise,
    RandomTrigger,
    SawTriRamp,
}

/// `SimpleLFO<SRProvider, BLOCK_SIZE>`; the SR provider's `samplerate` and the storage used for
/// `envelope_rate_linear_nowrap` are passed into `process_block`.
#[derive(Clone, Debug)]
pub struct SimpleLfo<const BS: usize> {
    rng_state: [f32; 2],
    rng_history: [f32; 4],
    rng_current: f32,
    pub last_target: f32,
    pub output_block: [f32; BS],
    pub phase: f64,
    random_primed: bool,
    needs_random_restart: bool,
    last_d_phase: f32,
    amplitude: f32,
    rnd_trig_countdown: i32,
    last_rate: f32,
    last_sr: f32,
    last_f_rate: f64,
    last_ts_scale: f64,
}

const NOISE_DEFORM_TO_CORRELATION: f64 = 0.8;

impl<const BS: usize> Default for SimpleLfo<BS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const BS: usize> SimpleLfo<BS> {
    pub fn new() -> Self {
        SimpleLfo {
            rng_state: [0.0; 2],
            rng_history: [0.0; 4],
            rng_current: 0.0,
            last_target: 0.0,
            output_block: [0.0; BS],
            phase: 0.0,
            random_primed: false,
            needs_random_restart: false,
            last_d_phase: 0.0,
            amplitude: 1.0,
            rnd_trig_countdown: 0,
            last_rate: -123485924.0,
            last_sr: 0.0,
            last_f_rate: 0.0,
            last_ts_scale: -76543.2,
        }
    }

    fn restart_random_sequence(&mut self, corr: f64, rng: &mut SstRng) {
        self.random_primed = true;
        self.rng_state[0] = rng.unif_pm1();
        self.rng_state[1] = rng.unif_pm1();
        let c = corr as f32;
        for _ in 0..50 {
            let r = rng.unif_pm1();
            let (a, b) = self.rng_state.split_at_mut(1);
            self.rng_current = correlated_noise_o2mk2(&mut a[0], &mut b[0], c, r);
        }
        let mut its = 0;
        let mut all_good = false;
        while its < 20 && !all_good {
            all_good = true;
            for i in 0..4 {
                let r = rng.unif_pm1();
                let (a, b) = self.rng_state.split_at_mut(1);
                self.rng_current = correlated_noise_o2mk2(&mut a[0], &mut b[0], c, r);
                self.rng_history[3 - i] = self.rng_current;
                all_good =
                    all_good && self.rng_history[3 - i] > -1.0 && self.rng_history[3 - i] < 1.0;
            }
            its += 1;
        }
    }

    #[inline]
    fn bend1(x: f32, d: f32) -> f32 {
        if d == 0.0 {
            return x;
        }
        // `auto a = 0.5 * d` is a double; x stays a float between the two steps.
        let a = 0.5 * d as f64;
        let mut x = x;
        x = (x as f64 - a * x as f64 * x as f64 + a) as f32;
        x = (x as f64 - a * x as f64 * x as f64 + a) as f32;
        x
    }

    pub fn attack(&mut self, lshape: LfoShape) {
        self.phase = 0.0;
        self.last_d_phase = 0.0;
        self.output_block = [0.0; BS];
        self.needs_random_restart = lshape == LfoShape::ShNoise || lshape == LfoShape::SmoothNoise;
        if self.needs_random_restart {
            self.phase = 1.000001;
        }
    }

    pub fn set_amplitude(&mut self, f: f32) {
        self.amplitude = f;
    }

    /// `process_block(r, d, lshape, reverse, tsScale, phaseDeformAngle)`.
    #[allow(clippy::too_many_arguments)]
    pub fn process_block(
        &mut self,
        storage: &Storage,
        samplerate: i32,
        rng: &mut SstRng,
        r: f32,
        d: f32,
        lshape: LfoShape,
        reverse: bool,
        ts_scale: f64,
        phase_deform_angle: f32,
    ) {
        let mut target: f32;
        if !self.random_primed
            && !self.needs_random_restart
            && (lshape == LfoShape::ShNoise || lshape == LfoShape::SmoothNoise)
        {
            self.restart_random_sequence(d as f64 * NOISE_DEFORM_TO_CORRELATION, rng);
        }
        let mut frate = self.last_f_rate;
        if r != self.last_rate
            || ts_scale != self.last_ts_scale
            || self.last_sr != samplerate as f32
        {
            // SimpleLFO calls srProvider->envelope_rate_linear_nowrap, which FloatyDelay routes
            // to FXConfig::envelopeRateLinear, i.e. Surge's (wrapping) envelope_rate_linear.
            frate = ts_scale * storage.envelope_rate_linear(-r) as f64;
            self.last_rate = r;
            self.last_f_rate = frate;
            self.last_ts_scale = ts_scale;
            self.last_sr = samplerate as f32;
        }
        self.phase += frate * if reverse { -1.0 } else { 1.0 };
        let mut phase_midpoint = 0i32;
        let mut phase_turned = false;
        if self.phase > 1.0 || self.phase < 0.0 {
            if lshape == LfoShape::ShNoise || lshape == LfoShape::SmoothNoise {
                let ud = d as f64 * NOISE_DEFORM_TO_CORRELATION;
                if self.needs_random_restart {
                    self.restart_random_sequence(ud, rng);
                    self.needs_random_restart = false;
                }
                let rv = rng.unif_pm1();
                let (a, b) = self.rng_state.split_at_mut(1);
                self.rng_current = correlated_noise_o2mk2(&mut a[0], &mut b[0], ud as f32, rv);
                self.rng_history[3] = self.rng_history[2];
                self.rng_history[2] = self.rng_history[1];
                self.rng_history[1] = self.rng_history[0];
                self.rng_history[0] = self.rng_current;
            }
            if self.phase > 1.0 {
                self.phase -= 1.0;
                let v = (frate / self.phase.max(0.00001)).round();
                phase_midpoint =
                    (v.clamp(i32::MIN as f64, i32::MAX as f64) as i32).clamp(0, BS as i32 - 1);
                phase_turned = true;
            } else {
                self.phase += 1.0;
            }
        }
        let phase = self.phase;
        match lshape {
            LfoShape::Sine => {
                let s;
                if phase_deform_angle == 0.0 {
                    s = -fastsin((2.0 * PI * (phase - 0.5)) as f32);
                } else {
                    let x = phase;
                    let g = -0.9999 * phase_deform_angle as f64;
                    let q = x / (1.0 - g);
                    if q < 0.25 {
                        s = -fastsin((2.0 * PI * (q - 0.5)) as f32);
                    } else {
                        let m = 0.5 / (1.0 - 0.5 * (1.0 - g));
                        let b = 0.25 * (1.0 - m * (1.0 - g));
                        let rr = m * x + b;
                        if rr > 0.25 && rr <= 0.75 {
                            s = -fastsin((2.0 * PI * (rr - 0.5)) as f32);
                        } else {
                            let q2 = q + 1.0 - 1.0 / (1.0 - g);
                            s = -fastsin((2.0 * PI * (q2 - 0.5)) as f32);
                        }
                    }
                }
                target = Self::bend1(s, d);
            }
            LfoShape::Ramp => target = Self::bend1((2.0 * phase - 1.0) as f32, d),
            LfoShape::DownRamp => target = Self::bend1((2.0 * (1.0 - phase) - 1.0) as f32, d),
            LfoShape::Tri => {
                let mut tphase = phase + 0.25;
                if tphase > 1.0 {
                    tphase -= 1.0;
                }
                target = Self::bend1(
                    (-1.0 + 4.0 * if tphase > 0.5 { 1.0 - tphase } else { tphase }) as f32,
                    d,
                );
            }
            LfoShape::Pulse => {
                if phase_deform_angle == 0.0 {
                    target = if phase < ((d + 1.0) * 0.5) as f64 {
                        1.0
                    } else {
                        -1.0
                    };
                } else {
                    let use_ramp = phase_deform_angle > 0.0;
                    let dw = phase_deform_angle.abs() as f64;
                    let pw = (d + 1.0) as f64 * 0.5;
                    let npw = if pw > 0.5 { 1.0 - pw } else { pw };
                    let rpw = npw * dw;
                    if phase < rpw / 2.0 || phase + rpw / 2.0 >= 1.0 {
                        let mut q = phase + rpw / 2.0;
                        if q > 1.0 {
                            q -= 1.0;
                        }
                        q /= rpw;
                        target = (2.0 * q - 1.0) as f32;
                        if !use_ramp {
                            target = fastsin((target as f64 * PI * 0.5) as f32);
                        }
                    } else if phase >= pw - rpw / 2.0 && phase < pw + rpw / 2.0 {
                        let mut q = phase - (pw - rpw / 2.0);
                        if q > 1.0 {
                            q -= 1.0;
                        }
                        if q < 0.0 {
                            q += 1.0;
                        }
                        q /= rpw;
                        target = (2.0 * (1.0 - q) - 1.0) as f32;
                        if !use_ramp {
                            target = fastsin((target as f64 * PI * 0.5) as f32);
                        }
                    } else {
                        target = if phase < pw { 1.0 } else { -1.0 };
                    }
                }
            }
            LfoShape::SmoothNoise => {
                let h = self.rng_history;
                target = cubic_ipol(h[3], h[2], h[1], h[0], phase as f32);
                if phase_deform_angle < 0.0 {
                    let lt = cubic_ipol(h[3], h[2], h[1], h[0], phase.sqrt() as f32);
                    target = -phase_deform_angle * lt + (1.0 + phase_deform_angle) * target;
                } else if phase_deform_angle > 0.0 {
                    let lt = cubic_ipol(
                        h[3],
                        h[2],
                        h[1],
                        h[0],
                        (phase * phase * phase * phase) as f32,
                    );
                    target = phase_deform_angle * lt + (1.0 - phase_deform_angle) * target;
                }
            }
            LfoShape::ShNoise => {
                target = self.rng_current;
                if phase_deform_angle > 0.0 {
                    let lt = (self.rng_history[1] as f64
                        + (self.rng_current - self.rng_history[1]) as f64 * phase)
                        as f32;
                    target = phase_deform_angle * lt + (1.0 - phase_deform_angle) * target;
                } else if phase_deform_angle < 0.0 {
                    let lt = (self.rng_current as f64 * (1.0 - phase)) as f32;
                    target = -phase_deform_angle * lt + (1.0 + phase_deform_angle) * target;
                }
            }
            LfoShape::RandomTrigger => {
                if phase_turned && rng.unif_pm1() > -d {
                    self.rnd_trig_countdown =
                        (0.01 * samplerate as f64 * (1.0 / BS as f32) as f64).round() as i32;
                }
                if self.rnd_trig_countdown > 0 {
                    self.rnd_trig_countdown -= 1;
                    target = 1.0;
                } else {
                    target = -1.0;
                }
            }
            LfoShape::SawTriRamp => {
                let q = phase_deform_angle as f64 * 0.5 + 0.5;
                let res: f32 = if q == 0.0 {
                    (1.0 - phase) as f32
                } else if q == 1.0 {
                    phase as f32
                } else if phase < q {
                    (phase / q) as f32
                } else {
                    ((q - phase) / (1.0 - q) + 1.0) as f32
                };
                target = Self::bend1(2.0 * res - 1.0, d);
            }
        }
        target *= self.amplitude;
        if phase_midpoint > 0
            && ((lshape == LfoShape::Pulse && phase_deform_angle == 0.0)
                || lshape == LfoShape::ShNoise
                || lshape == LfoShape::RandomTrigger)
        {
            for i in 0..phase_midpoint as usize {
                self.output_block[i] = self.last_target;
            }
            for i in phase_midpoint as usize..BS {
                self.output_block[i] = target;
            }
        } else {
            let d_o = (target - self.last_target) * (1.0 / BS as f32);
            for i in 0..BS {
                self.output_block[i] = self.last_target + d_o * i as f32;
            }
        }
        self.last_target = target;
    }
}
