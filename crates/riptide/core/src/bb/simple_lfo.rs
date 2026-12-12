// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/SimpleLFO.h` (Copyright 2023 Paul Walker and the Surge
//! Synth Team, various authors; GPL-3.0-or-later).
//!
//! The C++ holds the `SRProvider` and an external `dsp::RNG`; here both are passed per call
//! (`sr: &P`, `rng: &SurgeRng`). `attackForDisplay` switches to a fixed-seed display generator
//! (the RNG's `dg` upstream), which this port keeps inside the LFO.
#![allow(non_camel_case_types)]

use super::discrete_stages_envelope::SrProvider;
use super::fast_math::fastsin;
use super::rng::SurgeRng;
#[allow(unused_imports)]
use crate::util::*;

const M_PI: f64 = core::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Shape {
    SINE,
    RAMP,
    DOWN_RAMP,
    TRI,
    PULSE,
    SMOOTH_NOISE,
    SH_NOISE,
    RANDOM_TRIGGER,
    SAW_TRI_RAMP,
}

impl Shape {
    pub fn from_i32(i: i32) -> Option<Shape> {
        use Shape::*;
        Some(match i {
            0 => SINE,
            1 => RAMP,
            2 => DOWN_RAMP,
            3 => TRI,
            4 => PULSE,
            5 => SMOOTH_NOISE,
            6 => SH_NOISE,
            7 => RANDOM_TRIGGER,
            8 => SAW_TRI_RAMP,
            _ => return None,
        })
    }
}

// private copies (TODO(dedupe): bb::correlated_noise / bb::interpolators)

/// sst `dsp::correlated_noise_o2mk2_supplied_value`. The SSE `rsqrt_ss` estimate is replaced
/// by an exact `1/sqrt` (rsqrt_ss has ~12 bit precision; differences are below 4e-4 relative).
#[inline]
fn correlated_noise_o2mk2_supplied_value(
    lastval: &mut f32,
    lastval2: &mut f32,
    correlation: f32,
    bipolar_uniform_rand_value: f32,
) -> f32 {
    let mut wf = correlation;
    let mut wfabs = wf.abs() * 0.8;
    // wfabs = 1.f - (1.f-wfabs)*(1.f-wfabs);
    wfabs = 2.0 * wfabs - wfabs * wfabs;

    if wf > 0.0 {
        wf = wfabs;
    } else {
        wf = -wfabs;
    }
    let mut m = 1.0 - wfabs;
    // float m = 1.f/sqrt(1.f-wfabs);
    m = 1.0 / m.sqrt();
    // if (wf>0.f) m *= 1 + wf*8;

    let rand11 = bipolar_uniform_rand_value;
    *lastval2 = rand11 * (1.0 - wfabs) - wf * *lastval2;
    *lastval = *lastval2 * (1.0 - wfabs) - wf * *lastval;
    *lastval * m
}

/// sst `dsp::cubic_ipol`.
#[inline]
fn cubic_ipol(y0: f32, y1: f32, y2: f32, y3: f32, mu: f32) -> f32 {
    let mu2 = mu * mu;
    let a0 = y3 - y2 - y0 + y1;
    let a1 = y0 - y1 - a0;
    let a2 = y2 - y0;
    let a3 = y1;
    a0 * mu * mu2 + a1 * mu2 + a2 * mu + a3
}

#[derive(Clone)]
pub struct SimpleLFO<const BLOCK_SIZE: usize, const CLAMP_DEFORM: bool = false> {
    pub rng_state: [f32; 2],
    pub rng_history: [f32; 4],
    pub rng_current: f32,

    pub last_target: f32,
    pub output_block: [f32; BLOCK_SIZE],
    /// double so temposynced rates don't drift against the host
    pub phase: f64,

    /// the noise shapes prime on first use, so construction draws nothing
    pub random_primed: bool,
    pub needs_random_restart: bool,
    pub last_d_phase: f32,
    pub amplitude: f32,
    pub rnd_trig_countdown: i32,

    pub last_rate: f32,
    pub last_sr: f32,
    pub last_f_rate: f64,
    pub last_ts_scale: f64,

