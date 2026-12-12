// SPDX-License-Identifier: GPL-3.0-or-later
//! Flanger. Port of sst-effects `Flanger.h` (Copyright 2018-2026 the Surge Synth Team,
//! GPL-3.0-or-later) as wired by Surge's `FlangerEffect.cpp/.h`.
//!
//! Parameter groups:
//! - Modulation (1): `mode`, `wave`, `rate` (temposyncable), `depth`
//! - Combs (9): `voices`, `voice_basepitch`, `voice_spacing`
//! - Feedback (17): `feedback`, `damping`
//! - Output (23): `width`, `mix`
//!
//! Slot 11 is unused. Defaults come from the sst metadata.
use crate::local_bb::lag::SurgeLag;
use crate::local_bb::lipol::{Lipol, LipolSse};
use crate::local_bb::ops::*;
use crate::local_bb::params::*;
use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI;
use symp_riptide_core::consts::{BLOCK_SIZE, N_FX_PARAMS};
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Surge `group_label` / `group_label_ypos`.
pub const GROUP_LABELS: [(&str, i32); 4] = [
    ("Modulation", 1),
    ("Combs", 9),
    ("Feedback", 17),
    ("Output", 23),
];

pub const FL_MODE: usize = 0;
pub const FL_WAVE: usize = 1;
pub const FL_RATE: usize = 2;
pub const FL_DEPTH: usize = 3;
pub const FL_VOICES: usize = 4;
pub const FL_VOICE_BASEPITCH: usize = 5;
pub const FL_VOICE_SPACING: usize = 6;
pub const FL_FEEDBACK: usize = 7;
pub const FL_DAMPING: usize = 8;
pub const FL_WIDTH: usize = 9;
pub const FL_MIX: usize = 10;
const NUM_PARAMS: usize = 11;

pub const FLM_CLASSIC: i32 = 0;
pub const FLM_DOPPLER: i32 = 1;
pub const FLM_ARP_MIX: i32 = 2;
pub const FLM_ARP_SOLO: i32 = 3;
pub const FLW_SINE: i32 = 0;
pub const FLW_TRI: i32 = 1;
pub const FLW_SAW: i32 = 2;
pub const FLW_SNG: i32 = 3;
pub const FLW_SNH: i32 = 4;
pub const FLW_SQUARE: i32 = 5;

const MIDI_0_FREQ: f64 = 8.17579891564371;
const COMBS: usize = 4;
const DELAY_SIZE: i32 = 32768;
const DELAY_SIZE_MASK: i32 = DELAY_SIZE - 1;
const LFO_TABLE_SIZE: usize = 8192;
const LFO_TABLE_MASK: i32 = LFO_TABLE_SIZE as i32 - 1;

pub const PMD: [Pmd; NUM_PARAMS] = [
    Pmd::int("Mode", 0.0, 3.0, 0.0),
    Pmd::int("Waveform", 0.0, 5.0, 0.0),
    Pmd::float("Rate", -7.0, 9.0, -2.0),
    Pmd::float("Depth", 0.0, 1.0, 1.0),
    Pmd::float("Count", 1.0, 4.0, 4.0),
    Pmd::float("Base Pitch", 0.0, 127.0, 60.0),
    Pmd::float("Spacing", 0.0, 12.0, 0.0),
    Pmd::float("Feedback", 0.0, 1.0, 0.0),
    Pmd::float("HF Damping", 0.0, 1.0, 0.1),
    Pmd::float("Width", -24.0, 24.0, 0.0),
    Pmd::float("Mix", -1.0, 1.0, 0.8),
];

struct InterpDelay {
    line: Vec<f32>,
    k: i32,
}
impl InterpDelay {
    fn reset(&mut self) {
        self.line.iter_mut().for_each(|x| *x = 0.0);
        self.k = 0;
    }
    #[inline]
    fn value(&self, delay_by: f32) -> f32 {
        let itap = cvt_trunc(delay_by.min((DELAY_SIZE - 2) as f32));
        let fractap = delay_by - itap as f32;
        let k0 = (self.k + DELAY_SIZE - itap - 1) & DELAY_SIZE_MASK;
        let k1 = (self.k + DELAY_SIZE - itap) & DELAY_SIZE_MASK;
        // line[k0] * fractap is a float product; the second term is double (1.0 - fractap)
        ((self.line[k0 as usize] * fractap) as f64
            + self.line[k1 as usize] as f64 * (1.0 - fractap as f64)) as f32
    }
    #[inline]
    fn push(&mut self, nv: f32) {
        self.k = (self.k + 1) & DELAY_SIZE_MASK;
        self.line[self.k as usize] = nv;
    }
}

