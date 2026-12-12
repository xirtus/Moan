// SPDX-License-Identifier: GPL-3.0-or-later
//! DX7 amplitude envelope. Port of MSFA `env.cc` (Copyright 2012 Google Inc.,
//! 2017 Pascal Gauthier; Apache-2.0) with `ACCURATE_ENVELOPE` enabled, as in Dexed.

use crate::tables::LG_N;
use crate::tables::N;

const LEVELLUT: [i32; 20] = [0, 5, 9, 13, 17, 20, 23, 25, 27, 29, 31, 33, 35, 37, 39, 41, 42, 43, 45, 46];

const STATICS: [i32; 77] = [
    1764000, 1764000, 1411200, 1411200, 1190700, 1014300, 992250, 882000, 705600, 705600, 584325, 507150,
    502740, 441000, 418950, 352800, 308700, 286650, 253575, 220500, 220500, 176400, 145530, 145530, 125685,
    110250, 110250, 88200, 88200, 74970, 61740, 61740, 55125, 48510, 44100, 37485, 31311, 30870, 27562,
    27562, 22050, 18522, 17640, 15435, 14112, 13230, 11025, 9261, 9261, 7717, 6615, 6615, 5512, 5512, 4410,
    3969, 3969, 3439, 2866, 2690, 2249, 1984, 1896, 1808, 1411, 1367, 1234, 1146, 926, 837, 837, 705, 573,
    573, 529, 441, 441,
];

#[derive(Clone, Copy, Debug, Default)]
pub struct Env {
    initialised: bool,
    rates: [i32; 4],
    levels: [i32; 4],
    outlevel: i32,
    rate_scaling: i32,
    level: i32,
    targetlevel: i32,
    rising: bool,
    ix: i32,
    inc: i32,
    staticcount: i32,
    down: bool,
    sr_mult: u32,
}

impl Env {
    #[inline]
    pub fn scaleoutlevel(outlevel: i32) -> i32 {
        if outlevel >= 20 {
            28 + outlevel
        } else {
            LEVELLUT[outlevel.clamp(0, 19) as usize]
        }
    }

    pub fn init(&mut self, r: &[i32; 4], l: &[i32; 4], ol: i32, rate_scaling: i32, sr_mult: u32) {
        self.initialised = true;
        self.rates = *r;
        self.levels = *l;
        self.outlevel = ol;
        self.rate_scaling = rate_scaling;
        self.sr_mult = sr_mult;
        self.level = 0;
        self.down = true;
        self.advance(0);
    }

    pub fn update(&mut self, r: &[i32; 4], l: &[i32; 4], ol: i32, rate_scaling: i32) {
        self.rates = *r;
        self.levels = *l;
        self.outlevel = ol;
        self.rate_scaling = rate_scaling;
        if self.down {
            // as in MSFA: simply reset at level 3
            let newlevel = self.levels[2];
            let mut actual = Self::scaleoutlevel(newlevel) >> 1;
            actual = (actual << 6) - 4256;
            actual = actual.max(16);
            self.targetlevel = actual << 16;
            self.advance(2);
        }
    }

    /// Q24/doubling log level, updated once per N-sample block.
    #[inline]
    pub fn getsample(&mut self) -> i32 {
        if self.staticcount != 0 {
            self.staticcount -= N as i32;
            if self.staticcount <= 0 {
                self.staticcount = 0;
                self.advance(self.ix + 1);
            }
        }
        if self.ix < 3 || (self.ix < 4 && !self.down) {
            if self.staticcount != 0 {
                // holding
            } else if self.rising {
                const JUMPTARGET: i32 = 1716;
                if self.level < (JUMPTARGET << 16) {
                    self.level = JUMPTARGET << 16;
                }
                self.level = self.level.wrapping_add((((17 << 24) - self.level) >> 24).wrapping_mul(self.inc));
                if self.level >= self.targetlevel {
                    self.level = self.targetlevel;
                    self.advance(self.ix + 1);
                }
            } else {
                self.level = self.level.wrapping_sub(self.inc);
                if self.level <= self.targetlevel {
                    self.level = self.targetlevel;
                    self.advance(self.ix + 1);
                }
            }
        }
        self.level
    }

    pub fn keydown(&mut self, d: bool) {
        if self.down != d {
            self.down = d;
            self.advance(if d { 0 } else { 3 });
        }
    }

    fn advance(&mut self, newix: i32) {
        self.ix = newix;
        if self.ix < 4 {
            let i = self.ix as usize;
            let newlevel = self.levels[i];
            let mut actual = Self::scaleoutlevel(newlevel) >> 1;
            actual = (actual << 6) + self.outlevel - 4256;
            actual = actual.max(16);
            self.targetlevel = actual << 16;
            self.rising = self.targetlevel > self.level;

            let mut qrate = (self.rates[i] * 41) >> 6;
            qrate += self.rate_scaling;
            qrate = qrate.min(63);

            if self.targetlevel == self.level || (i == 0 && newlevel == 0) {
                let mut staticrate = self.rates[i] + self.rate_scaling;
                staticrate = staticrate.min(99);
                let mut sc = if staticrate < 77 { STATICS[staticrate.max(0) as usize] } else { 20 * (99 - staticrate) };
                if staticrate < 77 && i == 0 && newlevel == 0 {
                    sc /= 20; // attack is scaled faster
                }
                self.staticcount = ((sc as i64 * self.sr_mult as i64) >> 24) as i32;
            } else {
                self.staticcount = 0;
            }
            let inc = (4 + (qrate & 3)) << (2 + LG_N as i32 + (qrate >> 2));
            self.inc = ((inc as i64 * self.sr_mult as i64) >> 24) as i32;
        }
    }

    pub fn transfer(&mut self, src: &Env) {
        let sr = self.sr_mult;
        *self = *src;
        if sr != 0 {
            self.sr_mult = sr;
        }
    }

    /// Current stage, 0..=3 while running, 4 when finished.
    pub fn stage(&self) -> i32 {
        self.ix
    }

    pub fn is_active(&self) -> bool {
        self.initialised && (self.ix < 4 || self.levels[3] > 0)
    }
}
