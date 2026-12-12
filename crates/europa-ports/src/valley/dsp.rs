// SPDX-License-Identifier: GPL-3.0-or-later
//! Valley DSP building blocks (ValleyRackFree `src/dsp`, (C) Valley Audio Soft, Dale Johnson,
//! GPL-3.0-or-later): linear-interpolating delay, allpass, one-pole filters, tri/saw LFO,
//! linear envelope and the tanh-like drive. Upstream quirks are kept (see the notes).

use alloc::vec;
use alloc::vec::Vec;

/// `expf(double)`: the argument is narrowed to float first.
#[inline]
fn expf_d(x: f64) -> f64 {
    libm::exp((x as f32) as f64) as f32 as f64
}

/// `InterpDelay<double>`.
#[derive(Clone)]
pub struct InterpDelay {
    pub input: f64,
    pub output: f64,
    buffer: Vec<f64>,
    w: i64,
    t: i64,
    f: f64,
    l: i64,
}

impl InterpDelay {
    pub fn new(max_length: u64, init_delay: u64) -> Self {
        let l = max_length as i64;
        let mut d = InterpDelay { input: 0.0, output: 0.0, buffer: vec![0.0; l as usize], w: 0, t: 0, f: 0.0, l };
        d.set_delay_time(init_delay as f64);
        d
    }
    #[inline]
    pub fn process(&mut self) {
        self.buffer[self.w as usize] = self.input;
        let mut r = self.w - self.t;
        if r < 0 {
            r += self.l;
        }
        self.w += 1;
        if self.w == self.l {
            self.w = 0;
        }
        let mut upper = r - 1;
        if upper < 0 {
            upper += self.l;
        }
        let a = self.buffer[r as usize];
        let b = self.buffer[upper as usize];
        self.output = a + self.f * (b - a);
    }
    #[inline]
    pub fn tap(&self, i: i64) -> f64 {
        let mut j = self.w - i;
        if j < 0 {
            j += self.buffer.len() as i64;
        }
        self.buffer[j as usize]
    }
    #[inline]
    pub fn set_delay_time(&mut self, mut t: f64) {
        if t >= self.l as f64 {
            t = (self.l - 1) as f64;
        }
        if t < 0.0 {
            t = 0.0;
        }
        self.t = t as i64;
        self.f = t - self.t as f64;
    }
    pub fn clear(&mut self) {
        self.buffer.iter_mut().for_each(|x| *x = 0.0);
        self.input = 0.0;
        self.output = 0.0;
    }
}

/// `AllpassFilter<double>`.
#[derive(Clone)]
pub struct AllpassFilter {
    pub input: f64,
    pub output: f64,
    pub delay: InterpDelay,
    gain: f64,
    in_sum: f64,
}

impl Default for AllpassFilter {
    fn default() -> Self {
        AllpassFilter::new(512, 0, 0.0)
    }
}

impl AllpassFilter {
    pub fn new(max_delay: i64, init_delay: i64, gain: f64) -> Self {
        AllpassFilter { input: 0.0, output: 0.0, delay: InterpDelay::new(max_delay as u64, init_delay as u64), gain, in_sum: 0.0 }
    }
    #[inline]
    pub fn process(&mut self) -> f64 {
        self.in_sum = self.input + self.delay.output * self.gain;
        self.output = self.delay.output + self.in_sum * self.gain * -1.0;
        self.delay.input = self.in_sum;
        self.delay.process();
        self.output
    }
    pub fn clear(&mut self) {
        self.input = 0.0;
        self.output = 0.0;
        self.in_sum = 0.0;
        self.delay.clear();
    }
    pub fn set_gain(&mut self, g: f64) {
        self.gain = g;
    }
}

/// `OnePoleLPFilter`. Coefficients only change when the cutoff changes (a sample-rate change
/// alone keeps the old ones, as upstream).
#[derive(Clone)]
pub struct OnePoleLp {
    pub input: f64,
    pub output: f64,
    inv_sr: f64,
    cutoff: f64,
    a: f64,
    b: f64,
    z: f64,
}

impl OnePoleLp {
    pub fn new(cutoff: f64) -> Self {
        let mut f = OnePoleLp { input: 0.0, output: 0.0, inv_sr: 1.0 / 44100.0, cutoff: 0.0, a: 0.0, b: 0.0, z: 0.0 };
        f.set_sample_rate(44100.0);
        f.set_cutoff(cutoff);
        f
    }
    #[inline]
    pub fn process(&mut self) -> f64 {
        self.z = self.a * self.input + self.z * self.b;
        self.output = self.z;
        self.output
    }
    pub fn clear(&mut self) {
        self.input = 0.0;
        self.z = 0.0;
        self.output = 0.0;
    }
    pub fn set_sample_rate(&mut self, sr: f64) {
        self.inv_sr = 1.0 / sr;
        let c = self.cutoff;
        self.set_cutoff(c);
    }
    #[inline]
    pub fn set_cutoff(&mut self, c: f64) {
        if c == self.cutoff {
            return;
        }
        self.cutoff = c;
        self.b = expf_d(-2.0 * core::f64::consts::PI * c * self.inv_sr);
        self.a = 1.0 - self.b;
    }
}

impl Default for OnePoleLp {
    fn default() -> Self {
        OnePoleLp::new(22049.0)
    }
}

/// `OnePoleHPFilter`. Constructed with cutoff 0 it stays silent until a cutoff is set.
#[derive(Clone)]
pub struct OnePoleHp {
    pub input: f64,
    pub output: f64,
    inv_sr: f64,
    cutoff: f64,
    y1: f64,
    x1: f64,
    a0: f64,
    a1: f64,
    b1: f64,
}

