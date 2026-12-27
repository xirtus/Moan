// SPDX-License-Identifier: GPL-3.0-only
//! ADSR / AHDSR Envelope with CLASSIC exponential and CURVE power-curved models.
//! Rust port of `Env` from `Engine.h` / `Engine.cpp`.

const STEAL_FADE_SEC: f64 = 0.004;

#[inline]
fn env_curve_exp(c: f64) -> f64 {
    if c == 0.5 {
        1.0
    } else {
        2.0_f64.powf((c - 0.5).abs() * 100.0 / 12.0)
    }
}

#[inline]
fn env_rise(x: f64, c: f64, p: f64) -> f64 {
    if p == 1.0 {
        x
    } else if c <= 0.5 {
        x.powf(p)
    } else {
        1.0 - (1.0 - x).powf(p)
    }
}

#[inline]
fn env_fall(x: f64, c: f64, p: f64) -> f64 {
    if p == 1.0 {
        1.0 - x
    } else if c >= 0.5 {
        (1.0 - x).powf(p)
    } else {
        1.0 - x.powf(p)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Env {
    pub state: i32,
    pub level: f64,
    pub s: f64,
    pub ca: f64,
    pub cd: f64,
    pub cr: f64,
    pub cs: f64,
    a_prev: f64,
    d_prev: f64,
    r_prev: f64,
    sr_prev: f64,
    model: i32,
    x: f64,
    from: f64,
    ca_soft: f64,
    ia_soft: f64,
    ia: f64,
    ih: f64,
    id: f64,
    ir: f64,
    hold: f64,
    ac: f64,
    dc: f64,
    rc: f64,
    pa: f64,
    pd: f64,
    pr: f64,
}

impl Default for Env {
    fn default() -> Self {
        Self {
            state: 0,
            level: 0.0,
            s: 0.8,
            ca: 0.01,
            cd: 0.001,
            cr: 0.001,
            cs: 0.12,
            a_prev: -1.0,
            d_prev: -1.0,
            r_prev: -1.0,
            sr_prev: -1.0,
            model: 0,
            x: 0.0,
            from: 0.0,
            ca_soft: 0.0,
            ia_soft: 0.0,
            ia: 1.0,
            ih: 1.0,
            id: 1.0,
            ir: 1.0,
            hold: 0.0,
            ac: -1.0,
            dc: -1.0,
            rc: -1.0,
            pa: 1.0,
            pd: 1.0,
            pr: 1.0,
        }
    }
}

impl Env {
    pub fn set(&mut self, a: f64, d: f64, sus: f64, r: f64, sr: f64) {
        self.s = sus;
        if a != self.a_prev || d != self.d_prev || r != self.r_prev || sr != self.sr_prev {
            self.a_prev = a;
            self.d_prev = d;
            self.r_prev = r;
            self.sr_prev = sr;
            self.ca = 1.0 - (-1.0 / (a.max(0.0008) * sr)).exp();
            self.cs = 1.0 - (-9.210340371976184 / (STEAL_FADE_SEC * sr)).exp();
            self.cd = 1.0 - (-1.0 / ((d / 4.5).max(0.002) * sr)).exp();
            self.cr = 1.0 - (-1.0 / ((r / 4.5).max(0.002) * sr)).exp();
        }
    }

    pub fn set_model(
        &mut self,
        model: i32,
        a: f64,
        d: f64,
        r: f64,
        hold: f64,
        ac: f64,
        dc: f64,
        rc: f64,
        sr: f64,
    ) {
        self.model = model;
        if model == 0 {
            return;
        }
        self.ia = 1.0 / (a * sr).max(1.0);
        self.id = 1.0 / (d * sr).max(1.0);
        self.ir = 1.0 / (r * sr).max(1.0);
        self.hold = hold;
        self.ih = 1.0 / (hold * sr).max(1.0);
        if ac != self.ac {
            self.ac = ac;
            self.pa = env_curve_exp(ac);
        }
        if dc != self.dc {
            self.dc = dc;
            self.pd = env_curve_exp(dc);
        }
        if rc != self.rc {
            self.rc = rc;
            self.pr = env_curve_exp(rc);
        }
    }

    #[inline]
    pub fn trigger(&mut self) {
        self.state = 1;
        self.x = 0.0;
        self.from = self.level;
        self.ca_soft = 0.0;
        self.ia_soft = 0.0;
    }

    pub fn soft_attack(&mut self, sec: f64) {
        if self.state != 1 {
            return;
        }
        let sr = if self.sr_prev > 0.0 { self.sr_prev } else { 48000.0 };
        self.ca_soft = self.ca.min(1.0 - (-1.0 / (sec * sr)).exp());
        self.ia_soft = self.ia.min(1.0 / (sec * sr).max(1.0));
    }

    #[inline]
    pub fn release(&mut self) {
        if self.state != 0 {
            self.state = 4;
            self.x = 0.0;
            self.from = self.level;
        }
    }

    #[inline]
    pub fn kill(&mut self) {
        self.state = 0;
        self.level = 0.0;
    }

    fn process_curve(&mut self) -> f64 {
        match self.state {
            1 => {
                self.x += if self.ia_soft > 0.0 { self.ia_soft } else { self.ia };
                if self.x >= 1.0 {
                    self.level = 1.0;
                    self.x = 0.0;
                    self.ia_soft = 0.0;
                    self.state = if self.hold > 0.0 { 6 } else { 2 };
                } else {
                    self.level = self.from + (1.0 - self.from) * env_rise(self.x, self.ac, self.pa);
                }
            }
            6 => {
                self.x += self.ih;
                self.level = 1.0;
                if self.x >= 1.0 {
                    self.x = 0.0;
                    self.state = 2;
                }
            }
            2 => {
                self.x += self.id;
                if self.x >= 1.0 {
                    self.level = self.s;
                    self.state = 3;
                } else {
                    self.level = self.s + (1.0 - self.s) * env_fall(self.x, self.dc, self.pd);
                }
            }
            3 => {
                self.level = self.s;
            }
            4 => {
                self.x += self.ir;
                if self.x >= 1.0 {
                    self.level = 0.0;
                    self.state = 0;
                } else {
                    self.level = self.from * env_fall(self.x, self.rc, self.pr);
                }
            }
            5 => {
                self.level -= self.level * self.cs;
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.state = 0;
                }
            }
            _ => {}
        }
        self.level
    }

    #[inline]
    pub fn process(&mut self) -> f64 {
        if self.model != 0 {
            return self.process_curve();
        }
        match self.state {
            1 => {
                let c = if self.ca_soft > 0.0 { self.ca_soft } else { self.ca };
                self.level += (1.45 - self.level) * c;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.ca_soft = 0.0;
                    self.state = 2;
                }
            }
            2 => {
                self.level += (self.s - self.level) * self.cd;
                if self.level - self.s < 0.0005 {
                    self.state = 3;
                }
            }
            3 => {
                self.level = self.s;
            }
            4 => {
                self.level -= self.level * self.cr;
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.state = 0;
                }
            }
            5 => {
                self.level -= self.level * self.cs;
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.state = 0;
                }
            }
            _ => {}
        }
        self.level
    }

    #[inline]
    pub fn process_block(&mut self, n: usize) -> f64 {
        if self.state == 0 {
            return self.level;
        }
        if self.state == 3 {
            self.level = self.s;
            return self.level;
        }
        for _ in 0..n {
            self.process();
        }
        self.level
    }
}