pub struct FlangerEffect {
    ringout_value: i32,
    idels: [InterpDelay; 2],
    lfophase: [[f32; COMBS]; 2],
    longphase: [f32; 2],
    lpa_l: f32,
    lpa_r: f32,
    lfoval: [[Lipol<true>; COMBS]; 2],
    delaybase: [[Lipol<true>; COMBS]; 2],
    depth: Lipol<true>,
    mix: Lipol<true>,
    voices: Lipol<true>,
    feedback: Lipol<true>,
    fb_hf_damping: Lipol<true>,
    vzeropitch: SurgeLag<f32, true>,
    lfosandhtarget: [[f32; COMBS]; 2],
    vweights: [[f32; COMBS]; 2],
    width_s: LipolSse<BLOCK_SIZE, false>,
    have_processed: bool,
    sin_lfo_table: Vec<f32>,
    ringout: i32,
    needs_init: bool,
}

impl FlangerEffect {
    pub fn new(_s: &Storage) -> Self {
        let mk = || InterpDelay {
            line: vec![0.0; DELAY_SIZE as usize],
            k: 0,
        };
        FlangerEffect {
            ringout_value: -1,
            idels: [mk(), mk()],
            lfophase: [[0.0; COMBS]; 2],
            longphase: [0.0; 2],
            lpa_l: 0.0,
            lpa_r: 0.0,
            lfoval: [[Lipol::new(BLOCK_SIZE); COMBS]; 2],
            delaybase: [[Lipol::new(BLOCK_SIZE); COMBS]; 2],
            depth: Lipol::new(BLOCK_SIZE),
            mix: Lipol::new(BLOCK_SIZE),
            voices: Lipol::new(BLOCK_SIZE),
            feedback: Lipol::new(BLOCK_SIZE),
            fb_hf_damping: Lipol::new(BLOCK_SIZE),
            vzeropitch: SurgeLag::new(),
            lfosandhtarget: [[0.0; COMBS]; 2],
            vweights: [[0.0; COMBS]; 2],
            width_s: LipolSse::new(),
            have_processed: false,
            sin_lfo_table: vec![0.0; LFO_TABLE_SIZE],
            ringout: 10000000,
            needs_init: false,
        }
    }

    fn initialize(&mut self) {
        for c in 0..2 {
            for i in 0..COMBS {
                self.lfophase[c][i] = (1.0 * (i as f64 + 0.5 * c as f64) / COMBS as f64) as f32;
                self.lfosandhtarget[c][i] = 0.0;
            }
        }
        self.longphase = [0.0, 0.5];
        self.idels[0].reset();
        self.idels[1].reset();
        self.lpa_l = 0.0;
        self.lpa_r = 0.0;
        for i in 0..LFO_TABLE_SIZE {
            self.sin_lfo_table[i] = (2.0 * PI * i as f64 / LFO_TABLE_SIZE as f64).sin() as f32;
        }
        self.have_processed = false;
        self.needs_init = false;
    }

