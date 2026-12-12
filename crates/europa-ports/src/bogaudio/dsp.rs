// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Bogaudio's `src/dsp` library (Copyright (C) 2021 Matt Demanett, GPL-3.0-or-later):
//! tables, signal helpers, envelopes, oscillators, noise and basic filters.
//!
//! C++ numeric conversions are reproduced on purpose (float/double promotion, `uint64_t`
//! wrapping, float-to-int truncation) so results match the original bit for bit.

#![allow(clippy::new_without_default)]

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI as PI64;

pub const PI: f64 = PI64;

// ------------------------------------------------------------------------------------------------
// C++ conversion helpers

/// C++ `(uint64_t)f` on x86-64 (gcc): values below 2^63 go through a signed conversion.
#[inline]
pub fn f2u64(x: f32) -> u64 {
    if x.is_nan() {
        return 1 << 63;
    }
    if x < 9.223_372e18 {
        f2i64(x) as u64
    } else {
        (f2i64(x - 9.223_372e18) as u64) ^ (1 << 63)
    }
}

/// C++ `(int64_t)f` on x86-64: out-of-range and NaN give `INT64_MIN`.
#[inline]
pub fn f2i64(x: f32) -> i64 {
    if !(x >= -9.223_372e18 && x < 9.223_372e18) {
        i64::MIN
    } else {
        x as i64
    }
}

/// C++ `(int)f` on x86: out-of-range and NaN give `INT_MIN`.
#[inline]
pub fn f2i32(x: f32) -> i32 {
    if !(x >= -2_147_483_648.0 && x < 2_147_483_648.0) {
        i32::MIN
    } else {
        x as i32
    }
}

#[inline]
pub fn d2i32(x: f64) -> i32 {
    if !(x >= -2_147_483_648.0 && x < 2_147_483_648.0) {
        i32::MIN
    } else {
        x as i32
    }
}

#[inline]
pub fn powf(a: f32, b: f32) -> f32 {
    crate::dsp::powf_std(a, b)
}

/// glibc `tanhf` / `sinf` / `logf` are correctly rounded in practice: evaluate in double.
#[inline]
pub fn tanhf(x: f32) -> f32 {
    libm::tanh(x as f64) as f32
}
#[inline]
pub fn sinf(x: f32) -> f32 {
    libm::sin(x as f64) as f32
}
#[inline]
pub fn cosf(x: f32) -> f32 {
    libm::cos(x as f64) as f32
}
#[inline]
pub fn logf(x: f32) -> f32 {
    libm::log(x as f64) as f32
}
#[inline]
pub fn log2f(x: f32) -> f32 {
    libm::log2(x as f64) as f32
}
#[inline]
pub fn log10f(x: f32) -> f32 {
    libm::log10(x as f64) as f32
}
#[inline]
pub fn expf(x: f32) -> f32 {
    libm::exp(x as f64) as f32
}
#[inline]
pub fn sqrtf(x: f32) -> f32 {
    libm::sqrtf(x)
}
#[inline]
pub fn fmin(a: f32, b: f32) -> f32 {
    // std::min(a, b) = (b < a) ? b : a
    if b < a {
        b
    } else {
        a
    }
}
#[inline]
pub fn fmax(a: f32, b: f32) -> f32 {
    // std::max(a, b) = (a < b) ? b : a
    if a < b {
        b
    } else {
        a
    }
}
#[inline]
pub fn clamp(x: f32, lo: f32, hi: f32) -> f32 {
    crate::dsp::clamp(x, lo, hi)
}

// ------------------------------------------------------------------------------------------------
// Random numbers (libstdc++ mt19937 / minstd_rand / uniform_real_distribution<float>)

pub struct Mt19937 {
    mt: [u32; 624],
    i: usize,
}

impl Mt19937 {
    pub fn new(seed: u32) -> Self {
        let mut mt = [0u32; 624];
        mt[0] = seed;
        for i in 1..624 {
            mt[i] = 1_812_433_253u32.wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_add(i as u32);
        }
        Mt19937 { mt, i: 624 }
    }
    pub fn next_u32(&mut self) -> u32 {
        if self.i >= 624 {
            for k in 0..624 {
                let y = (self.mt[k] & 0x8000_0000) | (self.mt[(k + 1) % 624] & 0x7fff_ffff);
                let mut v = self.mt[(k + 397) % 624] ^ (y >> 1);
                if y & 1 != 0 {
                    v ^= 0x9908_b0df;
                }
                self.mt[k] = v;
            }
            self.i = 0;
        }
        let mut y = self.mt[self.i];
        self.i += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }
}

/// Bogaudio `Seeds`: one process-wide generator handing out seeds. The original seeds it from
/// `std::random_device`; call [`set_seed`] for that, the default (5489) is reproducible.
struct SeedCell {
    lock: core::sync::atomic::AtomicBool,
    gen: core::cell::UnsafeCell<Option<Mt19937>>,
}
unsafe impl Sync for SeedCell {}
static SEEDS: SeedCell = SeedCell { lock: core::sync::atomic::AtomicBool::new(false), gen: core::cell::UnsafeCell::new(None) };

fn with_seeds<R>(f: impl FnOnce(&mut Mt19937) -> R) -> R {
    use core::sync::atomic::Ordering;
    while SEEDS.lock.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
        core::hint::spin_loop();
    }
    // SAFETY: guarded by the spin lock above.
    let g = unsafe { &mut *SEEDS.gen.get() };
    let r = f(g.get_or_insert_with(|| Mt19937::new(5489)));
    SEEDS.lock.store(false, Ordering::Release);
    r
}

pub fn next_seed() -> u32 {
    with_seeds(|g| g.next_u32())
}

/// Reseed the shared seed generator (e.g. from the OS on startup).
pub fn set_seed(seed: u32) {
    with_seeds(|g| *g = Mt19937::new(seed));
}

/// libstdc++ `std::minstd_rand`.
#[derive(Clone, Copy, Debug)]
pub struct MinstdRand(u64);

impl MinstdRand {
    pub fn new(seed: u64) -> Self {
        let s = seed % 2_147_483_647;
        MinstdRand(if s == 0 { 1 } else { s })
    }
    #[inline]
    pub fn next(&mut self) -> u64 {
        self.0 = (self.0 * 48271) % 2_147_483_647;
        self.0
    }
    /// `std::generate_canonical<float, 24>`.
    #[inline]
    pub fn canonical_f32(&mut self) -> f32 {
        let sum = (self.next() - 1) as f32;
        let r = sum / 2_147_483_648.0f32;
        if r >= 1.0 {
            f32::from_bits(1.0f32.to_bits() - 1)
        } else {
            r
        }
    }
}

/// `WhiteNoiseGenerator`: uniform -1..1 from `minstd_rand` seeded by [`next_seed`].
#[derive(Clone, Copy, Debug)]
pub struct WhiteNoise {
    gen: MinstdRand,
    pub current: f32,
}

impl WhiteNoise {
    pub fn new() -> Self {
        WhiteNoise { gen: MinstdRand::new(next_seed() as u64), current: 0.0 }
    }
    #[inline]
    pub fn next(&mut self) -> f32 {
        self.current = self.gen.canonical_f32() * 2.0 - 1.0;
        self.current
    }
}

/// `BasePinkNoiseGenerator<G>` (Voss-McCartney).
pub struct PinkNoiseOf<G> {
    g: G,
    gs: [G; 7],
    count: u32,
    pub current: f32,
    _gen: MinstdRand,
}

