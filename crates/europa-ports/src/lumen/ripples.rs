// SPDX-License-Identifier: GPL-3.0-or-later
//! Lumen Ladder: port of VCV AudibleInstruments `Ripples` (GPL-3.0-or-later), Tyler Coy's
//! circuit model of the Mutable Instruments Ripples filter (Copyright (C) 2020 Tyler Coy).
//! Four OTA-integrator cells solved with RK2 at about 120 kHz (elliptic anti-alias filters
//! around the oversampling), resonance feedforward/feedback, 2- and 4-pole outputs and a
//! 4-pole VCA output. Polyphonic.

use crate::dsp::{rescale, Random};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const FREQ_KNOB_MIN: f32 = 20.0;
const FREQ_KNOB_MAX: f32 = 20000.0;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.lumen.ladder",
    name: "Lumen Ladder",
    family: "Lumen",
    description: "Analog-modelled 2/4-pole low-pass and band-pass with resonance, FM and a VCA output",
    tags: &["filter", "vcf", "polyphonic"],
    hp: 8,
    params: &[
        ParamSpec::knob("Resonance", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        // log2(20) .. log2(20000), default log2(20000)
        ParamSpec::knob("Frequency", 4.321_928, 14.287_712, 14.287_712).unit(" Hz", 2.0, 1.0, 0.0),
        ParamSpec::knob("Frequency modulation", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &["Resonance", "Frequency", "FM", "Audio", "Gain"],
    outputs: &["Band-pass 2-pole", "Low-pass 2-pole", "Low-pass 4-pole", "Low-pass 4-pole VCA"],
    lights: 0,
    origin: Origin { model: "Ripples", ..super::origin("") },
};

#[derive(Clone, Copy)]
struct Sos {
    b: [f32; 3],
    a: [f32; 2],
}

struct Cascade {
    rate: f32,
    factor: usize,
    sections: &'static [Sos],
}

/// `ripples::AAFilter` tables (elliptic, 20 kHz passband, 100 dB stopband), highest rate first.
static CASCADES: &[Cascade] = &[
    Cascade { rate: 768000.0, factor: 1, sections: &[
        Sos { b: [1.83197956e-02, 3.66063440e-02, 1.83197956e-02], a: [-1.60702602e+00, 6.80271956e-01] },
    ] },
    Cascade { rate: 705600.0, factor: 1, sections: &[
        Sos { b: [2.13438638e-02, 4.26550556e-02, 2.13438638e-02], a: [-1.57253460e+00, 6.57877382e-01] },
    ] },
    Cascade { rate: 384000.0, factor: 1, sections: &[
        Sos { b: [6.09620331e-02, 1.21896769e-01, 6.09620331e-02], a: [-1.22760212e+00, 4.71422957e-01] },
    ] },
    Cascade { rate: 352800.0, factor: 1, sections: &[
        Sos { b: [6.99874107e-02, 1.39948456e-01, 6.99874107e-02], a: [-1.16347041e+00, 4.43393682e-01] },
    ] },
    Cascade { rate: 192000.0, factor: 1, sections: &[
        Sos { b: [1.74603587e-01, 3.49188678e-01, 1.74603587e-01], a: [-5.65216145e-01, 2.63611998e-01] },
    ] },
    Cascade { rate: 176400.0, factor: 1, sections: &[
        Sos { b: [1.95938020e-01, 3.91858763e-01, 1.95938020e-01], a: [-4.62313019e-01, 2.46047822e-01] },
    ] },
    Cascade { rate: 96000.0, factor: 2, sections: &[
        Sos { b: [1.61637850e-04, 2.48564833e-04, 1.61637850e-04], a: [-1.55379599e+00, 6.19242969e-01] },
        Sos { b: [1.00000000e+00, -3.56106191e-03, 1.00000000e+00], a: [-1.52397985e+00, 7.01779035e-01] },
        Sos { b: [1.00000000e+00, -7.04269454e-01, 1.00000000e+00], a: [-1.49925562e+00, 8.20191196e-01] },
        Sos { b: [1.00000000e+00, -9.36222412e-01, 1.00000000e+00], a: [-1.51854586e+00, 9.39911675e-01] },
    ] },
    Cascade { rate: 88200.0, factor: 2, sections: &[
        Sos { b: [2.14361684e-04, 3.44618768e-04, 2.14361684e-04], a: [-1.51452462e+00, 5.91486912e-01] },
        Sos { b: [1.00000000e+00, 1.79381294e-01, 1.00000000e+00], a: [-1.47183116e+00, 6.80568376e-01] },
        Sos { b: [1.00000000e+00, -5.38705333e-01, 1.00000000e+00], a: [-1.43146550e+00, 8.07687680e-01] },
        Sos { b: [1.00000000e+00, -7.87002288e-01, 1.00000000e+00], a: [-1.44140131e+00, 9.35689662e-01] },
    ] },
    Cascade { rate: 48000.0, factor: 3, sections: &[
        Sos { b: [1.96007199e-04, 3.15285921e-04, 1.96007199e-04], a: [-1.49750952e+00, 5.79487424e-01] },
        Sos { b: [1.00000000e+00, 1.64502383e-01, 1.00000000e+00], a: [-1.43900370e+00, 6.63196513e-01] },
        Sos { b: [1.00000000e+00, -5.92180251e-01, 1.00000000e+00], a: [-1.36241892e+00, 7.75058824e-01] },
        Sos { b: [1.00000000e+00, -9.07488127e-01, 1.00000000e+00], a: [-1.30223398e+00, 8.69165582e-01] },
        Sos { b: [1.00000000e+00, -1.04177534e+00, 1.00000000e+00], a: [-1.26951947e+00, 9.34679234e-01] },
        Sos { b: [1.00000000e+00, -1.09276235e+00, 1.00000000e+00], a: [-1.26454687e+00, 9.80322986e-01] },
    ] },
    Cascade { rate: 44100.0, factor: 3, sections: &[
        Sos { b: [2.33467524e-04, 3.85146244e-04, 2.33467524e-04], a: [-1.46779940e+00, 5.59300587e-01] },
        Sos { b: [1.00000000e+00, 2.84344987e-01, 1.00000000e+00], a: [-1.39743012e+00, 6.47280334e-01] },
        Sos { b: [1.00000000e+00, -4.81735913e-01, 1.00000000e+00], a: [-1.30466696e+00, 7.63828718e-01] },
        Sos { b: [1.00000000e+00, -8.14458422e-01, 1.00000000e+00], a: [-1.22921466e+00, 8.60153843e-01] },
        Sos { b: [1.00000000e+00, -9.63424410e-01, 1.00000000e+00], a: [-1.18164620e+00, 9.24279595e-01] },
        Sos { b: [1.00000000e+00, -1.03102512e+00, 1.00000000e+00], a: [-1.15782377e+00, 9.63657309e-01] },
        Sos { b: [1.00000000e+00, -1.05757483e+00, 1.00000000e+00], a: [-1.15253824e+00, 9.89272846e-01] },
    ] },
    Cascade { rate: 24000.0, factor: 5, sections: &[
        Sos { b: [9.93374792e-04, 1.81504524e-03, 9.93374792e-04], a: [-1.28123502e+00, 4.43830055e-01] },
        Sos { b: [1.00000000e+00, 9.69736619e-01, 1.00000000e+00], a: [-1.14056361e+00, 5.73274737e-01] },
        Sos { b: [1.00000000e+00, 3.23593812e-01, 1.00000000e+00], a: [-9.84074266e-01, 7.48267989e-01] },
        Sos { b: [1.00000000e+00, 4.69137219e-02, 1.00000000e+00], a: [-9.17508757e-01, 9.16260523e-01] },
    ] },
    Cascade { rate: 22050.0, factor: 6, sections: &[
        Sos { b: [6.47358611e-04, 1.15520581e-03, 6.47358611e-04], a: [-1.35050917e+00, 4.84676642e-01] },
        Sos { b: [1.00000000e+00, 7.82770646e-01, 1.00000000e+00], a: [-1.24212580e+00, 6.01760550e-01] },
        Sos { b: [1.00000000e+00, 9.46030879e-02, 1.00000000e+00], a: [-1.12297856e+00, 7.63193697e-01] },
        Sos { b: [1.00000000e+00, -1.84341946e-01, 1.00000000e+00], a: [-1.08165394e+00, 9.20980215e-01] },
    ] },
    Cascade { rate: 12000.0, factor: 10, sections: &[
        Sos { b: [3.42306291e-03, 6.53522273e-03, 3.42306291e-03], a: [-1.13209947e+00, 3.65774415e-01] },
        Sos { b: [1.00000000e+00, 1.42136933e+00, 1.00000000e+00], a: [-9.55595652e-01, 5.55195466e-01] },
        Sos { b: [1.00000000e+00, 1.05842861e+00, 1.00000000e+00], a: [-8.35474882e-01, 8.34840828e-01] },
    ] },
    Cascade { rate: 11025.0, factor: 11, sections: &[
        Sos { b: [3.26702718e-03, 6.22983576e-03, 3.26702718e-03], a: [-1.14130758e+00, 3.70354990e-01] },
        Sos { b: [1.00000000e+00, 1.40863044e+00, 1.00000000e+00], a: [-9.69538649e-01, 5.57917370e-01] },
        Sos { b: [1.00000000e+00, 1.03994151e+00, 1.00000000e+00], a: [-8.54328717e-01, 8.35728285e-01] },
    ] },
    Cascade { rate: 8000.0, factor: 15, sections: &[
        Sos { b: [3.42306291e-03, 6.53522273e-03, 3.42306291e-03], a: [-1.13209947e+00, 3.65774415e-01] },
        Sos { b: [1.00000000e+00, 1.42136933e+00, 1.00000000e+00], a: [-9.55595652e-01, 5.55195466e-01] },
        Sos { b: [1.00000000e+00, 1.05842861e+00, 1.00000000e+00], a: [-8.35474882e-01, 8.34840828e-01] },
    ] },];

type F4 = [f32; 4];

#[inline]
fn f4(x: f32) -> F4 {
    [x; 4]
}

/// `SOSFilter<float_4, 7>`.
#[derive(Clone, Copy)]
struct SosFilter {
    n: usize,
    sections: [Sos; 7],
    x: [[F4; 3]; 8],
}

impl SosFilter {
    fn new() -> Self {
        SosFilter { n: 0, sections: [Sos { b: [0.0; 3], a: [0.0; 2] }; 7], x: [[[0.0; 4]; 3]; 8] }
    }
    fn init(&mut self, sections: &[Sos]) {
        self.n = sections.len();
        for n in 0..=self.n {
            self.x[n] = [[0.0; 4]; 3];
        }
        self.sections[..self.n].copy_from_slice(sections);
    }
    fn process(&mut self, mut input: F4) -> F4 {
        for n in 0..self.n {
            self.x[n][2] = self.x[n][1];
            self.x[n][1] = self.x[n][0];
            self.x[n][0] = input;
            let s = self.sections[n];
            let mut out = [0.0f32; 4];
            for k in 0..4 {
                out[k] += s.b[0] * self.x[n][0][k];
                out[k] += s.b[1] * self.x[n][1][k];
                out[k] += s.b[2] * self.x[n][2][k];
                out[k] -= s.a[0] * self.x[n + 1][0][k];
                out[k] -= s.a[1] * self.x[n + 1][1][k];
            }
            input = out;
        }
        let n = self.n;
        self.x[n][2] = self.x[n][1];
        self.x[n][1] = self.x[n][0];
        self.x[n][0] = input;
        input
    }
}

/// Rack `TRCFilter<float_4>` (its cutoff uses `(float)(2π) * f` per lane).
#[derive(Clone, Copy, Default)]
struct Rc4 {
    c: F4,
    x: F4,
    y: F4,
}

impl Rc4 {
    fn set_cutoff_freq(&mut self, f: F4) {
        let two_pi = (2.0 * core::f64::consts::PI) as f32;
        for k in 0..4 {
            self.c[k] = 2.0 / (two_pi * f[k]);
        }
    }
    fn process(&mut self, x: F4) {
        for k in 0..4 {
            let y = (x[k] + self.x[k] - self.y[k] * (1.0 - self.c[k])) / (1.0 + self.c[k]);
            self.x[k] = x[k];
            self.y[k] = y;
        }
    }
}

struct Consts {
    freq_knob_voltage: f32,
    filter_cell_rc: f32,
    filter_input_gain: f32,
    feedback_gain: f32,
    feedforward_gain: f32,
    lp2_gain: f32,
    lp4_gain: f32,
    vca_input_gain: f32,
    vt2: f32,
    zlim: f32,
    freq_amp_r: f32,
}

fn consts() -> Consts {
    let plus_6db = 20.0f32 * libm::log10(2.0f64) as f32;
    let freq_amp_gain = -33e-3f32 * plus_6db;
    let k_vt = 8.617333262145e-5f32 * (40.0f32 + 273.15f32);
    Consts {
        freq_knob_voltage: libm::log2(1000.0f64) as f32,
        filter_cell_rc: (1.0 / (2.0 * core::f64::consts::PI * 20000.0)) as f32,
        filter_input_gain: 33e3f32 / 100e3f32,
        feedback_gain: 1e3f32 / (22e3f32 + 1e3f32),
        feedforward_gain: 1e3f32 / (300e3f32 + 1e3f32),
        lp2_gain: -100e3f32 / 39e3f32,
        lp4_gain: -100e3f32 / 33e3f32,
        vca_input_gain: 1e3f32 / (100e3f32 + 1e3f32),
        vt2: 2.0 * k_vt,
        zlim: 2.0 * libm::sqrtf(3.0),
        freq_amp_r: -freq_amp_gain * 100e3f32,
    }
}

/// LM13700 OTA as a VCA (Padé tanh).
#[inline]
fn ota_vca(k: &Consts, vp: f32, vn: f32, i_abc: f32) -> f32 {
    let vi = vp - vn;
    let z = (vi / k.vt2).max(-k.zlim).min(k.zlim);
    let z2 = z * z;
    let q = 12.0 + z2;
    let p = 12.0 * z * q / (36.0 * z2 + q * q);
    i_abc * p
}

fn v_to_i(rfb: f32, vc: f32, rc: f32, vp: f32, rp: f32) -> f32 {
    let vnom = -(vc * rfb / rc + vp * rfb / rp);
    let vout = vnom.max(-10.0);
    let nrc = rp * rfb;
    let nrp = rc * rfb;
    let nrfb = rc * rp;
    let vneg = (vc * nrc + vp * nrp + vout * nrfb) / (nrc + nrp + nrfb);
    let iout = (vneg - vout) / rfb;
    iout.max(0.0)
}

pub struct Frame {
    pub res_knob: f32,
    pub freq_knob: f32,
    pub fm_knob: f32,
    pub res_cv: f32,
    pub freq_cv: f32,
    pub fm_cv: f32,
    pub input: f32,
    pub gain_cv: f32,
    pub gain_cv_present: bool,
}

/// `ripples::RipplesEngine`.
pub struct Engine {
    k: Consts,
    sample_time: f32,
    cell: F4,
    up: SosFilter,
    down: SosFilter,
    factor: usize,
    rc: Rc4,
    vca_hpf: crate::dsp::RcFilter,
}

impl Engine {
    pub fn new() -> Self {
        let mut e = Engine {
            k: consts(),
            sample_time: 1.0,
            cell: [0.0; 4],
            up: SosFilter::new(),
            down: SosFilter::new(),
            factor: 1,
            rc: Rc4::default(),
            vca_hpf: crate::dsp::RcFilter::default(),
        };
        e.set_sample_rate(1.0);
        e
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_time = 1.0 / sr;
        self.cell = [0.0; 4];
        let c = CASCADES.iter().find(|c| c.rate <= sr).unwrap_or(CASCADES.last().unwrap());
        self.up.init(c.sections);
        self.down.init(c.sections);
        self.factor = c.factor;
        let os = sr * self.factor as f32;
        let pi2 = 2.0 * core::f64::consts::PI;
        let freq_cut = (1.0 / (pi2 * self.k.freq_amp_r as f64 * 560e-12f32 as f64)) as f32;
        let res_cut = (1.0 / (pi2 * 47e3f32 as f64 * 560e-12f32 as f64)) as f32;
        let gain_cut = res_cut;
        let ff_cut = (1.0 / (pi2 * (300e3f32 + 1e3f32) as f64 * 220e-9f32 as f64)) as f32;
        self.rc.set_cutoff_freq([ff_cut / os, freq_cut / os, res_cut / os, gain_cut / os]);
        let vca_cut = (1.0 / (pi2 * (100e3f32 + 1e3f32) as f64 * 4.7e-6f32 as f64)) as f32;
        self.vca_hpf.set_cutoff_freq(vca_cut / os);
    }

    fn rk_f(&self, vout: F4, input0: f32, feedforward: f32, i_reso: f32, rad_per_s: f32) -> F4 {
        let k = &self.k;
        let mut vin = [vout[3], vout[0], vout[1], vout[2]];
        let vp = feedforward * k.feedforward_gain;
        let vn = vout[3] * k.feedback_gain;
        let res = 33e3f32 * ota_vca(k, vp, vn, i_reso);
        vin[0] = input0 * k.filter_input_gain + res;
        let mut d = [0.0f32; 4];
        for i in 0..4 {
            let vsum = vin[i] + vout[i];
            d[i] = rad_per_s * vsum;
            d[i] *= 1.0 + vsum * 0.01;
        }
        d
    }

    fn core(&mut self, inputs: F4, dt: f32) -> F4 {
        self.rc.process(inputs);
        let control = self.rc.y;
        let v_oct = control[1];
        let i_reso = control[2];
        let i_vca = control[3];
        let feedforward = self.rc.x[0] - self.rc.y[0];
        let rad_per_s = -(libm::exp2(v_oct as f64) as f32) / self.k.filter_cell_rc;

        let y = self.cell;
        let k1 = self.rk_f(y, inputs[0], feedforward, i_reso, rad_per_s);
        let mut y2 = [0.0f32; 4];
        for i in 0..4 {
            y2[i] = y[i] + k1[i] * dt / 2.0;
        }
        let k2 = self.rk_f(y2, inputs[0], feedforward, i_reso, rad_per_s);
        for i in 0..4 {
            self.cell[i] = (y[i] + dt * k2[i]).min(10.6).max(-10.6);
        }

        let lp1 = self.cell[0];
        let mut lp2 = self.cell[1];
        let mut lp4 = self.cell[3];
        let bp2 = (lp1 + lp2) * self.k.lp2_gain;
        self.vca_hpf.process(lp4);
        let mut lp4vca = self.vca_hpf.highpass();
        lp4vca = -100e3f32 * ota_vca(&self.k, 0.0, lp4vca * self.k.vca_input_gain, i_vca);
        lp2 *= self.k.lp2_gain;
        lp4 *= self.k.lp4_gain;
        [bp2, lp2, lp4, lp4vca]
    }

    /// Returns (bp2, lp2, lp4, lp4vca).
    pub fn process(&mut self, f: &Frame, rng: &mut Random) -> F4 {
        let mut v_oct = 0.0f32;
        v_oct += (f.freq_knob - 1.0) * self.k.freq_knob_voltage;
        v_oct += f.freq_cv;
        v_oct += f.fm_cv * f.fm_knob;
        v_oct = v_oct.min(0.0);

        let i_reso = v_to_i(47e3, f.res_cv, 22e3, f.res_knob * 12.0, 62e3);
        let (gain_cv, gain_r) = if f.gain_cv_present { (f.gain_cv, 27e3f32) } else { (12.0, 27e3f32 + 15e3f32) };
        let i_vca = v_to_i(47e3, gain_cv, gain_r, 0.0, 1e12);

        let factor = self.factor;
        let timestep = self.sample_time / factor as f32;
        let input = (f.input as f64 + 1e-6 * (rng.uniform() - 0.5) as f64) as f32;
        let mut inputs = [input, v_oct, i_reso, i_vca];
        for x in inputs.iter_mut() {
            *x *= factor as f32;
        }
        let mut outputs = [0.0f32; 4];
        for i in 0..factor {
            inputs = self.up.process(if i == 0 { inputs } else { f4(0.0) });
            outputs = self.core(inputs, timestep);
            outputs = self.down.process(outputs);
        }
        outputs
    }
}

impl Default for Engine {
    fn default() -> Self {
        Engine::new()
    }
}

pub struct Ripples {
    engines: alloc::vec::Vec<Engine>,
    rng: Random,
    sample_rate: f32,
}

impl Default for Ripples {
    fn default() -> Self {
        Ripples { engines: (0..16).map(|_| Engine::new()).collect(), rng: Random::default(), sample_rate: 1.0 }
    }
}

impl RackModule for Ripples {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(3, 0), (3, 1), (3, 2), (3, 3)]
    }
    fn on_sample_rate_change(&mut self, sr: f32) {
        self.sample_rate = sr;
        for e in self.engines.iter_mut() {
            e.set_sample_rate(sr);
        }
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        let sr = self.sample_rate;
        self.on_sample_rate_change(sr);
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let channels = io.inputs[3].channels().max(1);
        let lo = libm::log2f(FREQ_KNOB_MIN);
        let hi = libm::log2f(FREQ_KNOB_MAX);
        let mut f = Frame {
            res_knob: io.params[0],
            freq_knob: rescale(io.params[1], lo, hi, 0.0, 1.0),
            fm_knob: io.params[2],
            res_cv: 0.0,
            freq_cv: 0.0,
            fm_cv: 0.0,
            input: 0.0,
            gain_cv: 0.0,
            gain_cv_present: io.inputs[4].is_connected(),
        };
        for c in 0..channels {
            f.res_cv = io.inputs[0].poly_voltage(c);
            f.freq_cv = io.inputs[1].poly_voltage(c);
            f.fm_cv = io.inputs[2].poly_voltage(c);
            f.input = io.inputs[3].voltages[c];
            f.gain_cv = io.inputs[4].poly_voltage(c);
            let o = self.engines[c].process(&f, &mut self.rng);
            for k in 0..4 {
                io.outputs[k].voltages[c] = o[k];
            }
        }
        for k in 0..4 {
            io.outputs[k].set_channels(channels);
        }
    }
}