    fn process_block(&mut self, s: &Storage, v: &Vals, data_l: &mut Block, data_r: &mut Block) {
        if !self.have_processed {
            let v0 = v.f(FL_VOICE_BASEPITCH);
            if v0 > 0.0 {
                self.have_processed = true;
            }
            self.vzeropitch.start_value(v0);
        }
        let sr = s.samplerate as f64;
        let rate = s.envelope_rate_linear(-v.f(FL_RATE).clamp(-8.0, 10.0)) * v.tsr(s, FL_RATE);
        for c in 0..2 {
            self.longphase[c] += rate;
            if self.longphase[c] >= COMBS as f32 {
                self.longphase[c] -= COMBS as f32;
            }
        }
        let oneover_freq0 = (1.0f32 as f64 / MIDI_0_FREQ) as f32;
        let mode = v.i(FL_MODE);
        let mwave = v.i(FL_WAVE);
        let depth_val = v.f(FL_DEPTH).clamp(0.0, 2.0);
        let mut v0 = v.f(FL_VOICE_BASEPITCH);
        self.vzeropitch.new_value(v0);
        self.vzeropitch.process();
        v0 = self.vzeropitch.v;
        let mut average_delay_base = 0.0f32;
        let combspace = v.f(FL_VOICE_SPACING);
        for c in 0..2 {
            for i in 0..COMBS {
                let mut lforeset = false;
                self.lfophase[c][i] += rate;
                if self.lfophase[c][i] > 1.0 {
                    lforeset = true;
                    self.lfophase[c][i] -= 1.0;
                }
                let mut thisphase = self.lfophase[c][i];
                if mode == FLM_ARP_MIX || mode == FLM_ARP_SOLO {
                    thisphase = self.longphase[c] - cvt_trunc(self.longphase[c]) as f32;
                }
                match mwave {
                    FLW_SINE => {
                        let ps = thisphase * LFO_TABLE_SIZE as f32;
                        let psi = cvt_trunc(ps);
                        let psf = ps - psi as f32;
                        let psn = (psi + 1) & LFO_TABLE_MASK;
                        // psi can be 8192 when the phase is exactly 1 (upstream then reads the
                        // zeroed saw table that follows; sin(2 pi) is 0 either way).
                        let a = self.sin_lfo_table[(psi & LFO_TABLE_MASK) as usize];
                        let lfoout = (a as f64 * (1.0 - psf as f64)
                            + (psf * self.sin_lfo_table[psn as usize]) as f64)
                            as f32;
                        self.lfoval[c][i].new_value(lfoout);
                    }
                    FLW_TRI => {
                        let lfoout = 2.0 * (2.0 * thisphase - 1.0).abs() - 1.0;
                        self.lfoval[c][i].new_value(lfoout);
                    }
                    FLW_SAW => {
                        let cut_at = 0.98f32;
                        let lfoout = if thisphase < cut_at {
                            let usephase = thisphase / cut_at;
                            usephase * 2.0 - 1.0
                        } else {
                            let usephase =
                                ((thisphase - cut_at) as f64 / (1.0 - cut_at as f64)) as f32;
                            ((1.0 - usephase as f64) * 2.0 - 1.0) as f32
                        };
                        self.lfoval[c][i].new_value(lfoout);
                    }
                    FLW_SQUARE => {
                        let cut_offset = 0.02f32;
                        let m = 2.0 / cut_offset;
                        let c2 = cut_offset / 2.0;
                        let tp = thisphase as f64;
                        let lfoout = if thisphase < 0.5 - c2 {
                            1.0
                        } else if tp >= 0.5 + c2 as f64 && thisphase <= 1.0 - cut_offset {
                            -1.0
                        } else if tp > 0.5 - c2 as f64 && tp < 0.5 + c2 as f64 {
                            -m * thisphase + m / 2.0
                        } else {
                            (m * thisphase) - (2.0 * m) + m + 1.0
                        };
                        self.lfoval[c][i].new_value(lfoout);
                    }
                    FLW_SNG | FLW_SNH => {
                        if lforeset {
                            // `rand01() - 1` (range -1..0) as upstream.
                            self.lfosandhtarget[c][i] = s.rand_01() - 1.0;
                        }
                        if mwave == FLW_SNG {
                            let cv = self.lfoval[c][i].v;
                            let diff = (self.lfosandhtarget[c][i] - cv) * rate * 2.0;
                            self.lfoval[c][i].new_value(cv + diff);
                        } else {
                            self.lfoval[c][i].new_value(self.lfosandhtarget[c][i]);
                        }
                    }
                    _ => {}
                }
                let pitch = v0 + combspace * i as f32;
                let mut nv = (sr * oneover_freq0 as f64 * s.note_to_pitch_inv(pitch) as f64) as f32;
                let maxtap = (nv as f64 * (1.0 + depth_val as f64) + 1.0) as f32;
                if maxtap >= DELAY_SIZE as f32 {
                    nv = (nv as f64 * 0.999 * DELAY_SIZE as f64 / maxtap as f64) as f32;
                }
                self.delaybase[c][i].new_value(nv);
                average_delay_base += self.delaybase[c][i].new_v;
            }
        }
        average_delay_base /= (2 * COMBS) as f32;
        self.vzeropitch.process();
        let d_approx = (rate as f64 * sr / BLOCK_SIZE as f64
            * average_delay_base as f64
            * depth_val as f64) as f32;
        self.depth.new_value(depth_val);
        self.mix.new_value(v.f(FL_MIX));
        self.voices.new_value(v.f(FL_VOICES).clamp(1.0, 4.0));
        let mut feedback_scale =
            (0.4 * ((d_approx.clamp(2.0, 60.0) + 30.0) as f64 / 100.0).sqrt()) as f32;
        match mode {
            FLM_CLASSIC | FLM_DOPPLER => {
                let dv = self.voices.v - 1.0;
                feedback_scale = (feedback_scale as f64 + (3.0 - dv as f64) * 0.45 / 3.0) as f32;
            }
            FLM_ARP_SOLO => {
                // falls through into arp_mix upstream
                feedback_scale = (feedback_scale as f64 + 0.2) as f32;
                feedback_scale = (feedback_scale as f64 + 0.3) as f32;
            }
            FLM_ARP_MIX => {
                feedback_scale = (feedback_scale as f64 + 0.3) as f32;
            }
            _ => {}
        }
        let mut fbv = v.f(FL_FEEDBACK);
        self.ringout_value = if fbv > 0.0 { (sr * 32.0) as i32 } else { 1024 };
        if mwave == FLW_SAW || mwave == FLW_SNH {
            feedback_scale = (feedback_scale as f64 * 0.7) as f32;
        }
        if fbv > 0.0 && fbv < 1.0 {
            fbv = fbv.sqrt();
        }
        self.feedback.new_value(feedback_scale * fbv);
        self.fb_hf_damping
            .new_value((0.4 * v.f(FL_DAMPING) as f64) as f32);

        let mut combs = [[0.0f32; BLOCK_SIZE]; 2];
        for c in 0..2 {
            self.vweights[c] = [0.0; COMBS];
            if mode == FLM_ARP_MIX || mode == FLM_ARP_SOLO {
                let mut ilp = cvt_trunc(self.longphase[c]);
                let flp = self.longphase[c] - ilp as f32;
                if ilp == COMBS as i32 {
                    ilp = 0;
                }
                let ilp = ilp as usize;
                if flp as f64 > 0.9 {
                    let dt = ((flp as f64 - 0.9) * 10.0) as f32;
                    let nxt = dt.sqrt();
                    let prr = (1.0 - dt).sqrt();
                    self.vweights[c][ilp] = prr;
                    if ilp == COMBS - 1 {
                        self.vweights[c][0] = nxt;
                    } else {
                        self.vweights[c][ilp + 1] = nxt;
                    }
                } else {
                    self.vweights[c][ilp] = 1.0;
                }
            } else {
                let voices = v.f(FL_VOICES).clamp(1.0, COMBS as f32);
                self.vweights[c][0] = 1.0;
                let mut i = 0;
                while (i as f32) < voices && i < 4 {
                    self.vweights[c][i] = 1.0;
                    i += 1;
                }
                let li = cvt_trunc(voices);
                let fi = voices - li as f32;
                if li < 4 {
                    self.vweights[c][li as usize] = fi;
                }
            }
        }
        for b in 0..BLOCK_SIZE {
            for c in 0..2 {
                combs[c][b] = 0.0;
                for i in 0..COMBS {
                    if self.vweights[c][i] > 0.0 {
                        let tap = (self.delaybase[c][i].v as f64
                            * (1.0 + (self.lfoval[c][i].v * self.depth.v) as f64)
                            + 1.0) as f32;
                        let val = self.idels[c].value(tap);
                        combs[c][b] += self.vweights[c][i] * val;
                    }
                    self.lfoval[c][i].process();
                    self.delaybase[c][i].process();
                }
            }
            let mut fbl = 0.0f32;
            let mut fbr = 0.0f32;
            if self.feedback.v > 0.0 {
                fbl = (self.feedback.v * combs[0][b]).clamp(-1.0, 1.0);
                fbr = (self.feedback.v * combs[1][b]).clamp(-1.0, 1.0);
                fbl = soft_cube(fbl);
                fbr = soft_cube(fbr);
                let df = self.fb_hf_damping.v.clamp(0.01, 0.99);
                self.lpa_l = (self.lpa_l as f64 * (1.0 - df as f64) + (fbl * df) as f64) as f32;
                fbl -= self.lpa_l;
                self.lpa_r = (self.lpa_r as f64 * (1.0 - df as f64) + (fbr * df) as f64) as f32;
                fbr -= self.lpa_r;
            }
            let vl = data_l[b] - fbl;
            let vr = data_r[b] - fbr;
            self.idels[0].push(vl);
            self.idels[1].push(vr);
            let origw = if mode == FLM_DOPPLER || mode == FLM_ARP_SOLO {
                0.0f32
            } else {
                1.0f32
            };
            let mut outl = origw * data_l[b] + self.mix.v * combs[0][b];
            let mut outr = origw * data_r[b] + self.mix.v * combs[1][b];
            let mut gainadj = match mode {
                FLM_CLASSIC => -1.0 / (7.0 - self.voices.v).sqrt(),
                FLM_DOPPLER => -1.0 / (8.0 - self.voices.v).sqrt(),
                FLM_ARP_MIX => (-1.0 / 6.0f64.sqrt()) as f32,
                FLM_ARP_SOLO => (-1.0 / 7.0f64.sqrt()) as f32,
                _ => 0.0,
            };
            gainadj = (gainadj as f64 - 0.07 * self.mix.v as f64) as f32;
            outl = ((1.0 + gainadj) * outl).clamp(-1.0, 1.0);
            outr = ((1.0 + gainadj) * outr).clamp(-1.0, 1.0);
            data_l[b] = soft_cube(outl);
            data_r[b] = soft_cube(outr);
            self.depth.process();
            self.mix.process();
            self.feedback.process();
            self.fb_hf_damping.process();
            self.voices.process();
        }
        self.width_s
            .set_target_smoothed(s.db_to_linear(v.f(FL_WIDTH)) * (1.0f64 / 3.0) as f32);
        apply_stereo_width(data_l, data_r, &self.width_s);
    }
}