pub trait NoiseGen {
    fn make() -> Self;
    fn next(&mut self) -> f32;
    fn current(&self) -> f32;
}

impl NoiseGen for WhiteNoise {
    fn make() -> Self {
        WhiteNoise::new()
    }
    fn next(&mut self) -> f32 {
        WhiteNoise::next(self)
    }
    fn current(&self) -> f32 {
        self.current
    }
}

impl<G: NoiseGen> NoiseGen for PinkNoiseOf<G> {
    fn make() -> Self {
        // Member order matters for seeding: the NoiseGenerator base takes a seed first.
        let gen = MinstdRand::new(next_seed() as u64);
        let mut g = G::make();
        let gs = [G::make(), G::make(), G::make(), G::make(), G::make(), G::make(), G::make()];
        let count = g.next().to_bits();
        // `uint32_t _count = _g.next();` converts the float value to an integer.
        let count = {
            let f = f32::from_bits(count);
            f2u64(f) as u32
        };
        PinkNoiseOf { g, gs, count, current: 0.0, _gen: gen }
    }
    fn next(&mut self) -> f32 {
        let mut sum = self.g.next();
        let mut bit = 1u32;
        for i in 0..7 {
            if self.count & bit != 0 {
                sum += self.gs[i].next();
            } else {
                sum += self.gs[i].current();
            }
            bit <<= 1;
        }
        self.count = self.count.wrapping_add(1);
        self.current = sum / 8.0;
        self.current
    }
    fn current(&self) -> f32 {
        self.current
    }
}

pub type PinkNoise = PinkNoiseOf<WhiteNoise>;
pub type RedNoise = PinkNoiseOf<PinkNoise>;

pub struct BlueNoise {
    pink: PinkNoise,
    last: f32,
    _gen: MinstdRand,
}

impl NoiseGen for BlueNoise {
    fn make() -> Self {
        let gen = MinstdRand::new(next_seed() as u64);
        BlueNoise { pink: PinkNoise::make(), last: 0.0, _gen: gen }
    }
    fn next(&mut self) -> f32 {
        let t = self.last;
        self.last = self.pink.next();
        self.last - t
    }
    fn current(&self) -> f32 {
        self.last
    }
}

/// `GaussianNoiseGenerator` (libstdc++ `normal_distribution<float>`, Marsaglia polar).
pub struct GaussianNoise {
    gen: MinstdRand,
    mean: f32,
    stddev: f32,
    saved: Option<f32>,
}

impl GaussianNoise {
    pub fn new(mean: f32, stddev: f32) -> Self {
        GaussianNoise { gen: MinstdRand::new(next_seed() as u64), mean, stddev, saved: None }
    }
    pub fn next(&mut self) -> f32 {
        let ret = if let Some(s) = self.saved.take() {
            s
        } else {
            let (mut x, mut y, mut r2);
            loop {
                x = 2.0f32 * self.gen.canonical_f32() - 1.0;
                y = 2.0f32 * self.gen.canonical_f32() - 1.0;
                r2 = x * x + y * y;
                if !(r2 > 1.0 || r2 == 0.0) {
                    break;
                }
            }
            let mult = sqrtf(-2.0 * logf(r2) / r2);
            self.saved = Some(x * mult);
            y * mult
        };
        ret * self.stddev + self.mean
    }
}

// ------------------------------------------------------------------------------------------------
// Tables

pub struct Table {
    pub data: Box<[f32]>,
}

impl Table {
    #[inline]
    pub fn len(&self) -> i32 {
        self.data.len() as i32
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
    #[inline]
    pub fn value(&self, i: i32) -> f32 {
        self.data[i as usize]
    }
}

macro_rules! static_table {
    ($name:ident, $n:expr, $gen:expr) => {
        pub fn $name() -> &'static Table {
            static CELL: spin_once::Once<Table> = spin_once::Once::new();
            CELL.get_or_init(|| {
                let len = 1usize << $n;
                let mut t = vec![0.0f32; len];
                ($gen)(&mut t[..]);
                Table { data: t.into_boxed_slice() }
            })
        }
    };
}

pub(crate) mod spin_once {
    use core::cell::UnsafeCell;
    use core::sync::atomic::{AtomicU8, Ordering};
    pub struct Once<T> {
        state: AtomicU8,
        val: UnsafeCell<Option<T>>,
    }
    unsafe impl<T: Send + Sync> Sync for Once<T> {}
    impl<T> Once<T> {
        pub const fn new() -> Self {
            Once { state: AtomicU8::new(0), val: UnsafeCell::new(None) }
        }
        pub fn get_or_init(&self, f: impl FnOnce() -> T) -> &T {
            let mut f = Some(f);
            loop {
                match self.state.compare_exchange(0, 1, Ordering::Acquire, Ordering::Acquire) {
                    Ok(_) => {
                        // SAFETY: only this thread writes while state == 1.
                        unsafe { *self.val.get() = Some((f.take().unwrap())()) };
                        self.state.store(2, Ordering::Release);
                    }
                    Err(2) => break,
                    Err(_) => core::hint::spin_loop(),
                }
            }
            // SAFETY: state == 2 means initialised and never written again.
            unsafe { (*self.val.get()).as_ref().unwrap() }
        }
    }
}

fn gen_sine(t: &mut [f32]) {
    let n = t.len();
    let two_pi = (2.0 * PI) as f32;
    let q = n / 4;
    for i in 0..=q {
        t[i] = sinf(two_pi * (i as f32 / n as f32));
    }
    for i in 1..q {
        t[i + q] = t[q - i];
    }
    let h = n / 2;
    for i in 0..h {
        t[i + h] = -t[i];
    }
}

fn gen_blep(t: &mut [f32]) {
    let n = t.len();
    let scaled_pi = (PI * 10.0) as f32;
    let j = n / 2;
    t[j] = 0.0;
    for i in 1..j {
        let r = scaled_pi * (i as f32 / j as f32);
        t[j + i] = sinf(r) / r;
    }
    let norm = n as f32 / 40.0;
    let mut sum = 0.0f32;
    for i in j..n {
        sum += t[i];
        t[i] = sum / norm;
    }
    for v in t.iter_mut().skip(j) {
        *v -= 1.0;
    }
    for i in 0..j {
        t[i] = -t[n - 1 - i];
    }
    let w = hanning_window(n, 0.54);
    for i in 0..n {
        t[i] *= w[i];
    }
}

fn gen_tanh(t: &mut [f32]) {
    let n = t.len();
    t[0] = -1.0;
    t[n - 1] = 1.0;
    for i in 1..n - 1 {
        // tanhf((float)((((i / (float)n) * 2.0f) - 1.0f) * M_PI))
        let x = (((i as f32 / n as f32) * 2.0 - 1.0) as f64 * PI) as f32;
        t[i] = tanhf(x);
    }
}

pub const AMP_MIN_DB: f32 = -60.0;
pub const AMP_MAX_DB: f32 = 20.0;
pub const AMP_DB_RANGE: f32 = AMP_MAX_DB - AMP_MIN_DB;

#[inline]
pub fn decibels_to_amplitude(db: f32) -> f32 {
    powf(10.0, db * 0.05)
}

#[inline]
pub fn amplitude_to_decibels(a: f32) -> f32 {
    if a < 0.000001 {
        -120.0
    } else {
        20.0 * log10f(a)
    }
}

