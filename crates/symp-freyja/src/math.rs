// SPDX-License-Identifier: GPL-3.0-or-later
//! Small numeric helpers shared by the Odin port.

/// Odin's `Oscillator::pitchShiftMultiplier`: 2^(semitones/12).
#[inline]
pub fn pitch_shift(semitones: f32) -> f32 {
    odin_pitch_shift(semitones) as f32
}

#[inline]
pub fn lerp(lo: f32, hi: f32, t: f32) -> f32 {
    t * (hi - lo) + lo
}

/// Deterministic xorshift generator standing in for C `rand()`.
#[derive(Clone, Copy, Debug)]
pub struct Rng(u32);

impl Rng {
    pub const fn new(seed: u32) -> Self {
        Rng(if seed == 0 { 0x9E37_79B9 } else { seed })
    }
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    /// Uniform in [0, 1].
    #[inline]
    pub fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / ((1u32 << 24) - 1) as f32
    }
    /// Uniform in [-1, 1].
    #[inline]
    pub fn bipolar(&mut self) -> f32 {
        2.0 * self.unit() - 1.0
    }
}

/// 10th-order Butterworth lowpass used by Odin for 3x oversampled sync and chip noise.
#[derive(Clone, Copy, Debug, Default)]
pub struct Butter10 {
    xv: [f64; 10],
    yv: [f64; 10],
}

impl Butter10 {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    #[inline]
    pub fn tick(&mut self, input: f64) -> f64 {
        let (xv, yv) = (&mut self.xv, &mut self.yv);
        xv.copy_within(1..10, 0);
        xv[9] = input * 0.019_966_841_051_093;
        yv.copy_within(1..10, 0);
        yv[9] = (xv[0] + xv[9])
            + 9.0 * (xv[1] + xv[8])
            + 36.0 * (xv[2] + xv[7])
            + 84.0 * (xv[3] + xv[6])
            + 126.0 * (xv[4] + xv[5])
            + (-0.000_397_715_3 * yv[0])
            + (-0.006_447_461_7 * yv[1])
            + (-0.047_699_740_3 * yv[2])
            + (-0.218_582_974_3 * yv[3])
            + (-0.664_923_412_3 * yv[4])
            + (-1.477_365_770_9 * yv[5])
            + (-2.272_142_164_1 * yv[6])
            + (-2.659_867_321_2 * yv[7])
            + (-1.875_596_058_7 * yv[8]);
        yv[9]
    }
}

/// Odin's `DCBlockingFilter`.
#[derive(Clone, Copy, Debug)]
pub struct DcBlocker {
    xm1: f64,
    ym1: f64,
    r: f64,
}

impl Default for DcBlocker {
    fn default() -> Self {
        DcBlocker { xm1: 0.0, ym1: 0.0, r: 0.995 }
    }
}

impl DcBlocker {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.r = if sr > 120_000.0 {
            0.997
        } else if sr > 90_000.0 {
            0.9965
        } else {
            0.995
        };
    }
    pub fn reset(&mut self) {
        self.xm1 = 0.0;
        self.ym1 = 0.0;
    }
    #[inline]
    pub fn tick(&mut self, x: f64) -> f32 {
        let y = x - self.xm1 + self.r * self.ym1;
        self.xm1 = x;
        self.ym1 = y;
        y as f32
    }
}

/// JUCE `FastMathApproximations::exp` (Pade), used throughout Odin for pitch shifts.
#[inline]
pub fn fast_exp(x: f64) -> f64 {
    (1680.0 + x * (840.0 + x * (180.0 + x * (20.0 + x)))) / (1680.0 + x * (-840.0 + x * (180.0 + x * (-20.0 + x))))
}

/// JUCE `FastMathApproximations::tanh`.
#[inline]
pub fn fast_tanh(x: f64) -> f64 {
    let x2 = x * x;
    let num = -x * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
    let den = -135_135.0 + x2 * (-62_370.0 + x2 * (-3_150.0 + -28.0 * x2));
    num / den
}

/// JUCE `FastMathApproximations::tan`.
#[inline]
pub fn fast_tan(x: f64) -> f64 {
    let x2 = x * x;
    let num = x * (-135_135.0 + x2 * (17_325.0 + x2 * (-378.0 + x2)));
    let den = -135_135.0 + x2 * (62_370.0 + x2 * (-3_150.0 + 28.0 * x2));
    num / den
}

/// JUCE `FastMathApproximations::cos`.
#[inline]
pub fn fast_cos(x: f64) -> f64 {
    let x2 = x * x;
    let num = -(-39_251_520.0 + x2 * (18_471_600.0 + x2 * (-1_075_032.0 + 14_615.0 * x2)));
    let den = 39_251_520.0 + x2 * (1_154_160.0 + x2 * (16_632.0 + x2 * 127.0));
    num / den
}

/// Odin's pitch shift helper: JUCE's fast exp within ±48 semitones, exact outside.
#[inline]
pub fn odin_pitch_shift(semitones: f32) -> f64 {
    let x = 0.057_762_265_04 * semitones as f64;
    if semitones < 48.0 && semitones > -48.0 {
        fast_exp(x)
    } else {
        libm::exp(x)
    }
}

pub fn db_to_gain(db: f32) -> f32 {
    if db > -100.0 {
        libm::powf(10.0, db * 0.05)
    } else {
        0.0
    }
}
