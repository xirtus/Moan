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

    /// Both oscillators emit before advancing. A wrap during this interval
    /// affects the next sample, with only the time after the crossing left.
    #[inline]
    pub fn sync_to(&mut self, master: &Dco, dt: f32, master_dt: f32) {
        if master.wrapped && master_dt > 0.0 {
            let remaining = (master.phase / master_dt.min(0.45)).min(1.0);
            self.phase = dt.clamp(0.0, 0.45) * remaining;
        }
    }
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
    phase: f64,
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
        // Compute the fractional part before adding the write index.
        // This avoids quantizing a slow sweep near the end of the buffer.
        let whole = delay.floor();
        let f = delay - whole;
        let i = self.w.wrapping_sub(whole as usize);
        let mask = Self::LEN - 1;
        let a = self.buf[i.wrapping_add(1) & mask];
        let b = self.buf[i & mask];
        let c = self.buf[i.wrapping_sub(1) & mask];
        let d = self.buf[i.wrapping_sub(2) & mask];
        b + f * ((c - b) - (1.0 - f) *
            ((2.0 - f) * (a - 2.0*b + c) + (1.0 + f) * (b - 2.0*c + d)) / 6.0)
    }

    /// mode 0 = off, 1 = I (slow, gentle), 2 = II (faster, deeper)
    #[inline]
    pub fn tick(&mut self, x: f32, mode: u8, sr: f32) -> (f32, f32) {
        self.buf[self.w] = x;
        let out = if mode == 0 {
            (x, x)
        } else {
            let (rate, center, depth) = if mode == 1 { (0.42, 0.0055, 0.0017) } else { (0.78, 0.0050, 0.0026) };
            self.phase += rate / sr as f64;
            if self.phase >= 1.0 { self.phase -= 1.0; }
            let tri = (4.0 * (self.phase - 0.5).abs() - 1.0) as f32;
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

#[cfg(test)]
mod sync_tests {
    use super::{Dco, Rng};

    #[test]
    fn unison_sync_nulls_after_first_wrap() {
        for sr in [44_100.0, 48_000.0, 96_000.0] {
            let dt = 1760.0 / sr;
            for wave in [1, 2, 3] {
                let mut master = Dco::new(0.1);
                let mut slave = Dco::new(0.7);
                let mut rng = Rng(42);
                let mut synced = false;
                let mut energy = 0.0;
                for _ in 0..4096 {
                    let a = master.tick(dt, wave, &mut rng);
                    let b = slave.tick(dt, wave, &mut rng);
                    slave.sync_to(&master, dt, dt);
                    if synced {
                        energy += (a - b) * (a - b);
                    }
                    synced |= master.wrapped;
                }
                assert!(synced && energy < 1e-8, "sr={sr} wave={wave} energy={energy}");
            }
        }
    }

    #[test]
    fn sync_preserves_fraction_of_sample_after_wrap() {
        let mut master = Dco::new(0.9375);
        let mut slave = Dco::new(0.25);
        let mut rng = Rng(42);
        master.tick(0.125, 3, &mut rng);
        slave.tick(0.1875, 3, &mut rng);
        slave.sync_to(&master, 0.1875, 0.125);
        assert_eq!(slave.phase, 0.09375);
    }
}


#[test]
fn chorus_fractional_delay_preserves_treble() {
    let mut c = Chorus::new();
    for (i, v) in c.buf.iter_mut().enumerate() {
        *v = [1., 0., -1., 0.][i % 4];
    }
    assert!((c.read(4.5) - 0.625).abs() < 1e-6);
    assert_eq!(c.read(4.0), 1.0);
}