fn gen_level(t: &mut [f32]) {
    let n = t.len();
    let rdb = 6.0f32;
    let tdb = AMP_MIN_DB + rdb;
    let ta = decibels_to_amplitude(tdb);
    t[0] = 0.0;
    for i in 1..n {
        let db = AMP_MIN_DB + (i as f32 / n as f32) * AMP_DB_RANGE;
        t[i] = if db <= tdb { ((db - AMP_MIN_DB) / rdb) * ta } else { decibels_to_amplitude(db) };
    }
}

static_table!(sine_table, 12, gen_sine);
static_table!(blep_table, 12, gen_blep);
static_table!(tanh_table, 11, gen_tanh);
static_table!(level_table, 13, gen_level);

/// `HanningWindow(size, alpha)` (Hamming when alpha = 0.54).
pub fn hanning_window(size: usize, alpha: f32) -> Vec<f32> {
    let inv_alpha = (1.0 - alpha as f64) as f32;
    let two_pi_etc = (2.0 * PI / size as f32 as f64) as f32;
    (0..size).map(|i| (inv_alpha as f64 * libm::cos((two_pi_etc * i as f32) as f64 + PI) + alpha as f64) as f32).collect()
}

// ------------------------------------------------------------------------------------------------
// Math / signal

/// `FastTanhf`.
#[inline]
pub fn fast_tanhf(radians: f32) -> f32 {
    let r = radians as f64;
    if r <= -PI {
        return -1.0;
    }
    if r >= PI {
        return 1.0;
    }
    let t = tanh_table();
    t.value(d2i32(((r + PI) / (2.0 * PI)) * t.len() as f64))
}

/// `Amplifier`.
#[derive(Clone, Copy, Debug)]
pub struct Amplifier {
    db: f32,
    pub level: f32,
}

impl Default for Amplifier {
    fn default() -> Self {
        let mut a = Amplifier { db: 0.0, level: 0.0 };
        a.set_level(AMP_MIN_DB);
        a
    }
}

impl Amplifier {
    pub fn set_level(&mut self, db: f32) {
        if self.db != db {
            self.db = db;
            if db > AMP_MIN_DB {
                if db < AMP_MAX_DB {
                    let t = level_table();
                    self.level = t.value(f2i32(((db - AMP_MIN_DB) / AMP_DB_RANGE) * t.len() as f32));
                } else {
                    self.level = decibels_to_amplitude(db);
                }
            } else {
                self.level = 0.0;
            }
        }
    }
    #[inline]
    pub fn next(&self, s: f32) -> f32 {
        self.level * s
    }
}

/// `SlewLimiter`.
#[derive(Clone, Copy, Debug)]
pub struct SlewLimiter {
    delta: f32,
    pub last: f32,
}

impl Default for SlewLimiter {
    fn default() -> Self {
        let mut s = SlewLimiter { delta: 0.0, last: 0.0 };
        s.set_params(1000.0, 1.0, 10.0);
        s
    }
}

impl SlewLimiter {
    pub fn set_params(&mut self, sample_rate: f32, ms: f32, range: f32) {
        self.delta = range / ((ms / 1000.0) * sample_rate);
    }
    #[inline]
    pub fn next(&mut self, sample: f32) -> f32 {
        self.last = self.next_from(sample, self.last);
        self.last
    }
    #[inline]
    pub fn next_from(&self, sample: f32, last: f32) -> f32 {
        if sample > last {
            fmin(last + self.delta, sample)
        } else {
            fmax(last - self.delta, sample)
        }
    }
}

/// `ShapedSlewLimiter`.
#[derive(Clone, Copy, Debug)]
pub struct ShapedSlewLimiter {
    sample_time: f32,
    time: f32,
    shape_exp: f32,
    inv_shape_exp: f32,
    pub last: f64,
}

impl Default for ShapedSlewLimiter {
    fn default() -> Self {
        let mut s = ShapedSlewLimiter { sample_time: 0.0, time: 0.0, shape_exp: 0.0, inv_shape_exp: 0.0, last: 0.0 };
        s.set_params(1000.0, 1.0, 1.0);
        s
    }
}

impl ShapedSlewLimiter {
    pub fn set_params(&mut self, sample_rate: f32, ms: f32, shape: f32) {
        self.sample_time = 1.0 / sample_rate;
        self.time = ms / 1000.0;
        self.shape_exp = if shape > -0.05 && shape < 0.05 { 0.0 } else { shape };
        self.inv_shape_exp = 1.0 / self.shape_exp;
    }
    pub fn next(&mut self, sample: f32) -> f32 {
        let difference = sample as f64 - self.last;
        let mut ttg = libm::fabs(difference) / 10.0;
        if self.time < 0.0001 {
            self.last = sample as f64;
            return sample;
        }
        if self.shape_exp != 0.0 {
            ttg = libm::pow(ttg, self.shape_exp as f64);
        }
        ttg *= self.time as f64;
        ttg = (ttg - self.sample_time as f64).max(0.0);
        ttg /= self.time as f64;
        if self.shape_exp != 0.0 {
            ttg = libm::pow(ttg, self.inv_shape_exp as f64);
        }
        let y = libm::fabs(difference) - ttg * 10.0;
        self.last = if difference < 0.0 {
            let a = self.last - y;
            let b = sample as f64;
            if a < b { b } else { a }
        } else {
            let a = self.last + y;
            let b = sample as f64;
            if b < a { b } else { a }
        };
        self.last as f32
    }
}

/// `CrossFader`.
#[derive(Clone, Copy, Debug)]
pub struct CrossFader {
    mix: f32,
    curve: f32,
    linear: bool,
    a_mix: f32,
    b_mix: f32,
    a_amp: Amplifier,
    b_amp: Amplifier,
}

impl Default for CrossFader {
    fn default() -> Self {
        let mut c = CrossFader { mix: 2.0, curve: 1.0, linear: true, a_mix: 0.0, b_mix: 0.0, a_amp: Amplifier::default(), b_amp: Amplifier::default() };
        c.set_params(0.0, 1.0, true);
        c
    }
}

impl CrossFader {
    pub fn set_params(&mut self, mix: f32, curve: f32, linear: bool) {
        if self.mix != mix || self.curve != curve || self.linear != linear {
            self.mix = mix;
            self.curve = curve;
            self.linear = linear;
            let (a_max, a_min, b_max, b_min) = if curve < 0.0 { (0.0, curve + 2.0, 2.0, 0.0 - curve) } else { (curve, 2.0, 2.0 - curve, 0.0) };
            let m = mix + 1.0;
            self.a_mix = if m < a_max {
                1.0
            } else if m > a_min {
                0.0
            } else {
                1.0 - ((m - a_max) / (a_min - a_max))
            };
            self.b_mix = if m > b_max {
                1.0
            } else if m < b_min {
                0.0
            } else {
                (m - b_min) / (b_max - b_min)
            };
            if !linear {
                self.a_amp.set_level((1.0 - self.a_mix) * AMP_MIN_DB);
                self.b_amp.set_level((1.0 - self.b_mix) * AMP_MIN_DB);
            }
        }
    }
    #[inline]
    pub fn next(&self, a: f32, b: f32) -> f32 {
        if self.linear {
            self.a_mix * a + self.b_mix * b
        } else {
            self.a_amp.next(a) + self.b_amp.next(b)
        }
    }
}

/// `Panner`.
#[derive(Clone, Copy, Debug)]
pub struct Panner {
    pan: f32,
    l: f32,
    r: f32,
}

