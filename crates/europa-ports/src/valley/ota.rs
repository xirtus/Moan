// SPDX-License-Identifier: GPL-3.0-or-later
//! Valley `VecOTAFilter`: 4-stage TPT ladder with OTA-style soft saturation, LP/BP 2/4-pole
//! (Copyright (C) 2018 Dale Johnson, GPL-3.0-or-later). Lanes are processed as scalars; SSE
//! single-precision ops round the same way. The 1.1M-entry g/h tables of upstream are
//! evaluated on demand with the same formula.

/// `vecDriveSignal` / `tanhDriveSignal`: piecewise-quadratic soft clipper.
#[inline]
pub fn drive_signal(x: f32, drive: f32) -> f32 {
    let xd = x * drive;
    let mut out = xd;
    let mut a = xd * (-2.5 - xd) - 0.5625;
    a = (1.0 - a) - 1.0;
    let b = xd * (2.5 - xd) - 0.5625;
    if xd < -0.75 {
        out = a;
    }
    if xd < -1.25 {
        out = -1.0;
    }
    if xd > 0.75 {
        out = b;
    }
    if xd > 1.25 {
        out = 1.0;
    }
    out
}

const G_TABLE_SIZE: i32 = 1_100_000;

#[derive(Clone, Copy, Default)]
struct Stage {
    g: f32,
    z: f32,
}

impl Stage {
    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let v = (drive_signal(input, 1.0) - self.z) * self.g;
        let out = drive_signal(v + self.z, 1.0);
        self.z = out + v;
        out
    }
}

pub const LP2: i32 = 0;
pub const LP4: i32 = 1;
pub const BP2: i32 = 2;
pub const BP4: i32 = 3;

#[derive(Clone, Copy)]
pub struct OtaFilter {
    stages: [Stage; 4],
    k: f32,
    pitch: f32,
    g_big: f32,
    g2: f32,
    g3: f32,
    gamma: f32,
    inv_h: f32,
    mode: i32,
    p: [f32; 5],
    inv_tanh: f32,
    sample_rate: f32,
}

impl Default for OtaFilter {
    fn default() -> Self {
        let mut f = OtaFilter {
            stages: [Stage::default(); 4],
            k: 0.0,
            pitch: 0.0,
            g_big: 0.0,
            g2: 0.0,
            g3: 0.0,
            gamma: 0.0,
            inv_h: 1.0,
            mode: -1,
            p: [0.0; 5],
            inv_tanh: 1.0 / drive_signal(1.0, 1.0),
            sample_rate: 44100.0,
        };
        f.set_sample_rate(44100.0);
        f.mode = -1;
        f.set_mode(LP4);
        f
    }
}

impl OtaFilter {
    /// Entry `i` of `_kGTable` / `_kHTable` (`calcInternalGTable`).
    fn table(&self, i: i32) -> (f32, f32) {
        let t = 1.0 / self.sample_rate;
        let t_2 = t / 2.0;
        let f = 440.0 * (libm::pow(2.0, ((i as f32 - 500000.0) / 100000.0) as f64) as f32);
        let wd = (2.0 * core::f64::consts::PI * f as f64) as f32;
        let wa = (2.0 / t) * (libm::tan((wd * t_2) as f64) as f32);
        let g = wa * t_2;
        let h = 1.0 / (g + 1.0);
        (g, h)
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
        self.set_cutoff(self.pitch);
    }

    pub fn set_cutoff(&mut self, pitch: f32) {
        self.pitch = pitch.max(0.0).min(10.0);
        let cutoff = self.pitch * 100000.0;
        let ci = cutoff as i32;
        let frac = cutoff - ci as f32;
        let pos = ci.max(0).min(G_TABLE_SIZE);
        let (low_g, low_h) = if pos < G_TABLE_SIZE { self.table(pos) } else { (0.0, 0.0) };
        let (high_g, high_h) = if pos + 1 < G_TABLE_SIZE { self.table(pos + 1) } else { (0.0, 0.0) };
        let g = low_g + frac * (high_g - low_g);
        self.inv_h = low_h + frac * (high_h - low_h);
        self.g_big = g * self.inv_h;
        for s in self.stages.iter_mut() {
            s.g = self.g_big;
        }
        self.g2 = self.g_big * self.g_big;
        self.g3 = self.g2 * self.g_big;
        self.gamma = self.g3 * self.g_big;
    }

    pub fn set_q(&mut self, q: f32) {
        self.k = 0.4 * q.max(0.0).min(10.0);
    }

    pub fn set_mode(&mut self, mode: i32) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.p = [0.0; 5];
        match mode {
            LP2 => self.p[2] = 1.0,
            LP4 => self.p[4] = 1.0,
            BP2 => {
                self.p[1] = 2.0;
                self.p[2] = -2.0;
            }
            BP4 => {
                self.p[2] = 4.0;
                self.p[3] = -8.0;
                self.p[4] = 4.0;
            }
            _ => self.p[4] = 1.0,
        }
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let [s1, s2, s3, s4] = &mut self.stages;
        let mut sigma = self.g3 * s1.z;
        sigma += self.g2 * s2.z;
        sigma += self.g_big * s3.z;
        sigma = (sigma + s4.z) * self.inv_h;
        let mut u = input * 0.5;
        u -= (self.k * drive_signal(sigma, 1.0)) * self.inv_tanh;
        u /= 1.0 + self.k * self.gamma;
        let lp1 = s1.process(u);
        let lp2 = s2.process(lp1);
        let lp3 = s3.process(lp2);
        let lp4 = s4.process(lp3);
        let mut out = lp1 * self.p[1];
        out += lp2 * self.p[2];
        out += lp3 * self.p[3];
        out += lp4 * self.p[4];
        out
    }
}