/// `1.5 x - 0.5 x^3`, evaluated in double as upstream.
#[inline]
fn soft_cube(x: f32) -> f32 {
    let xd = x as f64;
    (1.5 * xd - 0.5 * xd * xd * xd) as f32
}

impl EffectStatics for FlangerEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        effect_init_ctrltypes(p);
        set_type(&mut p[FL_MODE], Ct::flangermode, "Mode");
        set_type(&mut p[FL_WAVE], Ct::fxlfowave, "Waveform");
        set_type(&mut p[FL_RATE], Ct::lforate, "Rate");
        set_type(&mut p[FL_DEPTH], Ct::percent, "Depth");
        set_type(&mut p[FL_VOICES], Ct::flangervoices, "Count");
        set_type(&mut p[FL_VOICE_BASEPITCH], Ct::flangerpitch, "Base Pitch");
        set_type(&mut p[FL_VOICE_SPACING], Ct::flangerspacing, "Spacing");
        set_type(&mut p[FL_FEEDBACK], Ct::percent, "Feedback");
        set_type(&mut p[FL_DAMPING], Ct::percent, "HF Damping");
        set_type(&mut p[FL_WIDTH], Ct::decibel_narrow, "Width");
        set_type(&mut p[FL_MIX], Ct::percent_bipolar, "Mix");
        configure_controls_from_fx_metadata(p, &PMD);
    }
    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        adapter_init_default_values(p, &PMD);
    }
}

impl Effect for FlangerEffect {
    fn init(&mut self, _ctx: &FxCtx) {
        self.initialize();
    }
    fn process(&mut self, ctx: &FxCtx, l: &mut Block, r: &mut Block) {
        if self.needs_init {
            self.initialize();
        }
        let v = Vals::from_ctx(ctx);
        self.process_block(ctx.storage, &v, l, r);
    }
    fn suspend(&mut self) {
        self.initialize();
    }
    fn sample_rate_reset(&mut self, _ctx: &FxCtx) {
        self.initialize();
    }
    fn get_ringout_decay(&self) -> i32 {
        self.ringout_value
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