impl Default for Panner {
    fn default() -> Self {
        let mut p = Panner { pan: 2.0, l: 0.0, r: 0.0 };
        p.set_pan(0.0);
        p
    }
}

impl Panner {
    pub fn set_pan(&mut self, pan: f32) {
        if self.pan != pan {
            self.pan = pan;
            let t = sine_table();
            self.l = t.value(f2i32(((1.0 + pan) / 8.0 + 0.25) * t.len() as f32));
            self.r = t.value(f2i32(((1.0 + pan) / 8.0) * t.len() as f32));
        }
    }
    #[inline]
    pub fn next(&self, s: f32) -> (f32, f32) {
        (self.l * s, self.r * s)
    }
}

/// `Saturator`.
pub fn saturate(sample: f32) -> f32 {
    const LIMIT: f32 = 12.0;
    fn sat(x: f32) -> f32 {
        let y1 = 0.98765f32;
        let offset = 0.075f32 / LIMIT;
        let x1 = (x + 1.0) * 0.5;
        LIMIT * (offset + x1 - sqrtf(x1 * x1 - y1 * x) * (1.0 / y1))
    }
    let x = sample * (1.0 / LIMIT);
    if sample < 0.0 {
        -sat(-x)
    } else {
        sat(x)
    }
}

/// `Limiter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Limiter {
    shape: f32,
    knee: f32,
    limit: f32,
    scale: f32,
    norm: f32,
}

impl Limiter {
    pub fn set_params(&mut self, shape: f32, knee: f32, limit: f32, scale: f32) {
        self.shape = shape;
        self.knee = knee;
        self.limit = fmax(knee, limit);
        self.scale = scale;
        if shape >= 0.1 {
            self.norm = if shape < 1.0 { 1.0 / tanhf((shape as f64 * PI) as f32) } else { 1.0 };
        }
    }
    pub fn next(&self, sample: f32) -> f32 {
        let mut out = sample.abs();
        if out > self.knee {
            out -= self.knee;
            out /= self.scale;
            if self.shape >= 0.1 {
                let mut x = out / (self.limit - self.knee);
                x = fast_tanhf(((x * self.shape) as f64 * PI) as f32) * self.norm;
                x = fmin(x, 1.0);
                x *= self.limit - self.knee;
                out = fmin(sample.abs() - self.knee, x);
            } else {
                out = fmin(out, self.limit - self.knee);
            }
            out += self.knee;
        }
        if sample < 0.0 {
            -out
        } else {
            out
        }
    }
}

/// `Timer`.
#[derive(Clone, Copy, Debug)]
pub struct Timer {
    expired: bool,
    count: i32,
    duration: i32,
}

impl Default for Timer {
    fn default() -> Self {
        let mut t = Timer { expired: false, count: 0, duration: 0 };
        t.set_params(1000.0, 1.0);
        t
    }
}

impl Timer {
    pub fn set_params(&mut self, sample_rate: f32, time: f32) {
        self.duration = f2i32(time * sample_rate);
    }
    pub fn reset(&mut self) {
        self.expired = false;
        self.count = 0;
    }
    pub fn next(&mut self) -> bool {
        self.count += 1;
        self.expired = self.expired || self.count >= self.duration;
        !self.expired
    }
}

/// `RunningAverage` (plus the rectified / RMS variants via [`RunningAverage::kind`]).
#[derive(Clone, Debug)]
pub struct RunningAverage {
    max_delay_ms: f32,
    sample_rate: f32,
    sensitivity: f32,
    initialized: bool,
    buf: Vec<f32>,
    sum_n: i32,
    inv_sum_n: f32,
    lead: i32,
    trail: i32,
    pub sum: f64,
}

impl RunningAverage {
    pub fn new(sample_rate: f32, sensitivity: f32, max_delay_ms: f32) -> Self {
        let mut r = RunningAverage { max_delay_ms, sample_rate: -1.0, sensitivity: -1.0, initialized: false, buf: Vec::new(), sum_n: 0, inv_sum_n: 0.0, lead: 0, trail: 0, sum: 0.0 };
        r.set_sample_rate(sample_rate);
        r.set_sensitivity(sensitivity);
        r
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if self.sample_rate != sr {
            self.sample_rate = sr;
            let n = f2i32((self.max_delay_ms / 1000.0) * sr);
            self.buf = vec![0.0; n.max(0) as usize];
            if self.initialized {
                self.initialized = false;
                let s = self.sensitivity;
                self.set_sensitivity(s);
            }
        }
    }
    pub fn set_sensitivity(&mut self, s: f32) {
        let n = self.buf.len() as i32;
        if self.initialized {
            if self.sensitivity != s {
                self.sensitivity = s;
                let new_n = f2i32(fmax(s * n as f32, 1.0));
                let mut i = new_n;
                while i > self.sum_n {
                    self.trail -= 1;
                    if self.trail < 0 {
                        self.trail = n - 1;
                    }
                    self.sum += self.buf[self.trail as usize] as f64;
                    i -= 1;
                }
                while i < self.sum_n {
                    self.sum -= self.buf[self.trail as usize] as f64;
                    self.trail = (self.trail + 1) % n;
                    i += 1;
                }
                self.sum_n = new_n;
            }
        } else {
            self.initialized = true;
            self.sensitivity = s;
            self.sum_n = f2i32(fmax(s * n as f32, 1.0));
            self.lead = 0;
            self.trail = n - self.sum_n;
            self.sum = 0.0;
        }
        self.inv_sum_n = 1.0 / self.sum_n as f32;
    }
    pub fn reset(&mut self) {
        self.sum = 0.0;
        self.buf.iter_mut().for_each(|v| *v = 0.0);
    }
    pub fn next(&mut self, sample: f32) -> f32 {
        let n = self.buf.len() as i32;
        self.sum -= self.buf[self.trail as usize] as f64;
        self.trail = (self.trail + 1) % n;
        self.buf[self.lead as usize] = sample;
        self.sum += sample as f64;
        self.lead = (self.lead + 1) % n;
        self.sum as f32 * self.inv_sum_n
    }
}

/// `DCBlocker`.
#[derive(Clone, Copy, Debug, Default)]
pub struct DcBlocker {
    last_in: f32,
    last_out: f32,
}

impl DcBlocker {
    #[inline]
    pub fn next(&mut self, s: f32) -> f32 {
        self.last_out = s - self.last_in + 0.999 * self.last_out;
        self.last_in = s;
        self.last_out
    }
}

/// `FastRootMeanSquare` (the default `RootMeanSquare`).
#[derive(Clone, Debug)]
pub struct RootMeanSquare {
    pub avg: RunningAverage,
    dc: DcBlocker,
}

impl RootMeanSquare {
    pub fn new(sample_rate: f32, sensitivity: f32, max_delay_ms: f32) -> Self {
        RootMeanSquare { avg: RunningAverage::new(sample_rate, sensitivity, max_delay_ms), dc: DcBlocker::default() }
    }
    pub fn next(&mut self, s: f32) -> f32 {
        let d = self.dc.next(s);
        self.avg.next(d.abs())
    }
}

/// `PureRootMeanSquare`.
#[derive(Clone, Debug)]
pub struct PureRootMeanSquare {
    pub avg: RunningAverage,
}