    use_display_rng: bool,
    display_rng: SurgeRng,
}

impl<const BLOCK_SIZE: usize, const CLAMP_DEFORM: bool> Default
    for SimpleLFO<BLOCK_SIZE, CLAMP_DEFORM>
{
    fn default() -> Self {
        Self::new()
    }
}

impl<const BLOCK_SIZE: usize, const CLAMP_DEFORM: bool> SimpleLFO<BLOCK_SIZE, CLAMP_DEFORM> {
    const BLOCK_SIZE_CHECK: () = assert!(
        BLOCK_SIZE >= 8 && (BLOCK_SIZE & (BLOCK_SIZE - 1)) == 0,
        "Block size must be power of 2 8 or above."
    );
    pub const BLOCK_SIZE_INV: f32 = 1.0 / BLOCK_SIZE as f32;

    /// full deform as noise correlation pushes the correlated noise out of bounds
    pub const NOISE_DEFORM_TO_CORRELATION: f64 = 0.8;

    pub fn new() -> Self {
        #[allow(clippy::let_unit_value)]
        let _ = Self::BLOCK_SIZE_CHECK;
        Self {
            rng_state: [0.0; 2],
            rng_history: [0.0; 4],
            rng_current: 0.0,
            last_target: 0.0,
            output_block: [0.0; BLOCK_SIZE],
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
            use_display_rng: false,
            display_rng: SurgeRng::new(525600 + 8675309),
        }
    }

    #[inline]
    fn urng(&self, rng: &SurgeRng) -> f32 {
        if self.use_display_rng {
            self.display_rng.unifpm1()
        } else {
            rng.unifpm1()
        }
    }

    #[inline]
    fn next_correlated(&mut self, rng: &SurgeRng, corr: f32) -> f32 {
        let v = self.urng(rng);
        let [ref mut a, ref mut b] = self.rng_state;
        correlated_noise_o2mk2_supplied_value(a, b, corr, v)
    }

    pub fn restart_random_sequence(&mut self, rng: &SurgeRng, corr: f64) {
        self.random_primed = true;
        self.rng_state[0] = self.urng(rng);
        self.rng_state[1] = self.urng(rng);
        // We have to restart and make sure the correlation filter works so do two things
        // First, warm it up with a quick blast. Second, if it does produce out of bound value
        // then try again.
        for _ in 0..50 {
            self.rng_current = self.next_correlated(rng, corr as f32);
        }
        let mut its = 0;
        let mut all_good = false;
        while its < 20 && !all_good {
            all_good = true;
            for i in 0..4 {
                self.rng_current = self.next_correlated(rng, corr as f32);
                self.rng_history[3 - i] = self.rng_current;
                all_good =
                    all_good && self.rng_history[3 - i] > -1.0 && self.rng_history[3 - i] < 1.0;
            }
            its += 1;
        }
    }

    #[inline]
    pub fn bend1(&self, x: f32, d: f32) -> f32 {
        if d == 0.0 {
            return x;
        }
        let d = if CLAMP_DEFORM { d.clamp(-3.0, 3.0) } else { d };
        let a = 0.5 * d as f64;

        let mut x = x;
        x = (x as f64 - a * x as f64 * x as f64 + a) as f32;
        x = (x as f64 - a * x as f64 * x as f64 + a) as f32;
        x
    }

    pub fn attack_for_display(&mut self, lshape: i32) {
        self.attack(lshape);

        self.display_rng.reseed(525600 + 8675309);
        self.use_display_rng = true;

        self.output_block = [0.0; BLOCK_SIZE];

        // the display generator is self-contained so no external rng is needed
        let dummy = SurgeRng::new(1);
        self.rng_state[0] = self.urng(&dummy);
        self.rng_state[1] = self.urng(&dummy);
        for i in 0..4 {
            self.rng_current = self.next_correlated(&dummy, 0.0);
            self.rng_history[3 - i] = self.rng_current;
        }
        self.last_d_phase = 0.0;
        self.amplitude = 1.0;
    }

