//! Voice building blocks: band-limited DCOs, a 4-pole OTA-style ladder,
//! RC-shaped envelopes, a delayed LFO and a stereo bucket-brigade chorus.

use core::f32::consts::PI;

#[inline]
pub fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Tiny deterministic xorshift noise.
#[derive(Clone, Copy)]
pub struct Rng(pub u32);
impl Rng {
    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Waveforms in switch order: noise, square, pulse, saw.
#[derive(Clone, Copy)]
pub struct Dco {
    pub phase: f32,
    pub wrapped: bool,
}

impl Dco {
    pub const fn new(phase: f32) -> Self { Self { phase, wrapped: false } }

    /// Advance by `dt` (cycles per sample) and return the band-limited sample.
    #[inline]
    pub fn tick(&mut self, dt: f32, wave: u8, rng: &mut Rng) -> f32 {
        let dt = dt.clamp(0.0, 0.45);
        let t = self.phase;
        let out = match wave {
            0 => rng.next_f32() * 0.8,
            1 => {
                let mut s = if t < 0.5 { 1.0 } else { -1.0 };
                s += poly_blep(t, dt);
                s -= poly_blep((t + 0.5) % 1.0, dt);
                s * 0.8
            }
            2 => {
                const W: f32 = 0.22;
                let mut s = if t < W { 1.0 } else { -1.0 };
                s += poly_blep(t, dt);
                s -= poly_blep((t + 1.0 - W) % 1.0, dt);
                // remove DC of a narrow pulse
                (s + (1.0 - 2.0 * W)) * 0.8
            }
            _ => {
                let s = 2.0 * t - 1.0 - poly_blep(t, dt);
                -s * 0.8
            }
        };
        self.phase += dt;
        self.wrapped = false;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.wrapped = true;
        }
        out
    }

    #[inline]
    pub fn hard_reset(&mut self) { self.phase = 0.0; }
}

/// Zero-delay-feedback 24 dB/oct ladder with a soft-saturating input stage.
#[derive(Clone, Copy, Default)]
pub struct Ladder {
    s: [f32; 4],
}

impl Ladder {
    pub fn reset(&mut self) { self.s = [0.0; 4]; }

    #[inline]
    pub fn tick(&mut self, x: f32, fc: f32, res: f32, sr: f32) -> f32 {
        let g = (PI * (fc / sr).clamp(1.0e-5, 0.49)).tan();
        let gg = g / (1.0 + g);
        let k = res * 4.15;
        let inv = 1.0 / (1.0 + g);
        let s = &mut self.s;
        let sig = gg * gg * gg * s[0] * inv + gg * gg * s[1] * inv + gg * s[2] * inv + s[3] * inv;
        let g4 = gg * gg * gg * gg;
        // passband gain compensation so resonance doesn't thin the sound out
        let xin = x * (1.0 + 0.6 * res);
        let mut u = (xin - k * sig) / (1.0 + k * g4);
        u = u.tanh();
        let mut y = u;
        for st in s.iter_mut() {
            let v = (y - *st) * gg;
            let o = v + *st;
            *st = o + v + 1.0e-20;
            y = o;
        }
        y
    }
}

/// One-pole high-pass.
#[derive(Clone, Copy, Default)]
pub struct OnePoleHp {
    z: f32,
}
impl OnePoleHp {
    #[inline]
    pub fn tick(&mut self, x: f32, fc: f32, sr: f32) -> f32 {
        if fc <= 0.0 {
            return x;
        }
        let a = (-2.0 * PI * fc / sr).exp();
        self.z = x * (1.0 - a) + self.z * a;
        x - self.z
    }
    pub fn reset(&mut self) { self.z = 0.0; }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stage { Idle, Attack, Decay, Release }

/// RC-curve ADSR (attack overshoots its target like a capacitor charging
/// towards a higher rail, then decays exponentially).
#[derive(Clone, Copy)]
pub struct Adsr {
    pub stage: Stage,
    pub value: f32,
    a: f32,
    d: f32,
    r: f32,
    sus: f32,
}

impl Adsr {
    pub const fn new() -> Self {
        Self { stage: Stage::Idle, value: 0.0, a: 0.0, d: 0.0, r: 0.0, sus: 0.0 }
    }
    /// Times in seconds.
    pub fn set(&mut self, att: f32, dec: f32, sus: f32, rel: f32, sr: f32) {
        // attack is a charge towards 1.35, reaching 1.0 in `att` seconds
        self.a = (-(1.0f32 / (1.0 - 1.0 / 1.35)).ln() / (att.max(0.0005) * sr)).exp();
        self.d = (-4.6 / (dec.max(0.001) * sr)).exp();
        self.r = (-4.6 / (rel.max(0.001) * sr)).exp();
        self.sus = sus.clamp(0.0, 1.0);
    }
    pub fn gate_on(&mut self) { self.stage = Stage::Attack; }
    pub fn gate_off(&mut self) {
        if self.stage != Stage::Idle { self.stage = Stage::Release; }
    }
    #[inline]
    pub fn tick(&mut self) -> f32 {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.value = 1.35 + (self.value - 1.35) * self.a;
                if self.value >= 1.0 {
                    self.value = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => self.value = self.sus + (self.value - self.sus) * self.d,
            Stage::Release => {
                self.value *= self.r;
                if self.value < 1.0e-5 {
                    self.value = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.value
    }
}

/// Stereo bucket-brigade style chorus (two modes, like a two-button panel).
pub struct Chorus {
    buf: [f32; Self::LEN],
    w: usize,
    phase: f32,
    lp_l: f32,
    lp_r: f32,
}

impl Chorus {
    const LEN: usize = 16384;
    pub fn new() -> Self { Self { buf: [0.0; Self::LEN], w: 0, phase: 0.0, lp_l: 0.0, lp_r: 0.0 } }
    pub fn reset(&mut self) {
        self.buf = [0.0; Self::LEN];
        self.phase = 0.0;
        self.lp_l = 0.0;
        self.lp_r = 0.0;
    }

    #[inline]
    fn read(&self, delay: f32) -> f32 {
        let pos = self.w as f32 - delay;
        let pos = if pos < 0.0 { pos + Self::LEN as f32 } else { pos };
        let i = pos as usize % Self::LEN;
        let f = pos - pos.floor();
        let a = self.buf[i];
        let b = self.buf[(i + 1) % Self::LEN];
        a + (b - a) * f
    }

    /// mode 0 = off, 1 = I (slow, gentle), 2 = II (faster, deeper)
    #[inline]
    pub fn tick(&mut self, x: f32, mode: u8, sr: f32) -> (f32, f32) {
        self.buf[self.w] = x;
        let out = if mode == 0 {
            (x, x)
        } else {
            let (rate, center, depth) = if mode == 1 { (0.42, 0.0055, 0.0017) } else { (0.78, 0.0050, 0.0026) };
            self.phase += rate / sr;
            if self.phase >= 1.0 { self.phase -= 1.0; }
            let tri = 4.0 * (self.phase - 0.5).abs() - 1.0;
            let dl = (center + depth * tri) * sr;
            let dr = (center - depth * tri) * sr;
            let wl = self.read(dl);
            let wr = self.read(dr);
            // BBD clock-limited bandwidth
            let c = (-2.0 * PI * 9000.0 / sr).exp();
            self.lp_l = wl * (1.0 - c) + self.lp_l * c;
            self.lp_r = wr * (1.0 - c) + self.lp_r * c;
            ((x + self.lp_l) * 0.75, (x + self.lp_r) * 0.75)
        };
        self.w = (self.w + 1) % Self::LEN;
        out
    }
}