impl PureRootMeanSquare {
    pub fn new(sample_rate: f32, sensitivity: f32, max_delay_ms: f32) -> Self {
        PureRootMeanSquare { avg: RunningAverage::new(sample_rate, sensitivity, max_delay_ms) }
    }
    pub fn next(&mut self, s: f32) -> f32 {
        let a = self.avg.next(s * s);
        if self.avg.sum <= 0.0 {
            0.0
        } else {
            sqrtf(a)
        }
    }
}

/// `Compressor::compressionDb`.
pub fn compressor_db(detector_db: f32, threshold_db: f32, ratio: f32, soft_knee: bool) -> f32 {
    const KNEE: f32 = 3.0;
    if soft_knee {
        let s_db = threshold_db - KNEE;
        if detector_db <= s_db {
            return 0.0;
        }
        let ix = KNEE * fmin(ratio, 1000.0) + threshold_db;
        let iy = KNEE + threshold_db;
        let t = (detector_db - s_db) / (ix - threshold_db);
        let px = t * (ix - threshold_db) + threshold_db;
        let py = t * (iy - threshold_db) + threshold_db;
        let s = (py - s_db) / (px - s_db);
        let mut c = detector_db - s_db;
        c -= s * (detector_db - s_db);
        return c;
    }
    if detector_db <= threshold_db {
        return 0.0;
    }
    let mut c = detector_db - threshold_db;
    c -= c / ratio;
    c
}

/// `NoiseGate::compressionDb`.
pub fn noise_gate_db(detector_db: f32, threshold_db: f32, ratio: f32, soft_knee: bool) -> f32 {
    const KNEE: f32 = 6.0;
    if soft_knee {
        let range = threshold_db - AMP_MIN_DB;
        let ix = threshold_db + KNEE;
        let iy = 0.0f32;
        if detector_db >= ix {
            return 0.0;
        }
        let ox = threshold_db - range / ratio;
        if detector_db <= ox {
            return -AMP_MIN_DB;
        }
        let oy = AMP_MIN_DB;
        let t = (detector_db - ox) / (ix - ox);
        let px = t * (ix - threshold_db) + threshold_db;
        let py = t * (iy - threshold_db) + threshold_db;
        let s = (py - oy) / (px - ox);
        return -(oy + s * (detector_db - ox));
    }
    if detector_db >= threshold_db {
        return 0.0;
    }
    let d = threshold_db - detector_db;
    fmin(d * ratio - d, -AMP_MIN_DB)
}

// ------------------------------------------------------------------------------------------------
// Filters

/// `BiquadFilter<double>` (the f32 variant is [`BiquadF32`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct BiquadF64 {
    a0: f64,
    a1: f64,
    a2: f64,
    b1: f64,
    b2: f64,
    x: [f64; 3],
    y: [f64; 3],
}

impl BiquadF64 {
    pub fn set_params(&mut self, a0: f64, a1: f64, a2: f64, b0: f64, b1: f64, b2: f64) {
        let ib0 = 1.0 / b0;
        self.a0 = a0 * ib0;
        self.a1 = a1 * ib0;
        self.a2 = a2 * ib0;
        self.b1 = b1 * ib0;
        self.b2 = b2 * ib0;
    }
    pub fn reset(&mut self) {
        self.x = [0.0; 3];
        self.y = [0.0; 3];
    }
    #[inline]
    pub fn next(&mut self, s: f32) -> f32 {
        self.x[2] = self.x[1];
        self.x[1] = self.x[0];
        self.x[0] = s as f64;
        self.y[2] = self.y[1];
        self.y[1] = self.y[0];
        let mut y = self.a0 * self.x[0];
        y += self.a1 * self.x[1];
        y += self.a2 * self.x[2];
        y -= self.b1 * self.y[1];
        y -= self.b2 * self.y[2];
        self.y[0] = y;
        y as f32
    }
}

/// `BiquadFilter<float>`.
#[derive(Clone, Copy, Debug, Default)]
pub struct BiquadF32 {
    a0: f32,
    a1: f32,
    a2: f32,
    b1: f32,
    b2: f32,
    x: [f32; 3],
    y: [f32; 3],
}

impl BiquadF32 {
    pub fn set_params(&mut self, a0: f32, a1: f32, a2: f32, b0: f32, b1: f32, b2: f32) {
        let ib0 = (1.0f64 / b0 as f64) as f32;
        self.a0 = a0 * ib0;
        self.a1 = a1 * ib0;
        self.a2 = a2 * ib0;
        self.b1 = b1 * ib0;
        self.b2 = b2 * ib0;
    }
    pub fn reset(&mut self) {
        self.x = [0.0; 3];
        self.y = [0.0; 3];
    }
    #[inline]
    pub fn next(&mut self, s: f32) -> f32 {
        self.x[2] = self.x[1];
        self.x[1] = self.x[0];
        self.x[0] = s;
        self.y[2] = self.y[1];
        self.y[1] = self.y[0];
        let mut y = self.a0 * self.x[0];
        y += self.a1 * self.x[1];
        y += self.a2 * self.x[2];
        y -= self.b1 * self.y[1];
        y -= self.b2 * self.y[2];
        self.y[0] = y;
        y
    }
}

/// `LowPassFilter` (RBJ cookbook, double biquad).
#[derive(Clone, Copy, Debug)]
pub struct LowPassFilter {
    sample_rate: f32,
    cutoff: f32,
    q: f32,
    pub biquad: BiquadF64,
}

impl Default for LowPassFilter {
    fn default() -> Self {
        LowPassFilter::new(1000.0, 100.0, 0.001)
    }
}