    pub fn attack(&mut self, lshape: i32) {
        self.phase = 0.0;
        self.last_d_phase = 0.0;
        self.output_block = [0.0; BLOCK_SIZE];

        // a non-noise shape must clear this or applyPhaseOffset clamps instead of wrapping
        self.needs_random_restart =
            lshape == Shape::SH_NOISE as i32 || lshape == Shape::SMOOTH_NOISE as i32;
        if self.needs_random_restart {
            self.phase = 1.000001;
        }
    }

    pub fn apply_phase_offset(&mut self, d_phase: f32) {
        if d_phase != self.last_d_phase {
            self.phase += (d_phase - self.last_d_phase) as f64;
            if self.phase > 1.0 && !self.needs_random_restart {
                self.phase -= 1.0;
            }
            if self.needs_random_restart {
                self.phase = self.phase.clamp(0.0, 1.999999);
            }
        }
        self.last_d_phase = d_phase;
    }

    #[inline]
    pub fn set_amplitude(&mut self, f: f32) {
        self.amplitude = f;
    }

    pub fn freeze(&mut self) {
        let lt = self.last_target;
        for f in self.output_block.iter_mut() {
            *f = lt;
        }
    }

    /// Fill `output_block` for one block. `r` is the rate (log2 Hz-ish: the phase advances by
    /// `envelope_rate_linear_nowrap(-r)` per block), `d` the deform, `lshape` a [`Shape`].
    #[inline]
    pub fn process_block<P: SrProvider>(
        &mut self,
        sr: &P,
        rng: &SurgeRng,
        r: f32,
        d: f32,
        lshape: i32,
        reverse: bool,
        ts_scale: f64,
        phase_deform_angle: f32,
    ) {
        let mut target: f32;
        let is_noise = lshape == Shape::SH_NOISE as i32 || lshape == Shape::SMOOTH_NOISE as i32;

        // an un-attacked noise lfo still needs a history to read its first cycle from
        if !self.random_primed && !self.needs_random_restart && is_noise {
            self.restart_random_sequence(rng, d as f64 * Self::NOISE_DEFORM_TO_CORRELATION);
        }

        let mut frate = self.last_f_rate;
        if r != self.last_rate || ts_scale != self.last_ts_scale || self.last_sr != sr.samplerate()
        {
            frate = ts_scale * sr.envelope_rate_linear_nowrap(-r) as f64;
            self.last_rate = r;
            self.last_f_rate = frate;
            self.last_ts_scale = ts_scale;
            self.last_sr = sr.samplerate();
        }
        self.phase += frate * if reverse { -1.0 } else { 1.0 };
        let mut phase_midpoint: usize = 0;
        let mut phase_turned = false;

        if self.phase > 1.0 || self.phase < 0.0 {
            if is_noise {
                let ud = d as f64 * Self::NOISE_DEFORM_TO_CORRELATION;
                if self.needs_random_restart {
                    self.restart_random_sequence(rng, ud);
                    self.needs_random_restart = false;
                }
                self.rng_current = self.next_correlated(rng, ud as f32);

                self.rng_history[3] = self.rng_history[2];
                self.rng_history[2] = self.rng_history[1];
                self.rng_history[1] = self.rng_history[0];

                self.rng_history[0] = self.rng_current;
            }
            if self.phase > 1.0 {
                self.phase -= 1.0;
                let pm = (frate / self.phase.max(0.00001)).round();
                phase_midpoint = (pm as i32).clamp(0, BLOCK_SIZE as i32 - 1) as usize;
                phase_turned = true;
            } else {
                self.phase += 1.0;
            }
        }
        let phase = self.phase;
        let shp = Shape::from_i32(lshape);
        match shp {
            Some(Shape::SINE) => {
                // target = bend1(std::sin(2.0 * M_PI * phase), d);
                // -sin(x-pi) == sin(x) but since phase[0,1] and fast [-pi,pi] this gets us
                let s: f32;
                if phase_deform_angle == 0.0 {
                    s = -fastsin((2.0 * M_PI * (phase - 0.5)) as f32);
                } else {
                    let x = phase;
                    let g = -0.9999 * phase_deform_angle as f64;
                    let q = x / (1.0 - g);
                    if q < 0.25 {
                        s = -fastsin((2.0 * M_PI * (q - 0.5)) as f32);
                    } else {
                        let m = 0.5 / (1.0 - 0.5 * (1.0 - g));
                        let b = 0.25 * (1.0 - m * (1.0 - g));
                        let r = m * x + b;
                        if r > 0.25 && r <= 0.75 {
                            s = -fastsin((2.0 * M_PI * (r - 0.5)) as f32);
                        } else {
                            let q2 = q + 1.0 - 1.0 / (1.0 - g);
                            s = -fastsin((2.0 * M_PI * (q2 - 0.5)) as f32);
                        }
                    }
                }

                target = self.bend1(s, d);
            }
            Some(Shape::RAMP) => target = self.bend1((2.0 * phase - 1.0) as f32, d),
            Some(Shape::DOWN_RAMP) => target = self.bend1((2.0 * (1.0 - phase) - 1.0) as f32, d),
            Some(Shape::TRI) => {
                let mut tphase = phase + 0.25;
                if tphase > 1.0 {
                    tphase -= 1.0;
                }
                let v = -1.0 + 4.0 * if tphase > 0.5 { 1.0 - tphase } else { tphase };
                target = self.bend1(v as f32, d);
            }
            Some(Shape::PULSE) => {
                if phase_deform_angle == 0.0 {
                    target = if phase < (d + 1.0) as f64 * 0.5 {
                        1.0
                    } else {
                        -1.0
                    };
                } else {
                    let use_ramp = phase_deform_angle > 0.0;
                    let dw = phase_deform_angle.abs();

                    // OK so what we want to do is smooth the upswing and downswing
                    // the width of the pulse is (d+1)*0.5 but we always want the shorter
                    // pulse
                    let pw = (d + 1.0) as f64 * 0.5;
                    let npw = if pw > 0.5 { 1.0 - pw } else { pw };
                    let rpw = npw * dw as f64;

                    // are we in the upswing period
                    if phase < rpw / 2.0 || phase + rpw / 2.0 >= 1.0 {
                        let mut q = phase + rpw / 2.0;
                        if q > 1.0 {
                            q -= 1.0;
                        }
                        q /= rpw;
                        target = (2.0 * q - 1.0) as f32;
                        if !use_ramp {
                            target = fastsin((target as f64 * M_PI * 0.5) as f32);
                        }
                    }
                    // or the downswing
                    else if phase >= pw - rpw / 2.0 && phase < pw + rpw / 2.0 {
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
                            target = fastsin((target as f64 * M_PI * 0.5) as f32);
                        }
                    } else {
                        target = if phase < pw { 1.0 } else { -1.0 };
                    }
                }
            }
            Some(Shape::SMOOTH_NOISE) => {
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
            Some(Shape::SH_NOISE) => {
                target = self.rng_current;
                if phase_deform_angle > 0.0 {
                    // we want if phase = 1 current if phase = 0 rngHistory[1]
                    let lt = self.rng_history[1] as f64
                        + (self.rng_current - self.rng_history[1]) as f64 * phase;
                    target = (phase_deform_angle as f64 * lt
                        + (1.0 - phase_deform_angle) as f64 * target as f64)
                        as f32;
                } else if phase_deform_angle < 0.0 {
                    let lt = self.rng_current as f64 * (1.0 - phase);
                    target = (-phase_deform_angle as f64 * lt
                        + (1.0 + phase_deform_angle) as f64 * target as f64)
                        as f32;
                }
            }
            Some(Shape::RANDOM_TRIGGER) => {
                if phase_turned && self.urng(rng) > -d {
                    // 10 ms triggers according to spec so thats 1% of sample rate
                    self.rnd_trig_countdown =
                        (0.01 * sr.samplerate() as f64 * Self::BLOCK_SIZE_INV as f64).round()
                            as i32;
                }
                if self.rnd_trig_countdown > 0 {
                    self.rnd_trig_countdown -= 1;
                    target = 1.0;
                } else {
                    target = -1.0;
                }
            }
            Some(Shape::SAW_TRI_RAMP) => {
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

                target = self.bend1(2.0 * res - 1.0, d);
            }
            None => target = 0.0,
        }
        target *= self.amplitude;
        let step_shape = (shp == Some(Shape::PULSE) && phase_deform_angle == 0.0)
            || shp == Some(Shape::SH_NOISE)
            || shp == Some(Shape::RANDOM_TRIGGER);
        if phase_midpoint > 0 && step_shape {
            for i in 0..phase_midpoint {
                self.output_block[i] = self.last_target;
            }
            for i in phase_midpoint..BLOCK_SIZE {
                self.output_block[i] = target;
            }
        } else {
            let d_o = (target - self.last_target) * Self::BLOCK_SIZE_INV;
            for i in 0..BLOCK_SIZE {
                self.output_block[i] = self.last_target + d_o * i as f32;
            }
        }
        self.last_target = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Storage;
    use crate::BLOCK_SIZE as BS;

    #[test]
    fn shapes_bounded_with_right_period() {
        for srhz in [44100.0f32, 48000.0, 96000.0] {
            let st = Storage::new(srhz);
            let rng = SurgeRng::new(42);
            // rate r: frequency = 2^r Hz (envelope_rate_linear_nowrap(-r) = BS * 2^r / sr)
            let r = 1.0f32; // 2 Hz
            for shape in 0..9 {
                for d in [-1.0f32, 0.0, 0.5, 1.0] {
                    for pda in [-0.7f32, 0.0, 0.6] {
                        let mut lfo = SimpleLFO::<BS>::new();
                        lfo.attack(shape);
                        let nblocks = (2.05 * srhz / BS as f32) as usize; // 2.05 s
                        let mut wraps = 0;
                        let mut last_phase = lfo.phase;
                        for _ in 0..nblocks {
                            lfo.process_block(&*st, &rng, r, d, shape, false, 1.0, pda);
                            for v in lfo.output_block {
                                assert!(v.is_finite());
                                assert!(v.abs() <= 1.0 + 1e-5, "shape {shape} d {d} v {v}");
                            }
                            if lfo.phase < last_phase {
                                wraps += 1;
                            }
                            last_phase = lfo.phase;
                        }
                        // 2 Hz for 2 s = 4 cycles (noise shapes start primed at phase>1)
                        assert!((4..=5).contains(&wraps), "shape {shape} wraps {wraps}");
                    }
                }
            }
        }
    }

    #[test]
    fn sine_matches_sin() {
        let st = Storage::new(48000.0);
        let rng = SurgeRng::new(1);
        let mut lfo = SimpleLFO::<BS>::new();
        lfo.attack(0);
        for _ in 0..200 {
            lfo.process_block(&*st, &rng, 0.0, 0.0, 0, false, 1.0, 0.0);
            let expect = (2.0 * M_PI * lfo.phase).sin() as f32;
            assert!((lfo.last_target - expect).abs() < 1e-4);
        }
    }

    /// Dumps the scenario of `/private/tmp/claude-501/riptide-ref/bb-mod/ref.cpp` for the C++
    /// comparison (`cargo test ... -- --ignored dump_ref`).
    #[test]
    #[ignore]
    fn dump_ref_lfo() {
        use super::super::discrete_stages_envelope::test_support::ExactSr;
        use std::io::Write;
        let mut f =
            std::fs::File::create("/private/tmp/claude-501/riptide-ref/bb-mod/rust_lfo.txt")
                .unwrap();
        let sr = ExactSr::<16> { sr: 48000.0 };
        let rng = SurgeRng::new(1);
        for shape in [0, 1, 2, 3, 4, 8] {
            for d in [0.0f32, 0.4, -0.5] {
                for pda in [0.0f32, 0.3, -0.6] {
                    let mut lfo = SimpleLFO::<16>::new();
                    lfo.attack(shape);
                    for _ in 0..400 {
                        lfo.process_block(&sr, &rng, 1.3, d, shape, false, 1.0, pda);
                        for v in lfo.output_block {
                            writeln!(f, "{:.9e}", v).unwrap();
                        }
                    }
                }
            }
        }
    }
}