impl OnePoleHp {
    pub fn new(cutoff: f64) -> Self {
        let mut f = OnePoleHp { input: 0.0, output: 0.0, inv_sr: 0.0, cutoff: 0.0, y1: 0.0, x1: 0.0, a0: 0.0, a1: 0.0, b1: 0.0 };
        f.set_sample_rate(44100.0);
        f.set_cutoff(cutoff);
        f.clear();
        f
    }
    #[inline]
    pub fn process(&mut self) -> f64 {
        let x0 = self.input;
        let y0 = self.a0 * x0 + self.a1 * self.x1 + self.b1 * self.y1;
        self.y1 = y0;
        self.x1 = x0;
        self.output = y0;
        y0
    }
    pub fn clear(&mut self) {
        self.input = 0.0;
        self.output = 0.0;
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
    #[inline]
    pub fn set_cutoff(&mut self, c: f64) {
        if c == self.cutoff {
            return;
        }
        self.cutoff = c;
        self.b1 = expf_d(-2.0 * core::f64::consts::PI * c * self.inv_sr);
        self.a0 = (1.0 + self.b1) / 2.0;
        self.a1 = -self.a0;
    }
    pub fn set_sample_rate(&mut self, sr: f64) {
        self.inv_sr = 1.0 / sr;
        let c = self.cutoff;
        self.set_cutoff(c);
        self.clear();
    }
}

impl Default for OnePoleHp {
    fn default() -> Self {
        OnePoleHp::new(10.0)
    }
}

/// `TriSawLFO` (its sample rate stays at the 44.1 kHz default inside the Plateau tank).
#[derive(Clone)]
pub struct TriSawLfo {
    output: f64,
    sample_rate: f64,
    frequency: f64,
    rev_point: f64,
    rise_rate: f64,
    fall_rate: f64,
    step: f64,
    step_size: f64,
    rising: bool,
}

impl Default for TriSawLfo {
    fn default() -> Self {
        let mut l = TriSawLfo {
            output: 0.0,
            sample_rate: 44100.0,
            frequency: 0.0,
            rev_point: 0.5,
            rise_rate: 0.0,
            fall_rate: 0.0,
            step: 0.0,
            step_size: 0.0,
            rising: true,
        };
        l.set_frequency(1.0);
        l.set_rev_point(0.5);
        l
    }
}

impl TriSawLfo {
    #[inline]
    pub fn process(&mut self) -> f64 {
        if self.step > 1.0 {
            self.step -= 1.0;
            self.rising = true;
        }
        if self.step >= self.rev_point {
            self.rising = false;
        }
        self.output = if self.rising { self.step * self.rise_rate } else { self.step * self.fall_rate - self.fall_rate };
        self.step += self.step_size;
        self.output *= 2.0;
        self.output -= 1.0;
        self.output
    }
    #[inline]
    pub fn set_frequency(&mut self, f: f64) {
        if f == self.frequency {
            return;
        }
        self.frequency = f;
        self.step_size = self.frequency / self.sample_rate;
    }
    #[inline]
    pub fn set_rev_point(&mut self, r: f64) {
        self.rev_point = r;
        if self.rev_point < 0.0001 {
            self.rev_point = 0.0001;
        }
        if self.rev_point > 0.999 {
            self.rev_point = 0.999;
        }
        self.rise_rate = 1.0 / self.rev_point;
        self.fall_rate = -1.0 / (1.0 - self.rev_point);
    }
}

/// `LinearEnvelope` (float).
#[derive(Clone)]
pub struct LinearEnvelope {
    pub value: f32,
    pub just_finished: bool,
    t: f32,
    time: f32,
    m: f32,
    delta_t: f32,
    start: f32,
    sample_rate: f32,
    running: bool,
}

impl Default for LinearEnvelope {
    fn default() -> Self {
        let mut e = LinearEnvelope {
            value: 0.0,
            just_finished: false,
            t: 0.0,
            time: 1.0,
            m: 0.0,
            delta_t: 0.0,
            start: 0.0,
            sample_rate: 44100.0,
            running: false,
        };
        e.set_start_end(0.0, 1.0);
        e
    }
}

impl LinearEnvelope {
    pub fn process(&mut self) -> f32 {
        if self.running {
            self.t += self.delta_t;
            self.value = self.t * self.m + self.start;
        } else {
            self.just_finished = false;
        }
        if self.t >= 1.0 && self.running {
            self.t = 0.0;
            self.running = false;
            self.just_finished = true;
        }
        self.value
    }
    pub fn trigger(&mut self) {
        self.t = 0.0;
        self.running = true;
        self.just_finished = false;
    }
    pub fn set_start_end(&mut self, start: f32, end: f32) {
        self.start = start;
        self.m = end - start;
        self.delta_t = 1.0 / (self.time * self.sample_rate);
    }
    pub fn set_time(&mut self, time: f32) {
        self.time = time;
        self.delta_t = 1.0 / (self.time * self.sample_rate);
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
        self.delta_t = 1.0 / (self.time * self.sample_rate);
    }
}

/// `tanhDriveSignal`: cheap piecewise-quadratic soft clipper.
#[inline]
pub fn tanh_drive(mut x: f32, drive: f32) -> f32 {
    x *= drive;
    if x < -1.25 {
        -1.0
    } else if x < -0.75 {
        1.0 - (x * (-2.5 - x) - 0.5625) - 1.0
    } else if x > 1.25 {
        1.0
    } else if x > 0.75 {
        x * (2.5 - x) - 0.5625
    } else {
        x
    }
}