impl LowPassFilter {
    pub fn new(sample_rate: f32, cutoff: f32, q: f32) -> Self {
        let mut f = LowPassFilter { sample_rate: 0.0, cutoff: 0.0, q: 0.0, biquad: BiquadF64::default() };
        f.set_params(sample_rate, cutoff, q);
        f
    }
    pub fn set_params(&mut self, sample_rate: f32, cutoff: f32, q: f32) {
        if self.sample_rate == sample_rate && self.cutoff == cutoff && self.q == q {
            return;
        }
        self.sample_rate = sample_rate;
        self.cutoff = cutoff;
        self.q = q;
        let w0 = 2.0 * PI * (cutoff / sample_rate) as f64;
        let c = libm::cos(w0);
        let alpha = libm::sin(w0) / (2.0 * q as f64);
        self.biquad.set_params((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha);
    }
    pub fn reset(&mut self) {
        self.biquad.reset();
    }
    #[inline]
    pub fn next(&mut self, s: f32) -> f32 {
        self.biquad.next(s)
    }
}

/// `PucketteEnvelopeFollower`.
#[derive(Clone, Copy, Debug, Default)]
pub struct EnvelopeFollower {
    dc: DcBlocker,
    filter: LowPassFilter,
}

impl EnvelopeFollower {
    pub fn set_params(&mut self, sample_rate: f32, sensitivity: f32) {
        let cutoff = 100.0 + sensitivity * (10000.0 - 100.0);
        self.filter.set_params(sample_rate, cutoff, 0.001);
    }
    pub fn next(&mut self, s: f32) -> f32 {
        let d = self.dc.next(s);
        self.filter.next(d.abs())
    }
}

// ------------------------------------------------------------------------------------------------
// Envelopes

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Stopped,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// `dsp::ADSR`.
#[derive(Clone, Copy, Debug)]
pub struct Adsr {
    sample_rate: f32,
    sample_time: f32,
    pub stage: Stage,
    gated: bool,
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    attack_shape: f32,
    decay_shape: f32,
    release_shape: f32,
    progress: f32,
    release_level: f32,
    pub envelope: f32,
}

impl Adsr {
    pub fn new(linear: bool, sample_rate: f32) -> Self {
        let mut a = Adsr {
            sample_rate: -1.0,
            sample_time: 0.0,
            stage: Stage::Stopped,
            gated: false,
            attack: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: 0.0,
            attack_shape: 0.0,
            decay_shape: 0.0,
            release_shape: 0.0,
            progress: 0.0,
            release_level: 0.0,
            envelope: 0.0,
        };
        a.set_sample_rate(fmax(1.0, sample_rate));
        a.set_linear_shape(linear);
        a
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if self.sample_rate != sr {
            self.sample_rate = sr;
            self.sample_time = 1.0 / sr;
        }
    }
    pub fn reset(&mut self) {
        self.stage = Stage::Stopped;
        self.gated = false;
        self.envelope = 0.0;
    }
    pub fn set_gate(&mut self, high: bool) {
        self.gated = high;
    }
    pub fn set_attack(&mut self, s: f32) {
        self.attack = fmax(s, 0.001);
    }
    pub fn set_decay(&mut self, s: f32) {
        self.decay = fmax(s, 0.001);
    }
    pub fn set_sustain(&mut self, l: f32) {
        self.sustain = l;
    }
    pub fn set_release(&mut self, s: f32) {
        self.release = fmax(s, 0.001);
    }
    pub fn set_linear_shape(&mut self, linear: bool) {
        if linear {
            self.set_shapes(1.0, 1.0, 1.0);
        } else {
            self.set_shapes(0.5, 2.0, 2.0);
        }
    }
    pub fn set_shapes(&mut self, a: f32, d: f32, r: f32) {
        self.attack_shape = a;
        self.decay_shape = d;
        self.release_shape = r;
    }
    pub fn is_stage(&self, s: Stage) -> bool {
        self.stage == s
    }
    pub fn retrigger(&mut self) {
        if self.stage == Stage::Stopped {
            self.stage = Stage::Attack;
            self.progress = 0.0;
        } else {
            self.stage = Stage::Attack;
            let e = powf(self.envelope, 1.0 / self.attack_shape);
            self.progress = e * self.attack;
        }
    }
    pub fn next(&mut self) -> f32 {
        if self.gated {
            match self.stage {
                Stage::Stopped => {
                    self.stage = Stage::Attack;
                    self.progress = 0.0;
                }
                Stage::Attack => {
                    if self.envelope >= 1.0 {
                        self.stage = Stage::Decay;
                        self.progress = 0.0;
                    }
                }
                Stage::Decay => {
                    if self.progress >= self.decay {
                        self.stage = Stage::Sustain;
                        self.progress = 0.0;
                    }
                }
                Stage::Sustain => {}
                Stage::Release => {
                    self.stage = Stage::Attack;
                    self.progress = self.attack * powf(self.envelope, self.release_shape);
                }
            }
        } else {
            match self.stage {
                Stage::Stopped => {}
                Stage::Attack | Stage::Decay | Stage::Sustain => {
                    self.stage = Stage::Release;
                    self.progress = 0.0;
                    self.release_level = self.envelope;
                }
                Stage::Release => {
                    if self.progress >= self.release {
                        self.stage = Stage::Stopped;
                    }
                }
            }
        }
        match self.stage {
            Stage::Stopped => self.envelope = 0.0,
            Stage::Attack => {
                self.progress += self.sample_time;
                self.envelope = fmin(1.0, self.progress / self.attack);
                self.envelope = powf(self.envelope, self.attack_shape);
            }
            Stage::Decay => {
                self.progress += self.sample_time;
                self.envelope = fmin(1.0, self.progress / self.decay);
                self.envelope = powf(1.0 - self.envelope, self.decay_shape);
                self.envelope *= 1.0 - self.sustain;
                self.envelope += self.sustain;
            }
            Stage::Sustain => self.envelope = self.sustain,
            Stage::Release => {
                self.progress += self.sample_time;
                self.envelope = fmin(1.0, self.progress / self.release);
                self.envelope = powf(1.0 - self.envelope, self.release_shape);
                self.envelope *= self.release_level;
            }
        }
        self.envelope
    }
}

// ------------------------------------------------------------------------------------------------
// Oscillators

pub const CYCLE: u64 = u32::MAX as u64;
pub const TWO_PI_F: f32 = (2.0 * PI) as f32;
/// `(float)cyclePhase`
pub const CYCLE_F: f32 = 4_294_967_296.0;

/// What a phasor turns its phase into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    /// Plain `Phasor::nextForPhase` (returns the phase as float).
    Raw,
    Sine,
    Saw,
    Triangle,
    Square,
    /// `SteppedRandomOscillator`.
    SteppedRandom,
}

/// `Phasor` with the sub-classes' `nextForPhase` selected by [`Wave`].
#[derive(Clone, Debug)]
pub struct Phasor {
    pub sample_rate: f32,
    pub frequency: f32,
    pub delta: i64,
    pub phase: u64,
    sample_width: f32,
    sample_phase: u64,
    pub wave: Wave,
    // SquareOscillator
    pw_input: f32,
    last_cycle: u64,
    pulse_width: u64,
    next_pulse_width: u64,
    positive: bool,
    // TablePhasor interpolation (sine): true = interpolate
    interpolate: bool,
    // SteppedRandom
    rand_table: Option<Box<[f32]>>,
    seed: u64,
    pub current: f32,
}

