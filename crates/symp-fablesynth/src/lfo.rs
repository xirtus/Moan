// SPDX-License-Identifier: GPL-3.0-only
//! LFO clock, drawn LFO shapes, and LFO evaluator.
//! Rust port of `LfoClock.h`, `LfoShape.h`, and `Lfo` in `Engine.h`/`Engine.cpp`.

use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default)]
pub struct LfoClock {
    ready: bool,
    position: f64,
    rate: f64,
    cycles: f64,
}

impl LfoClock {
    pub fn reset(&mut self) {
        self.ready = false;
    }

    pub fn update(&mut self, position: f64, rate: f64) -> f64 {
        if !self.ready || position < self.position {
            self.cycles = position * rate;
            self.ready = true;
        } else {
            self.cycles += (position - self.position) * self.rate;
        }
        self.position = position;
        self.rate = rate;
        self.cycles
    }

    pub fn phase(&mut self, position: f64, rate: f64) -> f64 {
        let c = self.update(position, rate);
        c - c.floor()
    }
}

/// Evaluate a drawn LFO shape at phase `ph` in 0..1. Returns value in -1..+1.
#[inline]
pub fn lfo_shape_value(p: &[f32], n: usize, ph: f64) -> f64 {
    if n < 1 {
        return 0.0;
    }
    let mut i: isize = -1;
    for k in 0..n {
        if (p[3 * k] as f64) <= ph {
            i = k as isize;
        } else {
            break;
        }
    }
    let (idx, x0) = if i < 0 {
        let last = n - 1;
        (last, (p[3 * last] as f64) - 1.0)
    } else {
        let u = i as usize;
        (u, p[3 * u] as f64)
    };
    let ya = p[3 * idx + 1] as f64;
    let c = p[3 * idx + 2] as f64;
    if c > 1.5 {
        return 2.0 * ya - 1.0;
    }
    let wraps = idx == n - 1;
    let j = if wraps { 0 } else { idx + 1 };
    let x1 = if wraps && ph >= (p[3 * idx] as f64) {
        (p[3 * j] as f64) + 1.0
    } else {
        p[3 * j] as f64
    };
    let yb = p[3 * j + 1] as f64;
    if !(x1 - x0 > 1e-9) {
        return 2.0 * yb - 1.0;
    }
    let mut f = (ph - x0) / (x1 - x0);
    if c.abs() >= 1e-3 {
        let k = c.clamp(-1.0, 1.0) * 6.0;
        f = (k * f).exp_m1() / k.exp_m1();
    }
    2.0 * (ya + (yb - ya) * f) - 1.0
}

#[derive(Clone, Copy, Debug)]
pub struct Rng {
    pub s: u32,
}

impl Default for Rng {
    fn default() -> Self {
        Self { s: 0x9e3779b9 }
    }
}

impl Rng {
    #[inline]
    pub fn next(&mut self) -> f32 {
        self.s ^= self.s << 13;
        self.s ^= self.s >> 17;
        self.s ^= self.s << 5;
        ((self.s >> 8) as f32) * (1.0 / 16_777_216.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Lfo {
    pub clock: LfoClock,
    pub phase: f64,
    pub hold: f64,
    pub elapsed: i64,
    prev_phase: f64,
}

impl Default for Lfo {
    fn default() -> Self {
        Self {
            clock: LfoClock::default(),
            phase: 0.0,
            hold: 0.0,
            elapsed: 0,
            prev_phase: 0.0,
        }
    }
}

impl Lfo {
    pub fn reset(&mut self, rng: &mut Rng) {
        self.clock.reset();
        self.phase = 0.0;
        self.prev_phase = 0.0;
        self.hold = (rng.next() as f64) * 2.0 - 1.0;
        self.elapsed = 0;
    }

    pub fn value_off(&self, shape: i32, off: f64, shape_block: Option<&[f32]>) -> f64 {
        let ph = self.phase + off;
        let ph = ph - ph.floor();
        match shape {
            0 => (2.0 * PI * ph).sin(),
            1 => 1.0 - 4.0 * (ph - 0.5).abs(),
            2 => 1.0 - 2.0 * ph,
            3 => {
                if ph < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            5 => {
                if let Some(sb) = shape_block {
                    let n = (sb[1].round() as isize).clamp(0, 16) as usize;
                    lfo_shape_value(&sb[2..], n, ph)
                } else {
                    0.0
                }
            }
            _ => self.hold,
        }
    }

    #[inline]
    pub fn rise_gain(&self, rise_sec: f64, sr: f64) -> f64 {
        if rise_sec <= 0.0 {
            1.0
        } else {
            ((self.elapsed as f64) / (rise_sec * sr)).min(1.0)
        }
    }

    pub fn advance(&mut self, rate: f64, n: usize, sr: f64, oneshot: bool, rng: &mut Rng) {
        self.elapsed += n as i64;
        let d = (rate * (n as f64)) / sr;
        if oneshot {
            self.phase = (self.phase + d).min(1.0 - 1e-9);
        } else {
            let np = self.phase + d;
            if np >= 1.0 {
                self.hold = (rng.next() as f64) * 2.0 - 1.0;
            }
            self.phase = np - np.floor();
        }
    }
}
