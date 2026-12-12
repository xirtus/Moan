// SPDX-License-Identifier: GPL-3.0-or-later
//! Output stage: DC blocker, gain and the resonant 4-pole low-pass from Dexed `PluginFx.cpp`
//! (Copyright 2013-2018 Pascal Gauthier; filter by Filatov Vadim, from OB-Xd; GPL-3).

const PI: f32 = core::f32::consts::PI;
const DC: f32 = 1e-18;

#[inline]
fn tptpc(state: &mut f32, inp: f32, cutoff: f32) -> f32 {
    let v = (inp as f64 - *state as f64) * cutoff as f64 / (1.0 + cutoff as f64);
    let res = v + *state as f64;
    *state = (res + v) as f32;
    res as f32
}

#[inline]
fn tptlpupw(state: &mut f32, inp: f32, cutoff: f32, sr_inv: f32) -> f32 {
    let cutoff = (cutoff * sr_inv) * PI;
    tptpc(state, inp, cutoff)
}

fn logsc(param: f32, min: f32, max: f32) -> f32 {
    let rolloff = 19.0f32;
    ((libm::expf(param * libm::logf(rolloff + 1.0)) - 1.0) / rolloff) * (max - min) + min
}

#[derive(Clone, Debug)]
pub struct OutputFx {
    pub ui_cutoff: f32,
    pub ui_reso: f32,
    pub ui_gain: f32,
    s1: f32,
    s2: f32,
    s3: f32,
    s4: f32,
    c: f32,
    d: f32,
    r24: f32,
    sr_inv: f32,
    rcor24: f32,
    rcor24_inv: f32,
    bright: f32,
    p_cutoff: f32,
    p_reso: f32,
    r_cutoff: f32,
    r_reso: f32,
    s_cutoff: f32,
    s_reso: f32,
    smooth: f32,
    bypassed: bool,
    dc_r: f32,
    dc_id: f32,
    dc_od: f32,
}

impl OutputFx {
    pub fn new(sr: f32) -> Self {
        let mut f = OutputFx {
            ui_cutoff: 1.0,
            ui_reso: 0.0,
            ui_gain: 1.0,
            s1: 0.0,
            s2: 0.0,
            s3: 0.0,
            s4: 0.0,
            c: 0.0,
            d: 0.0,
            r24: 0.0,
            sr_inv: 0.0,
            rcor24: 0.0,
            rcor24_inv: 0.0,
            bright: 0.0,
            p_cutoff: -1.0,
            p_reso: -1.0,
            r_cutoff: 0.0,
            r_reso: 0.0,
            s_cutoff: 0.0,
            s_reso: 0.0,
            smooth: 0.0,
            bypassed: true,
            dc_r: 0.0,
            dc_id: 0.0,
            dc_od: 0.0,
        };
        f.init(sr);
        f
    }

    pub fn init(&mut self, sr: f32) {
        let (c, r, g) = (self.ui_cutoff, self.ui_reso, self.ui_gain);
        *self = OutputFx { ui_cutoff: c, ui_reso: r, ui_gain: g, ..self.clone() };
        self.s1 = 0.0;
        self.s2 = 0.0;
        self.s3 = 0.0;
        self.s4 = 0.0;
        self.c = 0.0;
        self.d = 0.0;
        self.r24 = 0.0;
        self.sr_inv = 1.0 / sr;
        let rcrate = libm::sqrtf(44000.0 / sr);
        self.rcor24 = (970.0 / 44000.0) * rcrate;
        self.rcor24_inv = 1.0 / self.rcor24;
        self.bright = libm::tanf((sr * 0.5 - 10.0) * PI * self.sr_inv);
        self.p_cutoff = -1.0;
        self.p_reso = -1.0;
        self.smooth = libm::expf(-1.0 / (0.01 * sr));
        self.s_cutoff = libm::tanf(19000.0 * self.sr_inv * PI);
        self.s_reso = 0.0;
        self.bypassed = true;
        self.dc_r = 1.0 - (126.0 / sr);
        self.dc_id = 0.0;
        self.dc_od = 0.0;
    }

    #[inline]
    fn nr24(&self, sample: f32, g: f32, lpc: f32) -> f32 {
        let ml = 1.0 / (1.0 + g);
        let s = (lpc * (lpc * (lpc * self.s1 + self.s2) + self.s3) + self.s4) * ml;
        let gg = lpc * lpc * lpc * lpc;
        let y = (sample - self.r24 * s) / (1.0 + self.r24 * gg);
        y + 1e-8
    }

    pub fn process(&mut self, work: &mut [f32]) {
        if work.is_empty() {
            return;
        }
        // very basic DC filter
        let mut t_fd = work[0];
        work[0] = work[0] - self.dc_id + self.dc_r * self.dc_od;
        self.dc_id = t_fd;
        for i in 1..work.len() {
            t_fd = work[i];
            work[i] = work[i] - self.dc_id + self.dc_r * work[i - 1];
            self.dc_id = t_fd;
        }
        self.dc_od = work[work.len() - 1];

        if self.ui_gain != 1.0 {
            for w in work.iter_mut() {
                *w *= self.ui_gain;
            }
        }

        if self.ui_cutoff != self.p_cutoff || self.ui_reso != self.p_reso {
            self.r_reso = 0.991 - logsc(1.0 - self.ui_reso, 0.0, 0.991);
            let cutoff_norm = logsc(self.ui_cutoff, 60.0, 19000.0);
            self.r_cutoff = libm::tanf(cutoff_norm * self.sr_inv * PI);
            self.p_cutoff = self.ui_cutoff;
            self.p_reso = self.ui_reso;
        }

        let want_bypass = self.ui_cutoff >= 1.0;
        if want_bypass && self.bypassed {
            return;
        }
        let n = work.len() as f32;
        let mut fade = 1.0f32;
        let mut fade_step = 0.0f32;
        if self.bypassed {
            self.bypassed = false;
            fade = 0.0;
            fade_step = 1.0 / n;
        } else if want_bypass && libm::fabsf(self.s_cutoff - self.r_cutoff) < 0.01 * self.r_cutoff {
            fade_step = -1.0 / n;
            self.bypassed = true;
        }

        for w in work.iter_mut() {
            self.s_cutoff = self.r_cutoff + self.smooth * (self.s_cutoff - self.r_cutoff);
            self.s_reso = self.r_reso + self.smooth * (self.s_reso - self.r_reso);
            self.r24 = 3.5 * self.s_reso;
            let g = self.s_cutoff;
            let lpc = g / (1.0 + g);
            let dry = *w;
            let mut s = dry;
            s -= 0.45 * tptlpupw(&mut self.c, s, 15.0, self.sr_inv);
            s = tptpc(&mut self.d, s, self.bright);
            let y0 = self.nr24(s, g, lpc);
            let v = (y0 as f64 - self.s1 as f64) * lpc as f64;
            let res = v + self.s1 as f64;
            self.s1 = (res + v) as f32;
            self.s1 = libm::atanf(self.s1 * self.rcor24) * self.rcor24_inv;
            let y1 = res as f32;
            let y2 = tptpc(&mut self.s2, y1, g);
            let y3 = tptpc(&mut self.s3, y2, g);
            let y4 = tptpc(&mut self.s4, y3, g);
            let out = y4 * (1.0 + self.r24 * 0.45) + DC * 0.0;
            *w = out * fade + dry * (1.0 - fade);
            fade += fade_step;
        }
    }
}