impl Phasor {
    pub fn new(wave: Wave, sample_rate: f32, frequency: f32) -> Self {
        let pw = (CYCLE_F * 0.5) as u64;
        let mut p = Phasor {
            sample_rate: if sample_rate > 1.0 { sample_rate } else { 1.0 },
            frequency,
            delta: 0,
            phase: 0,
            sample_width: 0.0,
            sample_phase: 0,
            wave,
            pw_input: -1.0,
            last_cycle: u64::MAX,
            pulse_width: pw,
            next_pulse_width: pw,
            positive: true,
            interpolate: true,
            rand_table: None,
            seed: 0,
            current: 0.0,
        };
        p.set_phase(0.0);
        if wave == Wave::SteppedRandom {
            p.seed = next_seed() as u64;
            let mut noise = WhiteNoise::new();
            p.rand_table = Some((0..4096).map(|_| noise.next()).collect());
        }
        p.update();
        p
    }
    /// `SineTableOscillator` with INTERPOLATION_OFF.
    pub fn set_interpolation(&mut self, on: bool) {
        self.interpolate = on;
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if self.sample_rate != sr && sr >= 1.0 {
            self.sample_rate = sr;
            self.update();
        }
    }
    pub fn set_frequency(&mut self, f: f32) {
        if self.frequency != f {
            self.frequency = f;
            self.update();
        }
    }
    pub fn update(&mut self) {
        let d = f2i64((self.frequency / self.sample_rate) * CYCLE_F);
        // (int64_t) % (uint64_t) is computed in uint64_t.
        self.delta = ((d as u64) % CYCLE) as i64;
    }
    pub fn set_sample_width(&mut self, sw: f32) {
        let sw = if sw < 0.0 {
            0.0
        } else if sw > 0.25 {
            0.25
        } else {
            sw
        };
        if self.sample_width != sw {
            self.sample_width = sw;
            self.sample_phase = if sw > 0.001 { f2u64(sw * CYCLE_F) } else { 0 };
        }
    }
    pub fn reset_phase(&mut self) {
        if self.wave == Wave::SteppedRandom {
            self.phase -= self.phase % CYCLE;
            self.phase = self.phase.wrapping_add(CYCLE);
        } else {
            self.phase = 0;
        }
    }
    pub fn set_phase(&mut self, radians: f32) {
        self.phase = f2i64((radians / TWO_PI_F) * CYCLE_F) as u64;
    }
    #[inline]
    pub fn advance(&mut self) {
        self.phase = self.phase.wrapping_add(self.delta as u64);
    }
    #[inline]
    pub fn next(&mut self) -> f32 {
        self.advance();
        let ph = if self.sample_phase > 0 { self.phase - (self.phase % self.sample_phase) } else { self.phase };
        self.current = self.next_for_phase(ph);
        self.current
    }
    pub fn next_from_phasor(&mut self, other_phase: u64, offset: i64) -> f32 {
        let mut o = (offset as u64).wrapping_add(other_phase);
        if self.sample_phase > 0 {
            o -= o % self.sample_phase;
        }
        self.next_for_phase(o)
    }
    pub fn next_for_phase(&mut self, phase: u64) -> f32 {
        match self.wave {
            Wave::Raw => phase as f32,
            Wave::Sine => {
                let t = sine_table();
                let len = t.len();
                let phase = phase % CYCLE;
                if !self.interpolate {
                    let i = (((phase << 16) / CYCLE).wrapping_mul(len as u64) >> 16) as i32;
                    return t.value(i % len);
                }
                let mut fi = phase as f64 / CYCLE as f64;
                fi *= len as f64;
                let mut i = d2i32(fi);
                if i >= len {
                    i = 0;
                }
                let v1 = t.value(i);
                let v2 = t.value(if i + 1 == len { 0 } else { i + 1 });
                (v1 as f64 + (fi - i as f64) * (v2 - v1) as f64) as f32
            }
            Wave::Saw => ((phase % CYCLE) as f32 / CYCLE_F) * 2.0 - 1.0,
            Wave::Triangle => {
                let phase = phase % CYCLE;
                let p = (phase as f32 / CYCLE_F) * 4.0;
                if phase < (CYCLE_F * 0.25) as u64 {
                    p
                } else if phase < (CYCLE_F * 0.75) as u64 {
                    2.0 - p
                } else {
                    p - 4.0
                }
            }
            Wave::Square => {
                let cycle = phase / CYCLE;
                if self.last_cycle != cycle {
                    self.last_cycle = cycle;
                    self.pulse_width = self.next_pulse_width;
                }
                let phase = phase % CYCLE;
                if self.positive {
                    if phase >= self.pulse_width {
                        self.positive = false;
                        return -1.0;
                    }
                    return 1.0;
                }
                if phase < self.pulse_width {
                    self.positive = true;
                    return 1.0;
                }
                -1.0
            }
            Wave::SteppedRandom => {
                let i = phase / CYCLE;
                let t = self.rand_table.as_ref().unwrap();
                let s = self.seed.wrapping_add(i);
                t[((s.wrapping_add(s % 4093)) % 4096) as usize]
            }
        }
    }
    /// `SquareOscillator::setPulseWidth`.
    pub fn set_pulse_width(&mut self, pw: f32) {
        if self.pw_input == pw {
            return;
        }
        self.pw_input = pw;
        let pw = if pw >= 0.97 {
            0.97
        } else if pw <= 0.03 {
            0.03
        } else {
            pw
        };
        self.next_pulse_width = f2u64(CYCLE_F * pw);
    }
}

/// `SineOscillator` (Vicanek recursive quadrature, double).
#[derive(Clone, Copy, Debug)]
pub struct SineOscillator {
    sample_rate: f32,
    frequency: f32,
    k1: f64,
    k2: f64,
    x: f64,
    y: f64,
}

impl SineOscillator {
    pub fn new(sample_rate: f64, frequency: f64, initial_phase: f64) -> Self {
        let mut s = SineOscillator { sample_rate: if sample_rate > 1.0 { sample_rate as f32 } else { 1.0 }, frequency: frequency as f32, k1: 0.0, k2: 0.0, x: 0.0, y: 0.0 };
        s.set_phase(initial_phase);
        s.update();
        s
    }
    pub fn set_phase(&mut self, p: f64) {
        self.x = libm::cos(p);
        self.y = libm::sin(p);
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if self.sample_rate != sr && sr >= 1.0 {
            self.sample_rate = sr;
            self.update();
        }
    }
    pub fn set_frequency(&mut self, f: f32) {
        if self.frequency != f {
            self.frequency = f;
            self.update();
        }
    }
    fn update(&mut self) {
        let w = (self.frequency / self.sample_rate) as f64 * 2.0 * PI;
        self.k1 = libm::tan(w / 2.0);
        self.k2 = 2.0 * self.k1 / (1.0 + self.k1 * self.k1);
    }
    pub fn next(&mut self) -> f32 {
        let t = self.x - self.k1 * self.y;
        self.y += self.k2 * t;
        self.x = t - self.k1 * self.y;
        self.y as f32
    }
}

/// `BandLimitedSawOscillator` / `BandLimitedSquareOscillator` (with `SaturatingSawOscillator`).
#[derive(Clone, Debug)]
pub struct BandLimited {
    pub phasor: Phasor,
    quality: i32,
    qd: u64,
    half_table_len: f32,
    saturation: f32,
    saturation_norm: f32,
    // square
    pub square: bool,
    pw_input: f32,
    dc_correction: bool,
    last_cycle: u64,
    pulse_width: i64,
    next_pulse_width: i64,
    offset: f32,
    next_offset: f32,
    dc_offset: f32,
    next_dc_offset: f32,
    pub current: f32,
}

