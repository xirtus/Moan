// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/shared/chowdsp_DelayLine.h/.cpp` and `chowdsp_DelayInterpolation.h`
//! (Surge XT, GPL-3.0-or-later; ChowDSP code by Jatin Chowdhury, adapted from the JUCE
//! `dsp::DelayLine`).
//!
//! The buffer is double-written (`[w]` and `[w + totalSize]`) so interpolation never wraps; the
//! read/write pointers run backwards with the same (slightly odd) wrap rule as upstream, which
//! visits `0, T-1, ..., 1, T, T-1, ...`.
use alloc::vec;
use alloc::vec::Vec;
use core::ops::{Add, Mul, Sub};
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Sample types a delay line can hold (`float` and the spring reverb's `F32x4`).
pub trait DlSample:
    Copy + Default + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self>
{
    fn splat(f: f32) -> Self;
}
impl DlSample for f32 {
    #[inline]
    fn splat(f: f32) -> Self {
        f
    }
}

/// Four-lane float vector (sst `F32x4`), lane-wise arithmetic.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct F32x4(pub [f32; 4]);
impl Add for F32x4 {
    type Output = F32x4;
    #[inline]
    fn add(self, o: F32x4) -> F32x4 {
        F32x4([
            self.0[0] + o.0[0],
            self.0[1] + o.0[1],
            self.0[2] + o.0[2],
            self.0[3] + o.0[3],
        ])
    }
}
impl Sub for F32x4 {
    type Output = F32x4;
    #[inline]
    fn sub(self, o: F32x4) -> F32x4 {
        F32x4([
            self.0[0] - o.0[0],
            self.0[1] - o.0[1],
            self.0[2] - o.0[2],
            self.0[3] - o.0[3],
        ])
    }
}
impl Mul for F32x4 {
    type Output = F32x4;
    #[inline]
    fn mul(self, o: F32x4) -> F32x4 {
        F32x4([
            self.0[0] * o.0[0],
            self.0[1] * o.0[1],
            self.0[2] * o.0[2],
            self.0[3] * o.0[3],
        ])
    }
}
impl DlSample for F32x4 {
    #[inline]
    fn splat(f: f32) -> Self {
        F32x4([f; 4])
    }
}

/// `DelayLineInterpolationTypes::*`.
pub trait Interpolation: Default {
    fn reset(&mut self, _total_size: i32) {}
    fn update_internal_variables(&mut self, _delay_int: &mut i32, _delay_frac: &mut f32) {}
    fn call<S: DlSample>(
        &mut self,
        buffer: &[S],
        delay_int: usize,
        delay_frac: f32,
        state: &mut S,
    ) -> S;
}

/// No interpolation.
#[derive(Default, Clone, Copy)]
pub struct InterpNone;
impl Interpolation for InterpNone {
    #[inline]
    fn call<S: DlSample>(&mut self, buffer: &[S], delay_int: usize, _f: f32, _s: &mut S) -> S {
        buffer[delay_int]
    }
}

/// Linear interpolation.
#[derive(Default, Clone, Copy)]
pub struct InterpLinear;
impl Interpolation for InterpLinear {
    #[inline]
    fn call<S: DlSample>(
        &mut self,
        buffer: &[S],
        delay_int: usize,
        delay_frac: f32,
        _s: &mut S,
    ) -> S {
        let value1 = buffer[delay_int];
        let value2 = buffer[delay_int + 1];
        value1 + S::splat(delay_frac) * (value2 - value1)
    }
}

/// 3rd-order Lagrange interpolation.
#[derive(Default, Clone, Copy)]
pub struct InterpLagrange3rd;
impl Interpolation for InterpLagrange3rd {
    #[inline]
    fn update_internal_variables(&mut self, delay_int: &mut i32, delay_frac: &mut f32) {
        if *delay_int >= 1 {
            *delay_frac += 1.0;
            *delay_int -= 1;
        }
    }
    #[inline]
    fn call<S: DlSample>(
        &mut self,
        buffer: &[S],
        delay_int: usize,
        delay_frac: f32,
        _s: &mut S,
    ) -> S {
        let value1 = buffer[delay_int];
        let value2 = buffer[delay_int + 1];
        let value3 = buffer[delay_int + 2];
        let value4 = buffer[delay_int + 3];
        let d1 = delay_frac - 1.0;
        let d2 = delay_frac - 2.0;
        let d3 = delay_frac - 3.0;
        let c1 = -d1 * d2 * d3 / 6.0;
        let c2 = d2 * d3 * 0.5;
        let c3 = -d1 * d3 * 0.5;
        let c4 = d1 * d2 / 6.0;
        value1 * S::splat(c1)
            + S::splat(delay_frac)
                * (value2 * S::splat(c2) + value3 * S::splat(c3) + value4 * S::splat(c4))
    }
}

/// 5th-order Lagrange interpolation.
#[derive(Default, Clone, Copy)]
pub struct InterpLagrange5th;
impl Interpolation for InterpLagrange5th {
    #[inline]
    fn update_internal_variables(&mut self, delay_int: &mut i32, delay_frac: &mut f32) {
        if *delay_int >= 2 {
            *delay_frac += 2.0;
            *delay_int -= 2;
        }
    }
    #[inline]
    fn call<S: DlSample>(
        &mut self,
        buffer: &[S],
        delay_int: usize,
        delay_frac: f32,
        _s: &mut S,
    ) -> S {
        let v = |i: usize| buffer[delay_int + i];
        let d1 = delay_frac - 1.0;
        let d2 = delay_frac - 2.0;
        let d3 = delay_frac - 3.0;
        let d4 = delay_frac - 4.0;
        let d5 = delay_frac - 5.0;
        let c1 = -d1 * d2 * d3 * d4 * d5 / 120.0;
        let c2 = d2 * d3 * d4 * d5 / 24.0;
        let c3 = -d1 * d3 * d4 * d5 / 12.0;
        let c4 = d1 * d2 * d4 * d5 / 12.0;
        let c5 = -d1 * d2 * d3 * d5 / 24.0;
        let c6 = d1 * d2 * d3 * d4 / 120.0;
        v(0) * S::splat(c1)
            + S::splat(delay_frac)
                * (v(1) * S::splat(c2)
                    + v(2) * S::splat(c3)
                    + v(3) * S::splat(c4)
                    + v(4) * S::splat(c5)
                    + v(5) * S::splat(c6))
    }
}

/// 1st-order Thiran allpass interpolation (stateful).
#[derive(Default, Clone, Copy)]
pub struct InterpThiran {
    alpha: f64,
}
impl Interpolation for InterpThiran {
    #[inline]
    fn update_internal_variables(&mut self, delay_int: &mut i32, delay_frac: &mut f32) {
        if *delay_frac < 0.618 && *delay_int >= 1 {
            *delay_frac += 1.0;
            *delay_int -= 1;
        }
        self.alpha = ((1.0 - *delay_frac) / (1.0 + *delay_frac)) as f64;
    }
    #[inline]
    fn call<S: DlSample>(&mut self, buffer: &[S], delay_int: usize, _f: f32, state: &mut S) -> S {
        let value1 = buffer[delay_int];
        let value2 = buffer[delay_int + 1];
        let output = value2 + S::splat(self.alpha as f32) * (value1 - *state);
        *state = output;
        output
    }
}

const SAMPLE_PAD: usize = 4;

/// `chowdsp::DelayLine<SampleType, InterpolationType>`.
pub struct DelayLine<S: DlSample, I: Interpolation> {
    interpolator: I,
    buffers: Vec<Vec<S>>,
    v: Vec<S>,
    write_pos: Vec<i32>,
    read_pos: Vec<i32>,
    delay: f32,
    delay_frac: f32,
    delay_int: i32,
    total_size: i32,
}

impl<S: DlSample, I: Interpolation> DelayLine<S, I> {
    /// `DelayLine(maximumDelayInSamples)`; no memory is allocated until [`DelayLine::prepare`].
    pub fn new(maximum_delay_in_samples: i32) -> Self {
        assert!(maximum_delay_in_samples >= 0);
        DelayLine {
            interpolator: I::default(),
            buffers: Vec::new(),
            v: Vec::new(),
            write_pos: Vec::new(),
            read_pos: Vec::new(),
            delay: 0.0,
            delay_frac: 0.0,
            delay_int: 0,
            total_size: 4.max(maximum_delay_in_samples + 1),
        }
    }

    pub fn set_delay(&mut self, new_delay_in_samples: f32) {
        let upper_limit = (self.total_size - 1) as f32;
        // std::clamp (NaN passes through, as upstream)
        let d = if new_delay_in_samples < 0.0 {
            0.0
        } else if upper_limit < new_delay_in_samples {
            upper_limit
        } else {
            new_delay_in_samples
        };
        self.delay = d;
        self.delay_int = d.floor() as i32;
        self.delay_frac = d - self.delay_int as f32;
        self.interpolator
            .update_internal_variables(&mut self.delay_int, &mut self.delay_frac);
    }

    pub fn get_delay(&self) -> f32 {
        self.delay
    }

    /// `prepare({sampleRate, blockSize, numChannels})` (only the channel count matters).
    pub fn prepare(&mut self, num_channels: usize) {
        assert!(num_channels > 0);
        let len = 2 * self.total_size as usize + SAMPLE_PAD;
        if self.buffers.len() != num_channels || self.buffers.first().map(|b| b.len()) != Some(len)
        {
            self.buffers = (0..num_channels).map(|_| vec![S::default(); len]).collect();
        }
        self.write_pos.resize(num_channels, 0);
        self.read_pos.resize(num_channels, 0);
        self.v.resize(num_channels, S::default());
        self.interpolator.reset(self.total_size);
        self.reset();
    }

    pub fn reset(&mut self) {
        for p in self.write_pos.iter_mut() {
            *p = 0;
        }
        for p in self.read_pos.iter_mut() {
            *p = 0;
        }
        for v in self.v.iter_mut() {
            *v = S::default();
        }
        for b in self.buffers.iter_mut() {
            for x in b.iter_mut() {
                *x = S::default();
            }
        }
    }

    #[inline]
    pub fn push_sample(&mut self, channel: usize, sample: S) {
        let w = self.write_pos[channel] as usize;
        let ts = self.total_size as usize;
        let b = &mut self.buffers[channel];
        b[w] = sample;
        b[w + ts] = sample;
        let mut nw = self.write_pos[channel] + self.total_size - 1;
        nw = if nw > self.total_size {
            nw - self.total_size
        } else {
            nw
        };
        self.write_pos[channel] = nw;
    }

    #[inline]
    pub fn pop_sample(&mut self, channel: usize) -> S {
        let r = self.interpolate_sample(channel);
        self.increment_read_pointer(channel);
        r
    }

    #[inline]
    pub fn pop_sample_with_delay(
        &mut self,
        channel: usize,
        delay_in_samples: f32,
        update_read_pointer: bool,
    ) -> S {
        self.set_delay(delay_in_samples);
        let r = self.interpolate_sample(channel);
        if update_read_pointer {
            self.increment_read_pointer(channel);
        }
        r
    }

    #[inline]
    pub fn increment_read_pointer(&mut self, channel: usize) {
        let mut nr = self.read_pos[channel] + self.total_size - 1;
        nr = if nr > self.total_size {
            nr - self.total_size
        } else {
            nr
        };
        self.read_pos[channel] = nr;
    }

    #[inline]
    fn interpolate_sample(&mut self, channel: usize) -> S {
        let index = (self.read_pos[channel] + self.delay_int) as usize;
        let state = &mut self.v[channel];
        self.interpolator
            .call(&self.buffers[channel], index, self.delay_frac, state)
    }
}