impl BandLimited {
    pub fn new(square: bool, sample_rate: f32, frequency: f32, quality: i32) -> Self {
        let mut b = BandLimited {
            phasor: Phasor::new(Wave::Raw, sample_rate, frequency),
            quality,
            qd: 0,
            half_table_len: (blep_table().len() / 2) as f32,
            saturation: 0.0,
            saturation_norm: 1.0,
            square,
            pw_input: -1.0,
            dc_correction: false,
            last_cycle: u64::MAX,
            pulse_width: 0,
            next_pulse_width: 0,
            offset: 0.0,
            next_offset: 0.0,
            dc_offset: 0.0,
            next_dc_offset: 0.0,
            current: 0.0,
        };
        b.update();
        if square {
            b.set_pulse_width(0.5, true);
        }
        b
    }
    fn update(&mut self) {
        self.phasor.update();
        let q = self.quality.min(f2i32(0.5 * (self.phasor.sample_rate / self.phasor.frequency)));
        self.qd = (q as i64).wrapping_mul(self.phasor.delta) as u64;
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        if self.phasor.sample_rate != sr && sr >= 1.0 {
            self.phasor.sample_rate = sr;
            self.update();
        }
    }
    pub fn set_frequency(&mut self, f: f32) {
        if self.phasor.frequency != f {
            self.phasor.frequency = f;
            self.update();
        }
    }
    pub fn set_quality(&mut self, q: i32) {
        if self.quality != q {
            self.quality = q;
            self.update();
        }
    }
    pub fn set_saturation(&mut self, s: f32) {
        if self.saturation != s {
            self.saturation = s;
            if s >= 0.1 {
                self.saturation_norm = if s < 1.0 { 1.0 / tanhf((s as f64 * PI) as f32) } else { 1.0 };
            }
        }
    }
    pub fn set_pulse_width(&mut self, pw: f32, dc_correction: bool) {
        if self.pw_input == pw && self.dc_correction == dc_correction {
            return;
        }
        self.pw_input = pw;
        self.dc_correction = dc_correction;
        let pw = if pw >= 0.97 {
            0.97
        } else if pw <= 0.03 {
            0.03
        } else {
            pw
        };
        self.next_pulse_width = f2i64(CYCLE_F * pw);
        self.next_offset = if pw as f64 > 0.5 { 2.0 * pw - 1.0 } else { -(1.0 - 2.0 * pw) };
        self.next_dc_offset = if dc_correction { 1.0 - 2.0 * pw } else { 0.0 };
    }
    fn saw_for_phase(&self, phase: u64) -> f32 {
        let phase = phase % CYCLE;
        let mut sample = ((phase % CYCLE) as f32 / CYCLE_F) * 2.0 - 1.0;
        if self.saturation >= 0.1 {
            sample = fast_tanhf(((sample * self.saturation) as f64 * PI) as f32) * self.saturation_norm;
        }
        let t = blep_table();
        if phase > CYCLE.wrapping_sub(self.qd) {
            let mut i = (CYCLE - phase) as f32 / self.qd as f32;
            i = (1.0 - i) * self.half_table_len;
            sample -= t.value(f2i32(i));
        } else if phase < self.qd {
            let mut i = phase as f32 / self.qd as f32;
            i *= self.half_table_len - 1.0;
            i += self.half_table_len;
            sample -= t.value(f2i32(i));
        }
        sample
    }
    pub fn next_for_phase(&mut self, phase: u64) -> f32 {
        if !self.square {
            return self.saw_for_phase(phase);
        }
        let cycle = phase / CYCLE;
        if self.last_cycle != cycle {
            self.last_cycle = cycle;
            self.pulse_width = self.next_pulse_width;
            self.offset = self.next_offset;
            self.dc_offset = self.next_dc_offset;
        }
        let mut s = -self.saw_for_phase(phase);
        s += self.saw_for_phase(phase.wrapping_sub(self.pulse_width as u64));
        s + self.offset + self.dc_offset
    }
    pub fn next(&mut self) -> f32 {
        self.phasor.advance();
        let p = &self.phasor;
        let ph = if p.sample_phase > 0 { p.phase - (p.phase % p.sample_phase) } else { p.phase };
        self.current = self.next_for_phase(ph);
        self.current
    }
}

/// `RandomWalk`.
pub struct RandomWalk {
    min: f32,
    max: f32,
    pub last: f32,
    last_out: f32,
    damp: f32,
    bias: f32,
    bias_damp: f32,
    noise: WhiteNoise,
    filter: LowPassFilter,
}

impl RandomWalk {
    pub fn new(min: f32, max: f32, sample_rate: f32, change: f32) -> Self {
        let mut r = RandomWalk { min, max, last: 0.0, last_out: 0.0, damp: 0.0, bias: 0.0, bias_damp: 1.0, noise: WhiteNoise::new(), filter: LowPassFilter::default() };
        r.set_params(sample_rate, change);
        r
    }
    pub fn set_params(&mut self, sample_rate: f32, change: f32) {
        self.filter.set_params(sample_rate, fmax(2.0, change * 0.49 * fmin(44100.0, sample_rate)), 0.001);
        let max_damp = 0.98f32;
        let min_damp = 0.9999f32;
        self.damp = max_damp + (1.0 - change) * (min_damp - max_damp);
        self.bias_damp = 1.0 - change * (2.0 / sample_rate);
    }
    pub fn jump(&mut self) {
        let mut x = self.noise.next().abs() * (self.max - self.min);
        x += self.min;
        self.tell(x);
    }
    pub fn tell(&mut self, v: f32) {
        self.last = v;
        self.bias = v;
        self.filter.reset();
    }
    pub fn next(&mut self) -> f32 {
        let mut delta = self.noise.next();
        if (self.last_out >= self.max && delta > 0.0) || (self.last_out <= self.min && delta < 0.0) {
            delta = -delta;
        }
        self.last = self.damp * self.last + delta;
        self.bias *= self.bias_damp;
        self.last_out = fmin(fmax(self.bias + self.filter.next(self.last), self.min), self.max);
        self.last_out
    }
}

// ------------------------------------------------------------------------------------------------
// Pitch

pub const REFERENCE_FREQUENCY: f32 = 261.626;

#[inline]
pub fn cv_to_frequency(cv: f32) -> f32 {
    // powf(2.0, cv) is the C float powf.
    powf(2.0, cv) * REFERENCE_FREQUENCY
}

pub const REFERENCE_SEMITONE: f32 = 60.0;
pub const TWELFTH_ROOT_TWO: f32 = 1.059_463_094_359_295_3;

#[inline]
pub fn frequency_to_semitone(f: f32) -> f32 {
    let log_twelfth_root_two = logf(TWELFTH_ROOT_TWO);
    logf(f / REFERENCE_FREQUENCY) / log_twelfth_root_two + REFERENCE_SEMITONE
}

#[inline]
pub fn semitone_to_frequency(s: f32) -> f32 {
    powf(TWELFTH_ROOT_TWO, s - REFERENCE_SEMITONE) * REFERENCE_FREQUENCY
}

#[inline]
pub fn frequency_to_cv(f: f32) -> f32 {
    log2f(f / REFERENCE_FREQUENCY)
}

/// `PositiveZeroCrossing`.
#[derive(Clone, Copy, Debug)]
pub struct PositiveZeroCrossing {
    state: u8,
    triggerable: bool,
    zero_count: i32,
}

impl Default for PositiveZeroCrossing {
    fn default() -> Self {
        PositiveZeroCrossing { state: 0, triggerable: true, zero_count: 0 }
    }
}

impl PositiveZeroCrossing {
    pub fn new(triggerable: bool) -> Self {
        PositiveZeroCrossing { state: 0, triggerable, zero_count: 0 }
    }
    pub fn reset(&mut self) {
        self.state = 0;
    }
    pub fn next(&mut self, s: f32) -> bool {
        const POS: f32 = 0.01;
        const NEG: f32 = -0.01;
        match self.state {
            0 => {
                if s > POS {
                    self.state = 1;
                    return true;
                }
            }
            1 => {
                if s < NEG {
                    self.state = 0;
                } else if s < POS && self.triggerable {
                    self.state = 2;
                    self.zero_count = 1;
                }
            }
            _ => {
                if s >= NEG {
                    self.zero_count += 1;
                    if self.zero_count >= 20 {
                        self.state = 0;
                    }
                } else {
                    self.state = 0;
                }
            }
        }
        false
    }
}

/// jansson `json_real_value` (0 for integers), `json_integer_value` (0 for reals) and
/// `json_is_true`.
#[cfg(feature = "std")]
pub mod json {
    use serde_json::Value;
    pub fn real(v: &Value) -> f32 {
        if v.is_f64() {
            v.as_f64().unwrap() as f32
        } else {
            0.0
        }
    }
    pub fn number(v: &Value) -> f32 {
        v.as_f64().unwrap_or(0.0) as f32
    }
    pub fn int(v: &Value) -> i64 {
        if v.is_i64() || v.is_u64() {
            v.as_i64().unwrap_or(0)
        } else {
            0
        }
    }
    pub fn is_true(v: &Value) -> bool {
        v == &Value::Bool(true)
    }
}
