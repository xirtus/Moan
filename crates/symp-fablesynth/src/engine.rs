// SPDX-License-Identifier: GPL-3.0-only
//! FableSynth WT-1 8-voice polyphonic wavetable engine.
//! Rust port of `Engine.h` / `Engine.cpp`.

use std::f64::consts::PI;
use std::sync::OnceLock;

use crate::env::Env;
use crate::filter::{
    flush_state, run_filter, setup_filter, FilterCore, FilterState, COMB_MIN_CAPACITY,
};
use crate::lfo::{Lfo, Rng};
use crate::params::*;
use crate::wavetables::{
    shared_factory_tables, sub_square_mip, sub_square_read, sub_square_table, GeneratedTable,
    TablePtr, SIZE,
};

pub const NVOICES: usize = 8;
pub const MAXUNI: usize = 16;

const SYNC_FADE: f64 = 4.0;
const SYNC_HEADROOM: f64 = 1.5;
const SYNC_MAX_CPS: f64 = 0.25;
const FM_MAX_CYCLES: f64 = 2.0;
const SYNCWIN_GAIN: f64 = 1.63;
const WARP_MIP_MAX: f64 = 16.0;

const DC_R: f64 = 0.9998;
const POS_TAU: f64 = 128.0 / (48000.0 * 0.4307829160924542);
const CUT_TAU: f64 = 128.0 / (48000.0 * std::f64::consts::LN_2);
const AMP_SLEW_SEC: f64 = 0.0003;
const VEL_SLEW_SEC: f64 = 0.004;
const RETRIGGER_SOFT_SEC: f64 = 0.004;
const PARAM_RAMP_MAX_SEC: f64 = 0.015;
const CHUNK_MAX: usize = 128;

#[inline]
fn smooth_coef(n: usize, tau_sr: f64) -> f64 {
    1.0 - (-(n as f64) / tau_sr).exp()
}

fn sub_sine_table() -> &'static [f64] {
    static TBL: OnceLock<Vec<f64>> = OnceLock::new();
    TBL.get_or_init(|| {
        let mut a = vec![0.0_f64; 2049];
        for (i, dst) in a.iter_mut().take(2048).enumerate() {
            *dst = (2.0 * PI * (i as f64) / 2048.0).sin();
        }
        a[2048] = 0.0;
        a
    })
}

#[inline]
fn sub_sine_read(tbl: &[f64], ph: f64) -> f64 {
    let p = ph * 2048.0;
    let i0 = p as usize;
    let idx = i0 & 2047;
    let frac = p - (i0 as f64);
    tbl[idx] + frac * (tbl[idx + 1] - tbl[idx])
}

#[inline]
fn wrap_osc_phase(mut phase: f64, size: usize) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let sz = size as f64;
    if phase < 0.0 || phase >= sz {
        phase %= sz;
        if phase < 0.0 {
            phase += sz;
        }
    }
    phase
}

#[inline]
fn rd_h(d: &[f32], off: usize, im1: usize, i0: usize, i1: usize, i2: usize, f: f64) -> f64 {
    let ym1 = d[off + im1] as f64;
    let y0 = d[off + i0] as f64;
    let y1 = d[off + i1] as f64;
    let y2 = d[off + i2] as f64;
    let c1 = 0.5 * (y1 - ym1);
    let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
    ((c3 * f + c2) * f + c1) * f + y0
}

#[derive(Clone, Debug)]
pub struct OscState {
    pub phases: [f64; MAXUNI],
    pub incs: [f64; MAXUNI],
    pub ratios: [f64; MAXUNI],
    pub gl: [f32; MAXUNI],
    pub gr: [f32; MAXUNI],
    pub uni: usize,
    pub off0: usize,
    pub off1: usize,
    pub off0b: usize,
    pub off1b: usize,
    pub mip_blend: f64,
    pub ft: f64,
    pub gain: f64,
    pub sum_w2: f64,
    pub cache_uni: isize,
    pub cache_det: f64,
    pub cache_spr: f64,
    pub cache_blend: f64,
    pub cache_pan: f64,
    pub mask: usize,
    pub size: usize,
    pub table: Option<TablePtr>,
    pub pos_sm: f64,
    pub table_idx: isize,
    pub was_on: bool,
    pub p_incs: [f64; MAXUNI],
    pub p_gl: [f32; MAXUNI],
    pub p_gr: [f32; MAXUNI],
    pub p_ft: f64,
    pub p_off0: isize,
    pub p_uni: isize,
    pub have_prev: bool,
    pub warp: i32,
    pub p_warp: i32,
    pub warp_sel: isize,
    pub warp_w: f64,
    pub wf: f64,
    pub p_warp_w: f64,
    pub p_wf: f64,
    pub cinc: f64,
    pub p_cinc: f64,
    pub mph: f64,
    pub p_mod_ft: f64,
    pub p_mod_off0: isize,
    pub mod_ok: bool,
}

impl Default for OscState {
    fn default() -> Self {
        Self {
            phases: [0.0; MAXUNI],
            incs: [0.0; MAXUNI],
            ratios: [0.0; MAXUNI],
            gl: [0.0; MAXUNI],
            gr: [0.0; MAXUNI],
            uni: 1,
            off0: 0,
            off1: 0,
            off0b: 0,
            off1b: 0,
            mip_blend: 0.0,
            ft: 0.0,
            gain: 0.0,
            sum_w2: 0.0,
            cache_uni: -1,
            cache_det: 0.0,
            cache_spr: 0.0,
            cache_blend: 0.0,
            cache_pan: 0.0,
            mask: 0,
            size: 0,
            table: None,
            pos_sm: -1.0,
            table_idx: -1,
            was_on: false,
            p_incs: [0.0; MAXUNI],
            p_gl: [0.0; MAXUNI],
            p_gr: [0.0; MAXUNI],
            p_ft: 0.0,
            p_off0: -1,
            p_uni: -1,
            have_prev: false,
            warp: 0,
            p_warp: 0,
            warp_sel: -1,
            warp_w: 0.0,
            wf: 1.0,
            p_warp_w: 0.0,
            p_wf: 1.0,
            cinc: 0.0,
            p_cinc: -1.0,
            mph: 0.0,
            p_mod_ft: 0.0,
            p_mod_off0: -1,
            mod_ok: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Voice {
    pub note: i32,
    pub vel: f64,
    pub gate: bool,
    pub sustained: bool,
    pub age: u64,
    pub pitch: f64,
    pub vel_gain: f64,
    pub has_pending: bool,
    pub pend_note: i32,
    pub pend_vel: f64,
    pub pend_start: f64,
    pub pend_age: u64,
    pub amp_env: Env,
    pub mod_env: Env,
    pub mod_env2: Env,
    pub lfo1: Lfo,
    pub lfo2: Lfo,
    pub lfo3: Lfo,
    pub lfo4: Lfo,
    pub rand: f64,
    pub o_a: OscState,
    pub o_b: OscState,
    pub old_a: OscState,
    pub old_b: OscState,
    pub sub_phase: f64,
    pub sub_inc_prev: f64,
    pub sub_on_sm: f64,
    pub noise_on_sm: f64,
    pub pb: [f64; 7],
    pub f1: FilterState,
    pub f2: FilterState,
    pub dcx_l: f64,
    pub dcx_r: f64,
    pub dcy_l: f64,
    pub dcy_r: f64,
    pub amp_fac_prev: f64,
    pub amp_sm: f64,
    pub vel_sm: f64,
    pub f_have: bool,
    pub f_route: i32,
    pub f_on1: bool,
    pub f_on2: bool,
    pub o_route: i32,
    pub o_on1: bool,
    pub o_on2: bool,
    pub f_xf_remain: usize,
    pub f_xf_len: usize,
    pub a_xf_remain: usize,
    pub a_xf_len: usize,
    pub b_xf_remain: usize,
    pub b_xf_len: usize,
    pub sub_shape_prev: i32,
    pub sub_shape_old: i32,
    pub sub_xf_remain: usize,
    pub sub_xf_len: usize,
}

impl Voice {
    #[inline]
    pub fn active(&self) -> bool {
        self.amp_env.state != 0 || self.amp_sm > 1e-4
    }

    #[allow(clippy::too_many_arguments)]
    pub fn note_on(
        &mut self,
        n: i32,
        v: f64,
        start_pitch: f64,
        a: u64,
        rng: &mut Rng,
        mod_rng: &mut Rng,
        rand_a: bool,
        rand_b: bool,
    ) {
        self.note = n;
        self.vel = v;
        self.gate = true;
        self.sustained = false;
        self.age = a;
        self.pitch = start_pitch;
        self.vel_gain = 0.25 + 0.75 * v * v;
        self.vel_sm = -1.0;
        self.amp_env.trigger();
        self.mod_env.trigger();
        self.mod_env2.trigger();
        self.lfo1.reset(rng);
        self.lfo2.reset(rng);
        self.lfo3.reset(mod_rng);
        self.lfo4.reset(mod_rng);
        self.rand = mod_rng.next() as f64;
        for i in 0..MAXUNI {
            self.o_a.phases[i] = if rand_a {
                (rng.next() as f64) * (SIZE as f64)
            } else {
                0.0
            };
            self.o_b.phases[i] = if rand_b {
                (rng.next() as f64) * (SIZE as f64)
            } else {
                0.0
            };
        }
        self.o_a.mph = 0.0;
        self.o_b.mph = 0.0;
        self.o_a.p_cinc = -1.0;
        self.o_b.p_cinc = -1.0;
        self.o_a.p_mod_off0 = -1;
        self.o_b.p_mod_off0 = -1;
        self.o_a.warp_sel = -1;
        self.o_b.warp_sel = -1;
        self.o_a.pos_sm = -1.0;
        self.o_b.pos_sm = -1.0;
        self.o_a.have_prev = false;
        self.o_b.have_prev = false;
        self.o_a.table = None;
        self.o_b.table = None;
        self.old_a.table = None;
        self.old_b.table = None;
        self.sub_phase = 0.0;
        self.sub_inc_prev = -1.0;
        self.sub_on_sm = -1.0;
        self.noise_on_sm = -1.0;
        self.amp_fac_prev = -1.0;
        self.f1.reset();
        self.f2.reset();
        self.dcx_l = 0.0;
        self.dcx_r = 0.0;
        self.dcy_l = 0.0;
        self.dcy_r = 0.0;
        self.f_have = false;
        self.f_xf_remain = 0;
        self.a_xf_remain = 0;
        self.b_xf_remain = 0;
        self.sub_xf_remain = 0;
        self.sub_shape_prev = -1;
        self.sub_shape_old = -1;
        self.o_a.table_idx = -1;
        self.o_b.table_idx = -1;
        self.o_a.was_on = false;
        self.o_b.was_on = false;
    }

    pub fn retrigger(&mut self, n: i32, v: f64, rng: &mut Rng, mod_rng: &mut Rng) {
        self.note = n;
        self.vel = v;
        self.sustained = false;
        self.vel_gain = 0.25 + 0.75 * v * v;
        self.amp_env.trigger();
        self.mod_env.trigger();
        self.mod_env2.trigger();
        self.mod_env.soft_attack(RETRIGGER_SOFT_SEC);
        self.mod_env2.soft_attack(RETRIGGER_SOFT_SEC);
        self.lfo1.reset(rng);
        self.lfo2.reset(rng);
        self.lfo3.reset(mod_rng);
        self.lfo4.reset(mod_rng);
        self.rand = mod_rng.next() as f64;
    }

    pub fn note_off(&mut self) {
        self.gate = false;
        self.sustained = false;
        self.amp_env.release();
        self.mod_env.release();
        self.mod_env2.release();
    }

    pub fn kill(&mut self) {
        self.gate = false;
        self.sustained = false;
        self.has_pending = false;
        self.amp_env.kill();
        self.mod_env.kill();
        self.mod_env2.kill();
        self.amp_sm = 0.0;
        self.vel_sm = -1.0;
    }
}

pub struct Engine {
    pub sr: f64,
    comb_capacity: usize,
    dc_r: f64,
    slew_k: f64,
    vel_k: f64,
    on_ramp_step: f64,
    pink_p: [f64; 6],
    pink_g: [f64; 6],
    pink_out_scale: f64,

    pub p: Vec<f32>,
    pub pt: Vec<f32>,
    ps: Vec<f32>,
    ramp_target: Vec<f32>,
    ramp_pos: usize,
    ramp_len: usize,
    pub smooth_params: bool,

    pub tables: Vec<TablePtr>,
    voices: Vec<Voice>,
    rng: Rng,
    mod_rng: Rng,
    g_lfo1: Lfo,
    g_lfo2: Lfo,
    g_lfo3: Lfo,
    g_lfo4: Lfo,
    lfo_shape_prev: [i32; 4],
    lfo_xf_remain: [usize; 4],
    lfo_xf_len: [usize; 4],
    g_rate: [f64; 4],

    sustain: bool,
    held: [i32; 32],
    held_n: usize,
    pub bend: f64,
    last_pitch: f64,
    clock: u64,
    pub bpm: f64,
    pub playing: bool,
    ppq: f64,

    // Scratch buffers (no audio-thread allocations)
    pm: Vec<f64>,
    mod_accum: Vec<f64>,
    amt_mod: [f64; MOD_MATRIX_SIZE],
    mod_any_route: bool,
    srcs: [f64; NUM_MOD_SOURCES],
    viz_srcs: [f64; NUM_MOD_SOURCES],
    m_pitch: f64,
    m_amp: f64,
    m_pan: f64,
    tmp_l: [f32; CHUNK_MAX],
    tmp_r: [f32; CHUNK_MAX],
    b_l: [f32; CHUNK_MAX],
    b_r: [f32; CHUNK_MAX],
    x_l: [f32; CHUNK_MAX],
    x_r: [f32; CHUNK_MAX],
    f1_l: [f32; CHUNK_MAX],
    f1_r: [f32; CHUNK_MAX],
    f2_l: [f32; CHUNK_MAX],
    f2_r: [f32; CHUNK_MAX],
    g1_l: [f32; CHUNK_MAX],
    g1_r: [f32; CHUNK_MAX],
    g2_l: [f32; CHUNK_MAX],
    g2_r: [f32; CHUNK_MAX],
    mod_for_a: [f32; CHUNK_MAX],
    mod_for_b: [f32; CHUNK_MAX],

    pub fx_mod: [f64; 6],
    pub viz_cut: [f64; 2],
    pub viz_a: f64,
    pub viz_b: f64,
    pub viz_active: usize,
    pub viz_mod: [f64; NUM_MOD_DESTS],
    pub viz_mod_any: bool,
}

impl Engine {
    pub fn new(sample_rate: f64) -> Self {
        let def = default_params();
        let mut e = Self {
            sr: 48000.0,
            comb_capacity: 4096,
            dc_r: DC_R,
            slew_k: 0.0,
            vel_k: 0.0,
            on_ramp_step: 0.0,
            pink_p: [0.0; 6],
            pink_g: [0.0; 6],
            pink_out_scale: 0.11,
            p: def.clone(),
            pt: def.clone(),
            ps: def.clone(),
            ramp_target: def,
            ramp_pos: 0,
            ramp_len: 0,
            smooth_params: true,
            tables: {
                let mut t = shared_factory_tables().to_vec();
                let empty = std::sync::Arc::new(GeneratedTable {
                    name: String::new(),
                    frames: 0,
                    mips: 0,
                    size: 0,
                    data: Vec::new(),
                    viz: Vec::new(),
                });
                t.resize(TABLE_NAMES.len() + MAX_USER_TABLES, empty);
                t
            },
            voices: (0..NVOICES).map(|_| Voice::default()).collect(),
            rng: Rng { s: 0x9e3779b9 },
            mod_rng: Rng { s: 0x85ebca6b },
            g_lfo1: Lfo::default(),
            g_lfo2: Lfo::default(),
            g_lfo3: Lfo::default(),
            g_lfo4: Lfo::default(),
            lfo_shape_prev: [-1; 4],
            lfo_xf_remain: [0; 4],
            lfo_xf_len: [0; 4],
            g_rate: [1.0; 4],
            sustain: false,
            held: [0; 32],
            held_n: 0,
            bend: 0.0,
            last_pitch: 60.0,
            clock: 0,
            bpm: 120.0,
            playing: false,
            ppq: 0.0,
            pm: vec![0.0; NUM_PARAMS],
            mod_accum: vec![0.0; NUM_PARAMS],
            amt_mod: [0.0; MOD_MATRIX_SIZE],
            mod_any_route: false,
            srcs: [0.0; NUM_MOD_SOURCES],
            viz_srcs: [0.0; NUM_MOD_SOURCES],
            m_pitch: 0.0,
            m_amp: 0.0,
            m_pan: 0.0,
            tmp_l: [0.0; CHUNK_MAX],
            tmp_r: [0.0; CHUNK_MAX],
            b_l: [0.0; CHUNK_MAX],
            b_r: [0.0; CHUNK_MAX],
            x_l: [0.0; CHUNK_MAX],
            x_r: [0.0; CHUNK_MAX],
            f1_l: [0.0; CHUNK_MAX],
            f1_r: [0.0; CHUNK_MAX],
            f2_l: [0.0; CHUNK_MAX],
            f2_r: [0.0; CHUNK_MAX],
            g1_l: [0.0; CHUNK_MAX],
            g1_r: [0.0; CHUNK_MAX],
            g2_l: [0.0; CHUNK_MAX],
            g2_r: [0.0; CHUNK_MAX],
            mod_for_a: [0.0; CHUNK_MAX],
            mod_for_b: [0.0; CHUNK_MAX],
            fx_mod: [0.0; 6],
            viz_cut: [-1.0; 2],
            viz_a: -1.0,
            viz_b: -1.0,
            viz_active: 0,
            viz_mod: [0.0; NUM_MOD_DESTS],
            viz_mod_any: false,
        };
        e.prepare(sample_rate);
        e
    }

    pub fn prepare(&mut self, sample_rate: f64) {
        let _ = sub_square_table();
        let _ = sub_sine_table();
        let _ = param_infos();

        self.sr = sample_rate.max(1.0);
        let mut cap = COMB_MIN_CAPACITY;
        let min_needed = (self.sr / 20.0).ceil() as usize + 4;
        while cap < min_needed {
            cap <<= 1;
        }
        self.comb_capacity = cap;
        let r = 48000.0 / self.sr;
        self.dc_r = DC_R.powf(r);
        self.slew_k = 1.0 - (-1.0 / (AMP_SLEW_SEC * self.sr)).exp();
        self.vel_k = 1.0 - (-1.0 / (VEL_SLEW_SEC * self.sr)).exp();
        self.on_ramp_step = 1.0 / (0.003 * self.sr).max(1.0);

        const PP: [f64; 6] = [0.99886, 0.99332, 0.969, 0.8665, 0.55, 0.7616];
        const PG: [f64; 6] = [0.0555179, 0.0750759, 0.153852, 0.3104856, 0.5329522, 0.016898];
        for i in 0..6 {
            self.pink_p[i] = PP[i].powf(r);
            self.pink_g[i] = if i == 5 {
                PG[5] * (1.0 + self.pink_p[5]) / (1.0 + PP[5])
            } else {
                PG[i] * (1.0 - self.pink_p[i]) / (1.0 - PP[i])
            };
        }
        self.pink_out_scale = 0.11 * (self.sr / 48000.0).min(4.0).sqrt();
        self.rng.s = 0x9e3779b9;
        self.mod_rng.s = 0x85ebca6b;

        for v in &mut self.voices {
            v.kill();
            v.f1.prepare(self.comb_capacity);
            v.f2.prepare(self.comb_capacity);
            v.dcx_l = 0.0;
            v.dcx_r = 0.0;
            v.dcy_l = 0.0;
            v.dcy_r = 0.0;
            v.pb = [0.0; 7];
            v.sub_phase = 0.0;
            v.sub_inc_prev = -1.0;
            v.sub_on_sm = -1.0;
            v.noise_on_sm = -1.0;
            v.amp_fac_prev = -1.0;
            v.o_a.pos_sm = -1.0;
            v.o_b.pos_sm = -1.0;
            v.o_a.have_prev = false;
            v.o_b.have_prev = false;
            v.o_a.p_mod_off0 = -1;
            v.o_b.p_mod_off0 = -1;
            v.o_a.table = None;
            v.o_b.table = None;
            v.old_a.table = None;
            v.old_b.table = None;
        }
        self.g_lfo1.reset(&mut self.rng);
        self.g_lfo2.reset(&mut self.rng);
        self.g_lfo3.reset(&mut self.mod_rng);
        self.g_lfo4.reset(&mut self.mod_rng);
        self.lfo_shape_prev = [-1; 4];
        self.lfo_xf_remain = [0; 4];
        self.lfo_xf_len = [0; 4];
        self.sustain = false;
        self.held_n = 0;
        self.bend = 0.0;
        self.last_pitch = 60.0;
        self.clock = 0;
        if self.smooth_params {
            self.p.copy_from_slice(&self.pt);
            self.ps.copy_from_slice(&self.pt);
        } else {
            self.pt.copy_from_slice(&self.p);
            self.ps.copy_from_slice(&self.p);
        }
        self.ramp_target.copy_from_slice(&self.pt);
        self.ramp_len = 0;
        self.ramp_pos = 0;
    }

    pub fn reset(&mut self) {
        self.rng.s = 0x9e3779b9;
        self.mod_rng.s = 0x85ebca6b;
        for v in &mut self.voices {
            v.kill();
            v.f1.reset();
            v.f2.reset();
            v.dcx_l = 0.0;
            v.dcx_r = 0.0;
            v.dcy_l = 0.0;
            v.dcy_r = 0.0;
            v.pb = [0.0; 7];
            v.sub_phase = 0.0;
            v.sub_inc_prev = -1.0;
            v.sub_on_sm = -1.0;
            v.noise_on_sm = -1.0;
            v.amp_fac_prev = -1.0;
            v.f_have = false;
            v.f_xf_remain = 0;
            v.a_xf_remain = 0;
            v.b_xf_remain = 0;
            v.sub_xf_remain = 0;
            v.sub_shape_prev = -1;
            v.sub_shape_old = -1;
            v.o_a.pos_sm = -1.0;
            v.o_b.pos_sm = -1.0;
            v.o_a.have_prev = false;
            v.o_b.have_prev = false;
            v.o_a.p_cinc = -1.0;
            v.o_b.p_cinc = -1.0;
            v.o_a.p_mod_off0 = -1;
            v.o_b.p_mod_off0 = -1;
            v.o_a.table_idx = -1;
            v.o_b.table_idx = -1;
            v.o_a.was_on = false;
            v.o_b.was_on = false;
            v.o_a.warp_sel = -1;
            v.o_b.warp_sel = -1;
            v.o_a.table = None;
            v.o_b.table = None;
            v.old_a.table = None;
            v.old_b.table = None;
        }
        self.g_lfo1.reset(&mut self.rng);
        self.g_lfo2.reset(&mut self.rng);
        self.g_lfo3.reset(&mut self.mod_rng);
        self.g_lfo4.reset(&mut self.mod_rng);
        self.lfo_shape_prev = [-1; 4];
        self.lfo_xf_remain = [0; 4];
        self.lfo_xf_len = [0; 4];
        self.sustain = false;
        self.held_n = 0;
        self.bend = 0.0;
        self.last_pitch = 60.0;
        self.clock = 0;
        self.fx_mod = [0.0; 6];
        self.g_rate = [1.0; 4];
        self.viz_cut = [-1.0; 2];
        self.viz_a = -1.0;
        self.viz_b = -1.0;
        self.viz_active = 0;
        self.viz_mod_any = false;
        self.viz_mod.fill(0.0);
        if self.smooth_params {
            self.p.copy_from_slice(&self.pt);
            self.ps.copy_from_slice(&self.pt);
        } else {
            self.pt.copy_from_slice(&self.p);
            self.ps.copy_from_slice(&self.p);
        }
        self.ramp_target.copy_from_slice(&self.pt);
        self.ramp_len = 0;
        self.ramp_pos = 0;
    }

    pub fn snap_params(&mut self, values: &[f32]) {
        let len = values.len().min(NUM_PARAMS);
        self.p[..len].copy_from_slice(&values[..len]);
        self.pt[..len].copy_from_slice(&values[..len]);
        self.ps[..len].copy_from_slice(&values[..len]);
        self.ramp_target[..len].copy_from_slice(&values[..len]);
        self.ramp_len = 0;
        self.ramp_pos = 0;
    }

    #[inline]
    fn xf_samples(&self) -> usize {
        (0.003 * self.sr).round().max(1.0) as usize
    }

    #[inline]
    fn phase_rand(&self, wbase: usize, obase: usize) -> bool {
        let w = self.p[wbase].round() as i32;
        !(w >= WARP_FM && self.p[obase + OSC_UNISON] < 1.5)
    }

    fn held_remove(&mut self, n: i32) {
        let mut w = 0usize;
        for i in 0..self.held_n {
            if self.held[i] != n {
                self.held[w] = self.held[i];
                w += 1;
            }
        }
        self.held_n = w;
    }

    pub fn note_on(&mut self, n: i32, vel: f64) {
        self.held_remove(n);
        if self.held_n == self.held.len() {
            let first = self.held[0];
            self.held_remove(first);
        }
        self.held[self.held_n] = n;
        self.held_n += 1;
        if self.p[MASTER_MONO] > 0.5 {
            self.mono_note_on(n, vel);
        } else {
            self.poly_note_on(n, vel);
        }
    }

    fn mono_note_on(&mut self, n: i32, vel: f64) {
        let mut best: Option<usize> = None;
        for i in 0..NVOICES {
            if !self.voices[i].gate {
                continue;
            }
            match best {
                None => best = Some(i),
                Some(b) => {
                    if self.voices[i].age > self.voices[b].age {
                        self.voices[b].note_off();
                        best = Some(i);
                    } else {
                        self.voices[i].note_off();
                    }
                }
            }
        }
        if let Some(idx) = best {
            self.voices[idx].sustained = false;
            if self.p[MASTER_LEGATO] > 0.5 {
                self.voices[idx].note = n;
            } else {
                self.voices[idx].retrigger(n, vel, &mut self.rng, &mut self.mod_rng);
            }
            self.last_pitch = n as f64;
            return;
        }
        self.poly_note_on(n, vel);
    }

    pub fn note_off(&mut self, n: i32) {
        self.held_remove(n);
        if self.p[MASTER_MONO] > 0.5 {
            self.mono_note_off(n);
            return;
        }
        for v in &mut self.voices {
            if v.has_pending && v.pend_note == n {
                v.has_pending = false;
            }
            if v.gate && v.note == n {
                if self.sustain {
                    v.sustained = true;
                } else {
                    v.note_off();
                }
            }
        }
    }

    fn mono_note_off(&mut self, n: i32) {
        let legato = self.p[MASTER_LEGATO] > 0.5;
        for i in 0..NVOICES {
            if self.voices[i].has_pending && self.voices[i].pend_note == n {
                self.voices[i].has_pending = false;
            }
            if self.voices[i].gate && self.voices[i].note == n {
                if self.held_n > 0 {
                    let back = self.held[self.held_n - 1];
                    self.voices[i].sustained = false;
                    if legato {
                        self.voices[i].note = back;
                    } else {
                        let vel = self.voices[i].vel;
                        self.voices[i].retrigger(back, vel, &mut self.rng, &mut self.mod_rng);
                    }
                    self.last_pitch = back as f64;
                } else if self.sustain {
                    self.voices[i].sustained = true;
                } else {
                    self.voices[i].note_off();
                }
            }
        }
    }

    fn poly_note_on(&mut self, n: i32, vel: f64) {
        let mut idx: Option<usize> = None;
        for (i, v) in self.voices.iter().enumerate() {
            if v.gate && v.note == n {
                idx = Some(i);
                break;
            }
        }
        if idx.is_none() {
            for (i, v) in self.voices.iter().enumerate() {
                if v.has_pending && v.pend_note == n {
                    idx = Some(i);
                    break;
                }
            }
        }
        if idx.is_none() {
            for (i, v) in self.voices.iter().enumerate() {
                if !v.active() && !v.has_pending {
                    idx = Some(i);
                    break;
                }
            }
        }
        if idx.is_none() {
            let mut rel: Option<usize> = None;
            let mut gated: Option<usize> = None;
            let mut pend: Option<usize> = None;
            for (i, v) in self.voices.iter().enumerate() {
                if v.has_pending {
                    if pend.map_or(true, |p| v.pend_age < self.voices[p].pend_age) {
                        pend = Some(i);
                    }
                } else if v.gate {
                    if gated.map_or(true, |g| v.age < self.voices[g].age) {
                        gated = Some(i);
                    }
                } else if rel.map_or(true, |r| v.age < self.voices[r].age) {
                    rel = Some(i);
                }
            }
            idx = rel.or(gated).or(pend);
        }

        let vi = idx.unwrap_or(0);
        let glide = self.p[MASTER_GLIDE] as f64;
        let start = if glide > 0.001 {
            self.last_pitch
        } else {
            n as f64
        };
        self.last_pitch = n as f64;

        let steal = self.voices[vi].has_pending
            || (self.voices[vi].active()
                && self.voices[vi].amp_env.level.max(self.voices[vi].amp_sm) > 1e-3);
        if steal {
            let v = &mut self.voices[vi];
            v.pend_note = n;
            v.pend_vel = vel;
            v.pend_start = start;
            v.has_pending = true;
            v.pend_age = self.clock;
            self.clock += 1;
            v.gate = false;
            v.sustained = false;
            v.amp_env.state = 5;
        } else {
            let ra = self.phase_rand(OSCA_WARP, OSCA_BASE);
            let rb = self.phase_rand(OSCB_WARP, OSCB_BASE);
            let clk = self.clock;
            self.clock += 1;
            self.voices[vi].note_on(n, vel, start, clk, &mut self.rng, &mut self.mod_rng, ra, rb);
        }
    }

    pub fn set_sustain(&mut self, down: bool) {
        self.sustain = down;
        if !down {
            for v in &mut self.voices {
                if v.sustained {
                    v.sustained = false;
                    v.note_off();
                }
            }
        }
    }

    pub fn panic(&mut self) {
        self.sustain = false;
        self.held_n = 0;
        for v in &mut self.voices {
            v.kill();
            v.f1.reset();
            v.f2.reset();
            v.dcx_l = 0.0;
            v.dcx_r = 0.0;
            v.dcy_l = 0.0;
            v.dcy_r = 0.0;
        }
    }

    fn begin_param_ramp(&mut self) {
        if !self.smooth_params || self.pt == self.ramp_target {
            return;
        }
        self.ps.copy_from_slice(&self.p);
        self.ramp_target.copy_from_slice(&self.pt);
        self.ramp_pos = 0;
        self.ramp_len = ((PARAM_RAMP_MAX_SEC * self.sr) as usize).max(1);
    }

    fn smooth_params_step(&mut self, n: usize) {
        if !self.smooth_params {
            return;
        }
        let infos = param_infos();
        if self.ramp_pos < self.ramp_len {
            self.ramp_pos += n.min(self.ramp_len - self.ramp_pos);
        }
        let f = if self.ramp_len == 0 {
            1.0
        } else {
            ((self.ramp_pos as f64) / (self.ramp_len as f64)).min(1.0)
        };
        for i in 0..NUM_PARAMS {
            let t = self.ramp_target[i];
            let s0 = self.ps[i];
            if s0 == t {
                self.p[i] = t;
                continue;
            }
            let d = &infos[i];
            let is_clock = i == SEQ_BPM || i == SEQ_SWING || i == SEQ_GATE || i == SEQ_ROOT;
            if d.kind != Kind::Float || d.curve == Curve::Int || is_clock || d.hidden || f >= 1.0 || !t.is_finite() || !s0.is_finite() {
                self.p[i] = t;
                continue;
            }
            self.p[i] = if d.curve == Curve::Log && s0 > 0.0 && t > 0.0 {
                ((s0 as f64) * ((t as f64) / (s0 as f64)).powf(f)) as f32
            } else {
                ((s0 as f64) + ((t as f64) - (s0 as f64)) * f) as f32
            };
        }
    }

    #[inline]
    fn lfo_hz(&self, base: usize) -> f64 {
        if self.p[base + LFO_SYNC] != 0.0 {
            (self.bpm / 60.0) * lfo_div_factor(self.p[base + LFO_SYNCRATE] as i32)
        } else {
            self.p[base + LFO_RATE] as f64
        }
    }

    fn update_global_lfo(
        lfo: &mut Lfo,
        p: &[f32],
        bpm: f64,
        playing: bool,
        sr: f64,
        rng: &mut Rng,
        base: usize,
        ppq_chunk: f64,
        n: usize,
        rate_mul: f64,
    ) {
        if p[base + LFO_SYNC] != 0.0 && playing {
            let ph = lfo.clock.phase(ppq_chunk, lfo_div_factor(p[base + LFO_SYNCRATE] as i32));
            if ph < lfo.phase {
                lfo.hold = (rng.next() as f64) * 2.0 - 1.0;
            }
            lfo.phase = ph;
        } else {
            lfo.clock.reset();
            let hz = if p[base + LFO_SYNC] != 0.0 {
                (bpm / 60.0) * lfo_div_factor(p[base + LFO_SYNCRATE] as i32)
            } else {
                p[base + LFO_RATE] as f64
            };
            lfo.advance(hz * rate_mul, n, sr, false, rng);
        }
    }

    fn lfo_shape_val(&self, idx: usize, l: &Lfo, base: usize) -> f64 {
        let shape = self.p[base + LFO_SHAPE] as i32;
        let off = self.p[base + LFO_PHASE] as f64;
        let block = &self.p[lfox_base(idx + 1)..];
        let v_new = l.value_off(shape, off, Some(block));
        if self.lfo_xf_remain[idx] == 0 || self.lfo_shape_prev[idx] < 0 {
            return v_new;
        }
        let v_old = l.value_off(self.lfo_shape_prev[idx], off, Some(block));
        let t = 1.0 - (self.lfo_xf_remain[idx] as f64) / (self.lfo_xf_len[idx] as f64);
        v_old + (v_new - v_old) * t
    }

    fn route_source(&self, s: usize, src: usize, srcs: &[f64]) -> (f64, f64) {
        let pol = self.p[MATPOL1 + s - 1] as i32;
        let aux_src = self.p[MATAUX1 + s - 1] as i32;
        let aux = if aux_src > 0 && (aux_src as usize) < NUM_MOD_SOURCES {
            aux_scale(srcs[aux_src as usize], aux_src)
        } else {
            1.0
        };
        let sv = route_curve(
            polarize(srcs[src], src as i32, pol),
            self.p[MATCRV1 + s - 1] as f64,
            route_bipolar(src as i32, pol),
        );
        (sv, aux)
    }

    fn eval_routes(&mut self, srcs: &[f64]) {
        self.mod_accum.fill(0.0);
        let mut m_pitch = 0.0;
        let mut m_amp = 0.0;
        let mut m_pan = 0.0;
        self.mod_any_route = false;
        let mut any_amt = false;

        for s in 1..=MOD_MATRIX_SIZE {
            let b = mat_base(s);
            let target = dst_route_slot(self.p[b + MAT_DST] as i32);
            let src = self.p[b + MAT_SRC] as usize;
            if target == 0 || src == 0 || src >= NUM_MOD_SOURCES {
                continue;
            }
            if !any_amt {
                self.amt_mod.fill(0.0);
                any_amt = true;
            }
            let (sv, ax) = self.route_source(s, src, srcs);
            self.amt_mod[(target - 1) as usize] += sv * (self.p[b + MAT_AMT] as f64) * ax;
        }

        for s in 1..=MOD_MATRIX_SIZE {
            let b = mat_base(s);
            let src = self.p[b + MAT_SRC] as usize;
            let dst = self.p[b + MAT_DST] as i32;
            if src == 0 || dst == 0 || src >= NUM_MOD_SOURCES || dst_route_slot(dst) != 0 {
                continue;
            }
            let mut amt = self.p[b + MAT_AMT] as f64;
            if any_amt && self.amt_mod[s - 1] != 0.0 {
                amt = (amt + self.amt_mod[s - 1] * 2.0).clamp(-1.0, 1.0);
            }
            let (sv, ax) = self.route_source(s, src, srcs);
            let x = sv * amt * ax;
            let target = dst_target(dst);
            match target {
                DST_NONE => {}
                DST_PITCH => m_pitch += x,
                DST_AMP => m_amp += x,
                DST_PAN => m_pan += x,
                t if t >= 0 => {
                    self.mod_accum[t as usize] += x;
                    self.mod_any_route = true;
                }
                _ => {}
            }
        }
        self.m_pitch = m_pitch;
        self.m_amp = m_amp;
        self.m_pan = m_pan;
    }

    fn update_global_mods(&mut self, act: usize) {
        const LFO_BASES: [usize; 4] = [LFO1_BASE, LFO2_BASE, LFO3_BASE, LFO4_BASE];
        const FX_MOD_PIDS: [usize; 6] = [
            FXDRIVE_AMT,
            FXDRIVE_MIX,
            FXCHORUS_MIX,
            FXDELAY_FB,
            FXDELAY_MIX,
            FXREVERB_MIX,
        ];
        const FX_MOD_DESTS: [usize; 6] = [43, 44, 45, 46, 47, 48];

        let mut any = false;
        for s in 1..=MOD_MATRIX_SIZE {
            let b = mat_base(s);
            let dst = self.p[b + MAT_DST] as i32;
            if (self.p[b + MAT_SRC] as i32) > 0 && (30..=48).contains(&dst) && !(34..=42).contains(&dst) {
                any = true;
                break;
            }
        }
        if !any {
            self.fx_mod = [0.0; 6];
            self.g_rate = [1.0; 4];
            return;
        }
        if act == 0 {
            let mut srcs = self.viz_srcs;
            srcs[9] = self.p[MACRO1] as f64;
            srcs[10] = self.p[MACRO2] as f64;
            srcs[11] = self.p[MACRO3] as f64;
            srcs[12] = self.p[MACRO4] as f64;
            srcs[13] = self.p[PERF_MODWHEEL] as f64;
            srcs[14] = self.p[PERF_AFTERTOUCH] as f64;
            let src_index = [1usize, 2, 6, 7];
            for i in 0..4 {
                if self.p[LFO_BASES[i] + LFO_RETRIG] == 0.0
                    && self.p[lfox_base(i + 1) + LFOX_ONESHOT] < 0.5
                {
                    let val = match i {
                        0 => self.lfo_shape_val(0, &self.g_lfo1, LFO1_BASE),
                        1 => self.lfo_shape_val(1, &self.g_lfo2, LFO2_BASE),
                        2 => self.lfo_shape_val(2, &self.g_lfo3, LFO3_BASE),
                        _ => self.lfo_shape_val(3, &self.g_lfo4, LFO4_BASE),
                    };
                    srcs[src_index[i]] = val;
                }
            }
            self.eval_routes(&srcs);
        }
        for i in 0..6 {
            self.fx_mod[i] = if act > 0 {
                self.viz_mod[FX_MOD_DESTS[i]]
            } else {
                self.mod_accum[FX_MOD_PIDS[i]]
            };
        }
        for i in 0..4 {
            let x = if act > 0 {
                self.viz_mod[30 + i]
            } else {
                self.mod_accum[LFO_BASES[i] + LFO_RATE]
            };
            self.g_rate[i] = if x == 0.0 { 1.0 } else { 2.0_f64.powf(x * 5.0) };
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn setup_osc(
        o: &mut OscState,
        p: &[f32],
        pm: &[f64],
        tables: &[TablePtr],
        sr: f64,
        bend: f64,
        pitch: f64,
        base: usize,
        wbase: usize,
        obase: usize,
        m_pitch: f64,
        m_pan: f64,
        n: usize,
        want_mod: bool,
    ) -> bool {
        o.mod_ok = false;
        if !want_mod {
            o.p_cinc = -1.0;
            o.p_mod_off0 = -1;
        }
        if p[base + OSC_ON] < 0.5 {
            return false;
        }
        let ti = p[base + OSC_TABLE] as isize;
        if ti < 0 || (ti as usize) >= tables.len() {
            return false;
        }
        let table = &tables[ti as usize];
        if table.data.is_empty() {
            return false;
        }

        let base_pitch = pitch
            + bend
            + (p[base + OSC_OCT] as f64) * 12.0
            + (p[base + OSC_SEMI] as f64)
            + (p[base + OSC_FINE] as f64) / 100.0
            + m_pitch * 12.0;
        let freq = 440.0 * 2.0_f64.powf((base_pitch - 69.0) / 12.0);
        if !(freq > 0.0 && freq <= sr * 0.45) {
            return false;
        }

        let mut level = pm[base + OSC_LEVEL].clamp(0.0, 1.2);
        level *= level;
        let audible = level >= 1e-5;
        if !audible && !want_mod {
            return false;
        }

        let mut mode = p[wbase] as i32;
        let mut w = 0.0;
        let mut wf = 1.0;
        let amt = if pm[wbase + 1].is_finite() {
            pm[wbase + 1].clamp(0.0, 1.0)
        } else {
            0.0
        };
        match mode {
            WARP_SYNC | WARP_SYNCWIN => {
                w = 2.0_f64
                    .powf(amt * 4.0)
                    .min((SYNC_MAX_CPS / (freq / sr)).max(1.0));
                wf = if mode == WARP_SYNC { w * SYNC_HEADROOM } else { w };
            }
            WARP_BEND | WARP_ASYM => {
                w = 2.0_f64.powf((amt - 0.5) * 6.0);
                wf = if w > 1.0 { w } else { 1.0 / w };
            }
            WARP_PWM => {
                w = 1.0 - 0.9 * amt;
                wf = 1.0 / w;
            }
            WARP_MIRROR => {
                w = 0.5 + 0.4 * amt;
                wf = 1.0 / (1.0 - w);
            }
            WARP_QUANT => {
                w = 2.0_f64.powf(1.0 + 7.0 * (1.0 - amt));
            }
            WARP_FM | WARP_AM | WARP_RM => {
                let oti = p[obase + OSC_TABLE] as isize;
                if p[obase + OSC_ON] < 0.5
                    || oti < 0
                    || (oti as usize) >= tables.len()
                    || tables[oti as usize].data.is_empty()
                {
                    mode = 0;
                } else if mode == WARP_FM {
                    w = amt * amt * FM_MAX_CYCLES;
                    let semis = ((p[obase + OSC_OCT] - p[base + OSC_OCT]) as f64) * 12.0
                        + ((p[obase + OSC_SEMI] - p[base + OSC_SEMI]) as f64)
                        + ((p[obase + OSC_FINE] - p[base + OSC_FINE]) as f64) / 100.0;
                    wf = 1.0 + 2.0 * PI * w * 2.0_f64.powf(semis / 12.0);
                } else {
                    w = amt;
                    wf = 1.0 + (amt * 4.0).min(1.0);
                }
            }
            _ => mode = 0,
        }
        if !(wf <= WARP_MIP_MAX) {
            wf = WARP_MIP_MAX;
        }
        let wf_mip = if o.have_prev && o.p_warp == mode {
            wf.max(o.p_wf)
        } else {
            wf
        };
        o.warp = mode;
        o.warp_w = w;
        o.wf = wf;

        let uni = (p[base + OSC_UNISON] as usize).clamp(1, MAXUNI);
        let det = if pm[base + OSC_DETUNE].is_finite() {
            pm[base + OSC_DETUNE].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let spr = pm[base + OSC_SPREAD];
        let blend = pm[base + OSC_BLEND].clamp(0.0, 1.0);
        let base_pan = (pm[base + OSC_PAN] + m_pan).clamp(-1.0, 1.0);

        let pos = pm[base + OSC_POS].clamp(0.0, 1.0);
        if o.pos_sm < 0.0 {
            o.pos_sm = pos;
        }
        o.pos_sm += (pos - o.pos_sm) * smooth_coef(n, POS_TAU * sr);
        let pos_f = o.pos_sm * ((table.frames - 1) as f64);
        let f0 = pos_f as usize;
        let f1 = (table.frames - 1).min(f0 + 1);
        o.ft = pos_f - (f0 as f64);

        let cps = freq / sr;
        let max_ratio = 2.0_f64.powf((det.abs() * 50.0) / 1200.0);

        const W_BAND: f64 = 0.07;
        let mip_f = ((cps * max_ratio * wf_mip * 1024.0) / 0.475).log2();
        let mut mip = 0usize;
        let mut mip_blend = 0.0;
        if mip_f > 0.0 {
            mip = (table.mips - 1).min(mip_f.ceil() as usize);
            let over = mip_f - ((mip - 1) as f64);
            if over < W_BAND {
                mip_blend = 1.0 - over / W_BAND;
            }
        }
        let fine_mip = mip.saturating_sub(1);

        o.off0 = (f0 * table.mips + mip) * table.size;
        o.off1 = (f1 * table.mips + mip) * table.size;
        o.off0b = (f0 * table.mips + fine_mip) * table.size;
        o.off1b = (f1 * table.mips + fine_mip) * table.size;
        o.mip_blend = mip_blend;
        o.mask = table.size - 1;
        o.size = table.size;
        o.table = Some(table.clone());
        o.uni = uni;

        if o.cache_uni != (uni as isize)
            || o.cache_det != det
            || o.cache_spr != spr
            || o.cache_blend != blend
            || o.cache_pan != base_pan
        {
            let mut sum_w2 = 0.0;
            for u in 0..uni {
                let sprd = if uni > 1 {
                    (u as f64) / ((uni - 1) as f64) * 2.0 - 1.0
                } else {
                    0.0
                };
                let cents = sprd * det * 50.0;
                let ratio = 2.0_f64.powf(cents / 1200.0);
                o.ratios[u] = ratio;
                let weight = 1.0 - (1.0 - blend) * sprd.abs();
                sum_w2 += weight * weight;
                let pan = (sprd * spr + base_pan).clamp(-1.0, 1.0);
                let a = ((pan + 1.0) * PI) * 0.25;
                o.gl[u] = (a.cos() * weight) as f32;
                o.gr[u] = (a.sin() * weight) as f32;
            }
            o.sum_w2 = sum_w2;
            o.cache_uni = uni as isize;
            o.cache_det = det;
            o.cache_spr = spr;
            o.cache_blend = blend;
            o.cache_pan = base_pan;
        }
        for u in 0..uni {
            o.incs[u] = cps * o.ratios[u] * (table.size as f64);
        }
        let denom = if o.sum_w2 > 0.0 { o.sum_w2 } else { 1.0 };
        o.gain = (level * 0.32) / denom.sqrt();
        o.cinc = cps * (table.size as f64);
        o.mod_ok = true;
        audible
    }

    fn render_mod(o: &mut OscState, out: &mut [f32], n: usize) {
        let Some(tbl) = o.table.as_ref() else {
            out[..n].fill(0.0);
            return;
        };
        let data = &tbl.data;
        let mask = o.mask;
        let size = o.size;
        if data.is_empty() || size == 0 || n == 0 {
            out[..n].fill(0.0);
            return;
        }
        let off0 = o.off0;
        let off1 = o.off1;
        let inv_n = 1.0 / (n as f64);
        let ft1 = o.ft;
        let ft0 = if o.p_mod_off0 == (off0 as isize) {
            o.p_mod_ft
        } else {
            ft1
        };
        let d_ft = (ft1 - ft0) * inv_n;
        let blend = o.mip_blend;
        let fine = blend >= 0.001;
        let off0b = o.off0b;
        let off1b = o.off1b;
        let sz_f = size as f64;
        let inc1 = if o.cinc.is_finite() && o.cinc >= 0.0 && o.cinc < sz_f {
            o.cinc
        } else {
            0.0
        };
        let inc0 = if o.p_cinc > 0.0 && o.p_cinc.is_finite() && o.p_cinc < sz_f {
            o.p_cinc
        } else {
            inc1
        };
        let d_inc = (inc1 - inc0) * inv_n;
        let mut ph = wrap_osc_phase(o.mph, size);
        if !fine {
            for i in 0..n {
                let idx = (ph as usize) & mask;
                let frac = ph - ((ph as usize) as f64);
                let im1 = idx.wrapping_sub(1) & mask;
                let i2 = (idx + 1) & mask;
                let i3 = (idx + 2) & mask;
                let s0 = rd_h(data, off0, im1, idx, i2, i3, frac);
                let s1 = rd_h(data, off1, im1, idx, i2, i3, frac);
                out[i] = (s0 + (ft0 + d_ft * (i as f64)) * (s1 - s0)) as f32;
                ph += inc0 + d_inc * (i as f64);
                if ph >= sz_f {
                    ph -= sz_f;
                }
            }
        } else {
            for i in 0..n {
                let idx = (ph as usize) & mask;
                let frac = ph - ((ph as usize) as f64);
                let im1 = idx.wrapping_sub(1) & mask;
                let i2 = (idx + 1) & mask;
                let i3 = (idx + 2) & mask;
                let ft_n = ft0 + d_ft * (i as f64);
                let sc0 = rd_h(data, off0, im1, idx, i2, i3, frac);
                let sc = sc0 + ft_n * (rd_h(data, off1, im1, idx, i2, i3, frac) - sc0);
                let sf0 = rd_h(data, off0b, im1, idx, i2, i3, frac);
                let sf = sf0 + ft_n * (rd_h(data, off1b, im1, idx, i2, i3, frac) - sf0);
                out[i] = (sc + blend * (sf - sc)) as f32;
                ph += inc0 + d_inc * (i as f64);
                if ph >= sz_f {
                    ph -= sz_f;
                }
            }
        }
        o.mph = wrap_osc_phase(ph, size);
        o.p_cinc = inc1;
        o.p_mod_ft = ft1;
        o.p_mod_off0 = off0 as isize;
    }

    #[inline]
    fn read_frame(o: &OscState, data: &[f32], ph: f64, ft: f64) -> f64 {
        let mask = o.mask;
        let ii = ph as usize;
        let idx = ii & mask;
        let f = ph - (ii as f64);
        let im1 = idx.wrapping_sub(1) & mask;
        let i2 = (idx + 1) & mask;
        let i3 = (idx + 2) & mask;
        let c0 = rd_h(data, o.off0, im1, idx, i2, i3, f);
        let mut s = c0 + ft * (rd_h(data, o.off1, im1, idx, i2, i3, f) - c0);
        if o.mip_blend >= 0.001 {
            let f0 = rd_h(data, o.off0b, im1, idx, i2, i3, f);
            s += o.mip_blend * (f0 + ft * (rd_h(data, o.off1b, im1, idx, i2, i3, f) - f0) - s);
        }
        s
    }

    fn render_osc_warp(o: &mut OscState, tmp_l: &mut [f32], tmp_r: &mut [f32], n: usize, mod_sig: Option<&[f32]>) {
        let Some(tbl) = o.table.clone() else {
            return;
        };
        let data = &tbl.data;
        let mask = o.mask;
        let size = o.size;
        if data.is_empty() || size == 0 || n == 0 {
            return;
        }
        let sz_f = size as f64;
        let inv_n = 1.0 / (n as f64);
        let inv_size = 1.0 / sz_f;
        let rp = o.have_prev && o.p_uni == (o.uni as isize);
        let ft1 = o.ft;
        let ft0 = if rp && o.p_off0 == (o.off0 as isize) {
            o.p_ft
        } else {
            ft1
        };
        let d_ft = (ft1 - ft0) * inv_n;
        let g = o.gain;
        let off0 = o.off0;
        let off1 = o.off1;
        let off0b = o.off0b;
        let off1b = o.off1b;
        let blend = o.mip_blend;
        let fine = blend >= 0.001;
        let mode = o.warp;
        let w1 = o.warp_w;
        let w0 = if rp && o.p_warp == mode { o.p_warp_w } else { w1 };
        let d_w = (w1 - w0) * inv_n;

        for u in 0..o.uni {
            let mut ph = wrap_osc_phase(o.phases[u], size);
            let inc1 = if o.incs[u].is_finite() && o.incs[u] >= 0.0 && o.incs[u] < sz_f {
                o.incs[u]
            } else {
                0.0
            };
            let inc0 = if rp && o.p_incs[u].is_finite() && o.p_incs[u] >= 0.0 && o.p_incs[u] < sz_f {
                o.p_incs[u]
            } else {
                inc1
            };
            let d_inc = (inc1 - inc0) * inv_n;
            let gl1 = (o.gl[u] as f64) * g;
            let gr1 = (o.gr[u] as f64) * g;
            let gl0 = if rp { o.p_gl[u] as f64 } else { gl1 };
            let gr0 = if rp { o.p_gr[u] as f64 } else { gr1 };
            let d_gl = (gl1 - gl0) * inv_n;
            let d_gr = (gr1 - gr0) * inv_n;

            for i in 0..n {
                let w = w0 + d_w * (i as f64);
                let inc = inc0 + d_inc * (i as f64);
                let pn = ph * inv_size;
                let mut q = pn;
                let mut amp = 1.0;
                let mut edge = 0.0;
                let mut xq = 0.0;
                let mod_v = mod_sig.map_or(0.0, |m| m[i] as f64);

                match mode {
                    WARP_SYNC => {
                        q = pn * w;
                        let h = (SYNC_FADE * 0.5 * inc * inv_size).min(0.25);
                        if pn > 1.0 - h {
                            xq = q - w;
                            edge = 0.5 - 0.5 * (PI * (pn - 1.0 + h) / (2.0 * h)).cos();
                        } else if pn < h {
                            xq = q + w;
                            edge = 0.5 + 0.5 * (PI * (pn + h) / (2.0 * h)).cos();
                        }
                    }
                    WARP_SYNCWIN => {
                        q = pn * w;
                        amp = SYNCWIN_GAIN * (0.5 - 0.5 * (2.0 * PI * pn).cos());
                    }
                    WARP_BEND => {
                        if pn < 0.5 {
                            let x = 2.0 * pn;
                            q = (0.5 * x) / (x + w * (1.0 - x));
                        } else {
                            let x = 2.0 - 2.0 * pn;
                            q = 1.0 - (0.5 * x) / (x + w * (1.0 - x));
                        }
                    }
                    WARP_ASYM => q = pn / (pn + w * (1.0 - pn)),
                    WARP_PWM => {
                        if w >= 1.0 - 1e-9 {
                            q = pn;
                        } else {
                            let h = (1.5 * inc * inv_size).min(0.5 * w.min(1.0 - w));
                            if h <= 1e-12 {
                                q = if pn < w { pn / w } else { 1.0 };
                            } else {
                                let inv4hw = 1.0 / (4.0 * h * w);
                                if pn < h {
                                    let t = pn + h;
                                    q = t * t * inv4hw;
                                } else if pn <= w - h {
                                    q = pn / w;
                                } else if pn < w + h {
                                    let t = (w + h) - pn;
                                    q = 1.0 - t * t * inv4hw;
                                } else if pn <= 1.0 - h {
                                    q = 1.0;
                                } else {
                                    let t = pn - (1.0 - h);
                                    q = t * t * inv4hw;
                                }
                            }
                        }
                    }
                    WARP_MIRROR => {
                        let h = (1.5 * inc * inv_size).min(0.5 * w.min(1.0 - w));
                        if h <= 1e-12 {
                            q = if pn < w { pn / w } else { (1.0 - pn) / (1.0 - w) };
                        } else {
                            let s1 = 1.0 / w;
                            let s2 = -1.0 / (1.0 - w);
                            let inv4h = 0.25 / h;
                            if pn < h || pn > 1.0 - h {
                                let t = if pn > 1.0 - h { pn - (1.0 - h) } else { pn + h };
                                q = -h * s2 + (s2 + (s1 - s2) * t * inv4h) * t;
                            } else if pn <= w - h {
                                q = pn * s1;
                            } else if pn < w + h {
                                let t = pn - (w - h);
                                q = (w - h) * s1 + (s1 + (s2 - s1) * t * inv4h) * t;
                            } else {
                                q = (1.0 - pn) * (-s2);
                            }
                        }
                    }
                    WARP_QUANT => q = (pn * w).floor() / w,
                    WARP_FM => q = pn + w * mod_v,
                    WARP_AM => amp = 1.0 - 0.5 * w + 0.5 * w * mod_v,
                    _ => amp = 1.0 - w + w * mod_v,
                }

                let rph = (q - q.floor()) * sz_f;
                let ii = rph as usize;
                let idx = ii & mask;
                let frac = rph - (ii as f64);
                let im1 = idx.wrapping_sub(1) & mask;
                let i2 = (idx + 1) & mask;
                let i3 = (idx + 2) & mask;
                let ft_n = ft0 + d_ft * (i as f64);
                let sc0 = rd_h(data, off0, im1, idx, i2, i3, frac);
                let mut s = sc0 + ft_n * (rd_h(data, off1, im1, idx, i2, i3, frac) - sc0);
                if fine {
                    let sf0 = rd_h(data, off0b, im1, idx, i2, i3, frac);
                    s += blend * (sf0 + ft_n * (rd_h(data, off1b, im1, idx, i2, i3, frac) - sf0) - s);
                }
                if edge > 0.0 {
                    s += (Self::read_frame(o, data, (xq - xq.floor()) * sz_f, ft_n) - s) * edge;
                }
                s *= amp;
                tmp_l[i] += (s * (gl0 + d_gl * (i as f64))) as f32;
                tmp_r[i] += (s * (gr0 + d_gr * (i as f64))) as f32;
                ph += inc;
                if ph >= sz_f {
                    ph -= sz_f;
                }
            }
            o.phases[u] = wrap_osc_phase(ph, size);
            o.p_incs[u] = inc1;
            o.p_gl[u] = gl1 as f32;
            o.p_gr[u] = gr1 as f32;
        }
        o.p_ft = ft1;
        o.p_off0 = o.off0 as isize;
        o.p_uni = o.uni as isize;
        o.p_warp = mode;
        o.p_warp_w = w1;
        o.p_wf = o.wf;
        o.have_prev = true;
    }

    fn render_osc(o: &mut OscState, tmp_l: &mut [f32], tmp_r: &mut [f32], n: usize, mod_sig: Option<&[f32]>) {
        if o.warp != 0 {
            Self::render_osc_warp(o, tmp_l, tmp_r, n, mod_sig);
            return;
        }
        let Some(tbl) = o.table.as_ref() else {
            return;
        };
        let data = &tbl.data;
        let mask = o.mask;
        let size = o.size;
        if data.is_empty() || size == 0 || n == 0 {
            return;
        }
        let sz_f = size as f64;
        let inv_n = 1.0 / (n as f64);
        let rp = o.have_prev && o.p_uni == (o.uni as isize);
        let ft1 = o.ft;
        let ft0 = if rp && o.p_off0 == (o.off0 as isize) {
            o.p_ft
        } else {
            ft1
        };
        let d_ft = (ft1 - ft0) * inv_n;
        let g = o.gain;
        let off0 = o.off0;
        let off1 = o.off1;
        let blend = o.mip_blend;

        for u in 0..o.uni {
            let mut ph = wrap_osc_phase(o.phases[u], size);
            let inc1 = if o.incs[u].is_finite() && o.incs[u] >= 0.0 && o.incs[u] < sz_f {
                o.incs[u]
            } else {
                0.0
            };
            let inc0 = if rp && o.p_incs[u].is_finite() && o.p_incs[u] >= 0.0 && o.p_incs[u] < sz_f {
                o.p_incs[u]
            } else {
                inc1
            };
            let d_inc = (inc1 - inc0) * inv_n;
            let gl1 = (o.gl[u] as f64) * g;
            let gr1 = (o.gr[u] as f64) * g;
            let gl0 = if rp { o.p_gl[u] as f64 } else { gl1 };
            let gr0 = if rp { o.p_gr[u] as f64 } else { gr1 };
            let d_gl = (gl1 - gl0) * inv_n;
            let d_gr = (gr1 - gr0) * inv_n;

            if blend < 0.001 {
                for i in 0..n {
                    let ii = ph as usize;
                    let idx = ii & mask;
                    let frac = ph - (ii as f64);
                    let im1 = idx.wrapping_sub(1) & mask;
                    let i2 = (idx + 1) & mask;
                    let i3 = (idx + 2) & mask;
                    let s0 = rd_h(data, off0, im1, idx, i2, i3, frac);
                    let s1 = rd_h(data, off1, im1, idx, i2, i3, frac);
                    let s = s0 + (ft0 + d_ft * (i as f64)) * (s1 - s0);
                    tmp_l[i] += (s * (gl0 + d_gl * (i as f64))) as f32;
                    tmp_r[i] += (s * (gr0 + d_gr * (i as f64))) as f32;
                    ph += inc0 + d_inc * (i as f64);
                    if ph >= sz_f {
                        ph -= sz_f;
                    }
                }
            } else {
                let off0b = o.off0b;
                let off1b = o.off1b;
                for i in 0..n {
                    let ii = ph as usize;
                    let idx = ii & mask;
                    let frac = ph - (ii as f64);
                    let im1 = idx.wrapping_sub(1) & mask;
                    let i2 = (idx + 1) & mask;
                    let i3 = (idx + 2) & mask;
                    let ft_n = ft0 + d_ft * (i as f64);
                    let sc0 = rd_h(data, off0, im1, idx, i2, i3, frac);
                    let sc1 = rd_h(data, off1, im1, idx, i2, i3, frac);
                    let sc = sc0 + ft_n * (sc1 - sc0);
                    let sf0 = rd_h(data, off0b, im1, idx, i2, i3, frac);
                    let sf1 = rd_h(data, off1b, im1, idx, i2, i3, frac);
                    let sf = sf0 + ft_n * (sf1 - sf0);
                    let s = sc + blend * (sf - sc);
                    tmp_l[i] += (s * (gl0 + d_gl * (i as f64))) as f32;
                    tmp_r[i] += (s * (gr0 + d_gr * (i as f64))) as f32;
                    ph += inc0 + d_inc * (i as f64);
                    if ph >= sz_f {
                        ph -= sz_f;
                    }
                }
            }
            o.phases[u] = wrap_osc_phase(ph, size);
            o.p_incs[u] = inc1;
            o.p_gl[u] = gl1 as f32;
            o.p_gr[u] = gr1 as f32;
        }
        o.p_ft = ft1;
        o.p_off0 = o.off0 as isize;
        o.p_uni = o.uni as isize;
        o.p_warp = 0;
        o.p_wf = 1.0;
        o.have_prev = true;
    }

    #[allow(clippy::too_many_arguments)]
    fn run_filter_section(
        f1_comb_l: &mut [f32],
        f1_comb_r: &mut [f32],
        f1_mask: usize,
        f2_comb_l: &mut [f32],
        f2_comb_r: &mut [f32],
        f2_mask: usize,
        c1: &mut FilterCore,
        c2: &mut FilterCore,
        route: i32,
        f1on: bool,
        f2on: bool,
        write_comb: bool,
        tmp_l: &[f32],
        tmp_r: &[f32],
        b_l: &[f32],
        b_r: &[f32],
        s1_l: &mut [f32],
        s1_r: &mut [f32],
        s2_l: &mut [f32],
        s2_r: &mut [f32],
        n: usize,
        sr: f64,
    ) -> u8 {
        // Return code: 0 = tmp, 1 = s1, 2 = s2
        if route == 2 {
            if f1on {
                run_filter(f1_comb_l, f1_comb_r, f1_mask, c1, write_comb, tmp_l, tmp_r, s1_l, s1_r, n, sr, false);
            }
            if f2on {
                run_filter(f2_comb_l, f2_comb_r, f2_mask, c2, write_comb, b_l, b_r, s2_l, s2_r, n, sr, false);
            }
            for i in 0..n {
                let al = if f1on { s1_l[i] } else { tmp_l[i] };
                let ar = if f1on { s1_r[i] } else { tmp_r[i] };
                let bl = if f2on { s2_l[i] } else { b_l[i] };
                let br = if f2on { s2_r[i] } else { b_r[i] };
                s1_l[i] = al + bl;
                s1_r[i] = ar + br;
            }
            1
        } else if route == 1 {
            let par_engage_os = f1on
                && f2on
                && (c1.drive_mix > 0.0
                    || c1.drive_mix_target > 0.0
                    || c2.drive_mix > 0.0
                    || c2.drive_mix_target > 0.0);
            if f1on {
                run_filter(f1_comb_l, f1_comb_r, f1_mask, c1, write_comb, tmp_l, tmp_r, s1_l, s1_r, n, sr, par_engage_os);
            }
            if f2on {
                run_filter(f2_comb_l, f2_comb_r, f2_mask, c2, write_comb, tmp_l, tmp_r, s2_l, s2_r, n, sr, par_engage_os);
            }
            if f1on && f2on {
                for i in 0..n {
                    s1_l[i] += s2_l[i];
                    s1_r[i] += s2_r[i];
                }
                1
            } else if f1on {
                1
            } else if f2on {
                2
            } else {
                0
            }
        } else {
            if f1on && f2on {
                run_filter(f1_comb_l, f1_comb_r, f1_mask, c1, write_comb, tmp_l, tmp_r, s1_l, s1_r, n, sr, false);
                run_filter(f2_comb_l, f2_comb_r, f2_mask, c2, write_comb, s1_l, s1_r, s2_l, s2_r, n, sr, false);
                2
            } else if f1on {
                run_filter(f1_comb_l, f1_comb_r, f1_mask, c1, write_comb, tmp_l, tmp_r, s1_l, s1_r, n, sr, false);
                1
            } else if f2on {
                run_filter(f2_comb_l, f2_comb_r, f2_mask, c2, write_comb, tmp_l, tmp_r, s2_l, s2_r, n, sr, false);
                2
            } else {
                0
            }
        }
    }

    fn render_voice(&mut self, vi: usize, out_l: &mut [f32], out_r: &mut [f32], n: usize) {
        let gl = self.p[MASTER_GLIDE] as f64;
        if gl > 0.001 {
            let c = 1.0 - (-(n as f64) / (gl * 0.3 * self.sr + 1.0)).exp();
            let v = &mut self.voices[vi];
            v.pitch += ((v.note as f64) - v.pitch) * c;
        } else {
            self.voices[vi].pitch = self.voices[vi].note as f64;
        }

        let os1 = self.p[lfox_base(1) + LFOX_ONESHOT] > 0.5;
        let os2 = self.p[lfox_base(2) + LFOX_ONESHOT] > 0.5;
        let os3 = self.p[lfox_base(3) + LFOX_ONESHOT] > 0.5;
        let os4 = self.p[lfox_base(4) + LFOX_ONESHOT] > 0.5;
        let rt1 = os1 || self.p[LFO1_BASE + LFO_RETRIG] != 0.0;
        let rt2 = os2 || self.p[LFO2_BASE + LFO_RETRIG] != 0.0;
        let rt3 = os3 || self.p[LFO3_BASE + LFO_RETRIG] != 0.0;
        let rt4 = os4 || self.p[LFO4_BASE + LFO_RETRIG] != 0.0;

        let l1 = self.lfo_shape_val(0, if rt1 { &self.voices[vi].lfo1 } else { &self.g_lfo1 }, LFO1_BASE)
            * self.voices[vi].lfo1.rise_gain(self.p[LFO1_BASE + LFO_RISE] as f64, self.sr);
        let l2 = self.lfo_shape_val(1, if rt2 { &self.voices[vi].lfo2 } else { &self.g_lfo2 }, LFO2_BASE)
            * self.voices[vi].lfo2.rise_gain(self.p[LFO2_BASE + LFO_RISE] as f64, self.sr);
        let l3 = self.lfo_shape_val(2, if rt3 { &self.voices[vi].lfo3 } else { &self.g_lfo3 }, LFO3_BASE)
            * self.voices[vi].lfo3.rise_gain(self.p[LFO3_BASE + LFO_RISE] as f64, self.sr);
        let l4 = self.lfo_shape_val(3, if rt4 { &self.voices[vi].lfo4 } else { &self.g_lfo4 }, LFO4_BASE)
            * self.voices[vi].lfo4.rise_gain(self.p[LFO4_BASE + LFO_RISE] as f64, self.sr);

        let e2 = self.voices[vi].mod_env.level;
        let voice_srcs = [
            0.0,
            l1,
            l2,
            e2,
            self.voices[vi].vel,
            ((self.voices[vi].note - 60) as f64) / 24.0,
            l3,
            l4,
            self.voices[vi].mod_env2.level,
            self.p[MACRO1] as f64,
            self.p[MACRO2] as f64,
            self.p[MACRO3] as f64,
            self.p[MACRO4] as f64,
            self.p[PERF_MODWHEEL] as f64,
            self.p[PERF_AFTERTOUCH] as f64,
            self.voices[vi].rand,
        ];
        self.srcs = voice_srcs;
        self.eval_routes(&voice_srcs);
        let m_pitch = self.m_pitch;
        let m_amp = self.m_amp;
        let m_pan = self.m_pan;

        for (i, &val) in self.p.iter().enumerate() {
            self.pm[i] = val as f64;
        }
        let infos = param_infos();
        for p_idx in 0..NUM_PARAMS {
            let x = self.mod_accum[p_idx];
            if x == 0.0 {
                continue;
            }
            if p_idx == FILTER1_BASE + FLT_CUTOFF || p_idx == FILTER2_BASE + FLT_CUTOFF {
                continue;
            }
            let d = &infos[p_idx];
            if d.curve == Curve::Log {
                self.pm[p_idx] = (self.p[p_idx] as f64) * 2.0_f64.powf(x * 5.0);
            } else if d.curve == Curve::Lin {
                self.pm[p_idx] = (self.p[p_idx] as f64) + x * ((d.max as f64) - (d.min as f64));
            }
        }

        // Envelopes
        {
            const ENV_BASES: [usize; 3] = [ENV1_BASE, ENV2_BASE, ENV3_BASE];
            for k in 0..3 {
                let b = ENV_BASES[k];
                let x = envx_base(k + 1);
                let a = self.pm[b].clamp(infos[b].min as f64, infos[b].max as f64);
                let d = self.pm[b + 1].clamp(infos[b + 1].min as f64, infos[b + 1].max as f64);
                let r = self.pm[b + 3].clamp(infos[b + 3].min as f64, infos[b + 3].max as f64);
                let sus = self.p[b + 2] as f64;
                let model = self.p[x + ENVX_MODEL] as i32;
                let hold = self.p[x + ENVX_HOLD] as f64;
                let ac = self.p[x + ENVX_AC] as f64;
                let dc = self.p[x + ENVX_DC] as f64;
                let rc = self.p[x + ENVX_RC] as f64;
                let env = match k {
                    0 => &mut self.voices[vi].amp_env,
                    1 => &mut self.voices[vi].mod_env,
                    _ => &mut self.voices[vi].mod_env2,
                };
                env.set(a, d, sus, r, self.sr);
                env.set_model(model, a, d, r, hold, ac, dc, rc, self.sr);
            }
        }

        let route = self.p[FILTER_ROUTE] as i32;
        let split = route == 2;
        self.tmp_l[..n].fill(0.0);
        self.tmp_r[..n].fill(0.0);
        if split {
            self.b_l[..n].fill(0.0);
            self.b_r[..n].fill(0.0);
        }

        let xf_len = self.xf_samples();
        // oscSwitch A & B
        {
            let ti_a = self.p[OSCA_BASE + OSC_TABLE] as isize;
            let on_a = self.p[OSCA_BASE + OSC_ON] >= 0.5;
            let wsel_a = self.p[OSCA_WARP] as isize;
            let next_a = if ti_a >= 0 && (ti_a as usize) < self.tables.len() {
                Some(&self.tables[ti_a as usize])
            } else {
                None
            };
            let v = &mut self.voices[vi];
            let changed_a = v.o_a.table_idx >= 0
                && (ti_a != v.o_a.table_idx
                    || on_a != v.o_a.was_on
                    || wsel_a != v.o_a.warp_sel
                    || (on_a
                        && match (&v.o_a.table, next_a) {
                            (Some(a), Some(b)) => !std::sync::Arc::ptr_eq(a, b),
                            (None, None) => false,
                            _ => true,
                        }));
            if changed_a {
                v.old_a = v.o_a.clone();
                if !v.o_a.was_on || !v.o_a.have_prev || v.o_a.table.is_none() {
                    v.old_a.table = None;
                }
                v.a_xf_remain = xf_len;
                v.a_xf_len = xf_len;
            }
            v.o_a.table_idx = ti_a;
            v.o_a.was_on = on_a;
            v.o_a.warp_sel = wsel_a;

            let ti_b = self.p[OSCB_BASE + OSC_TABLE] as isize;
            let on_b = self.p[OSCB_BASE + OSC_ON] >= 0.5;
            let wsel_b = self.p[OSCB_WARP] as isize;
            let next_b = if ti_b >= 0 && (ti_b as usize) < self.tables.len() {
                Some(&self.tables[ti_b as usize])
            } else {
                None
            };
            let changed_b = v.o_b.table_idx >= 0
                && (ti_b != v.o_b.table_idx
                    || on_b != v.o_b.was_on
                    || wsel_b != v.o_b.warp_sel
                    || (on_b
                        && match (&v.o_b.table, next_b) {
                            (Some(a), Some(b)) => !std::sync::Arc::ptr_eq(a, b),
                            (None, None) => false,
                            _ => true,
                        }));
            if changed_b {
                v.old_b = v.o_b.clone();
                if !v.o_b.was_on || !v.o_b.have_prev || v.o_b.table.is_none() {
                    v.old_b.table = None;
                }
                v.b_xf_remain = xf_len;
                v.b_xf_len = xf_len;
            }
            v.o_b.table_idx = ti_b;
            v.o_b.was_on = on_b;
            v.o_b.warp_sel = wsel_b;
        }

        let v_pitch = self.voices[vi].pitch;
        let mut a_on = Self::setup_osc(
            &mut self.voices[vi].o_a,
            &self.p,
            &self.pm,
            &self.tables,
            self.sr,
            self.bend,
            v_pitch,
            OSCA_BASE,
            OSCA_WARP,
            OSCB_BASE,
            m_pitch,
            m_pan,
            n,
            (self.p[OSCB_WARP] as i32) >= WARP_FM,
        );
        let mut b_on = Self::setup_osc(
            &mut self.voices[vi].o_b,
            &self.p,
            &self.pm,
            &self.tables,
            self.sr,
            self.bend,
            v_pitch,
            OSCB_BASE,
            OSCB_WARP,
            OSCA_BASE,
            m_pitch,
            m_pan,
            n,
            (self.p[OSCA_WARP] as i32) >= WARP_FM,
        );

        let mut has_mod_a = false;
        let mut has_mod_b = false;
        if a_on && self.voices[vi].o_a.warp >= WARP_FM {
            if self.voices[vi].o_b.mod_ok {
                Self::render_mod(&mut self.voices[vi].o_b, &mut self.mod_for_a, n);
                has_mod_a = true;
            } else {
                self.voices[vi].o_a.warp = 0;
            }
        }
        if b_on && self.voices[vi].o_b.warp >= WARP_FM {
            if self.voices[vi].o_a.mod_ok {
                Self::render_mod(&mut self.voices[vi].o_a, &mut self.mod_for_b, n);
                has_mod_b = true;
            } else {
                self.voices[vi].o_b.warp = 0;
            }
        }

        // Render Osc A
        {
            let mod_a = if has_mod_a { Some(&self.mod_for_a[..n]) } else { None };
            let v = &mut self.voices[vi];
            if v.a_xf_remain > 0 {
                let t0 = 1.0 - (v.a_xf_remain as f64) / (v.a_xf_len as f64);
                let t1 = (1.0 - ((v.a_xf_remain.saturating_sub(n)) as f64) / (v.a_xf_len as f64)).min(1.0);
                if a_on {
                    self.x_l[..n].fill(0.0);
                    self.x_r[..n].fill(0.0);
                    Self::render_osc(&mut v.o_a, &mut self.x_l, &mut self.x_r, n, mod_a);
                    let a0 = (t0 * PI * 0.5).sin();
                    let a1 = (t1 * PI * 0.5).sin();
                    let d = (a1 - a0) / (n as f64);
                    for i in 0..n {
                        let g = a0 + d * (i as f64);
                        self.tmp_l[i] += ((self.x_l[i] as f64) * g) as f32;
                        self.tmp_r[i] += ((self.x_r[i] as f64) * g) as f32;
                    }
                } else {
                    v.o_a.have_prev = false;
                }
                if v.old_a.table.is_some() {
                    self.x_l[..n].fill(0.0);
                    self.x_r[..n].fill(0.0);
                    if v.old_a.warp >= WARP_FM && mod_a.is_none() {
                        v.old_a.warp = 0;
                    }
                    Self::render_osc(&mut v.old_a, &mut self.x_l, &mut self.x_r, n, mod_a);
                    let a0 = (t0 * PI * 0.5).cos();
                    let a1 = (t1 * PI * 0.5).cos();
                    let d = (a1 - a0) / (n as f64);
                    for i in 0..n {
                        let g = a0 + d * (i as f64);
                        self.tmp_l[i] += ((self.x_l[i] as f64) * g) as f32;
                        self.tmp_r[i] += ((self.x_r[i] as f64) * g) as f32;
                    }
                }
                v.a_xf_remain = v.a_xf_remain.saturating_sub(n);
                if v.a_xf_remain == 0 {
                    v.old_a.table = None;
                }
            } else if a_on {
                Self::render_osc(&mut v.o_a, &mut self.tmp_l, &mut self.tmp_r, n, mod_a);
            } else {
                v.o_a.have_prev = false;
            }
            if !a_on {
                v.o_a.table = None;
            }
        }

        // Render Osc B
        {
            let mod_b = if has_mod_b { Some(&self.mod_for_b[..n]) } else { None };
            let v = &mut self.voices[vi];
            let (dst_l, dst_r) = if split {
                (&mut self.b_l[..n], &mut self.b_r[..n])
            } else {
                (&mut self.tmp_l[..n], &mut self.tmp_r[..n])
            };
            if v.b_xf_remain > 0 {
                let t0 = 1.0 - (v.b_xf_remain as f64) / (v.b_xf_len as f64);
                let t1 = (1.0 - ((v.b_xf_remain.saturating_sub(n)) as f64) / (v.b_xf_len as f64)).min(1.0);
                if b_on {
                    self.x_l[..n].fill(0.0);
                    self.x_r[..n].fill(0.0);
                    Self::render_osc(&mut v.o_b, &mut self.x_l, &mut self.x_r, n, mod_b);
                    let a0 = (t0 * PI * 0.5).sin();
                    let a1 = (t1 * PI * 0.5).sin();
                    let d = (a1 - a0) / (n as f64);
                    for i in 0..n {
                        let g = a0 + d * (i as f64);
                        dst_l[i] += ((self.x_l[i] as f64) * g) as f32;
                        dst_r[i] += ((self.x_r[i] as f64) * g) as f32;
                    }
                } else {
                    v.o_b.have_prev = false;
                }
                if v.old_b.table.is_some() {
                    self.x_l[..n].fill(0.0);
                    self.x_r[..n].fill(0.0);
                    if v.old_b.warp >= WARP_FM && mod_b.is_none() {
                        v.old_b.warp = 0;
                    }
                    Self::render_osc(&mut v.old_b, &mut self.x_l, &mut self.x_r, n, mod_b);
                    let a0 = (t0 * PI * 0.5).cos();
                    let a1 = (t1 * PI * 0.5).cos();
                    let d = (a1 - a0) / (n as f64);
                    for i in 0..n {
                        let g = a0 + d * (i as f64);
                        dst_l[i] += ((self.x_l[i] as f64) * g) as f32;
                        dst_r[i] += ((self.x_r[i] as f64) * g) as f32;
                    }
                }
                v.b_xf_remain = v.b_xf_remain.saturating_sub(n);
                if v.b_xf_remain == 0 {
                    v.old_b.table = None;
                }
            } else if b_on {
                Self::render_osc(&mut v.o_b, dst_l, dst_r, n, mod_b);
            } else {
                v.o_b.have_prev = false;
            }
            if !b_on {
                v.o_b.table = None;
            }
        }
        let _ = (&mut a_on, &mut b_on);

        // Sub oscillator
        {
            let sub_on_target = if self.p[SUB_ON] > 0.5 { 1.0 } else { 0.0 };
            let v = &mut self.voices[vi];
            if v.sub_on_sm < 0.0 {
                v.sub_on_sm = sub_on_target;
            }
            if sub_on_target > 0.5 || v.sub_on_sm > 1e-6 {
                let lvl = self.pm[SUB_LEVEL] * self.pm[SUB_LEVEL] * 0.3;
                if lvl > 1e-6 {
                    let sf = 440.0
                        * 2.0_f64.powf(
                            (v.pitch + self.bend + (self.p[SUB_OCT] as f64) * 12.0 + m_pitch * 12.0 - 69.0)
                                / 12.0,
                        );
                    let inc1 = sf / self.sr;
                    if inc1 > 0.0 && inc1 < 0.45 {
                        let inc0 = if v.sub_inc_prev > 0.0 && v.sub_inc_prev < 0.45 {
                            v.sub_inc_prev
                        } else {
                            inc1
                        };
                        let d_inc = (inc1 - inc0) / (n as f64);
                        let mut ph = v.sub_phase;
                        let shape = self.p[SUB_SHAPE] as i32;
                        if v.sub_shape_prev >= 0 && shape != v.sub_shape_prev {
                            v.sub_shape_old = v.sub_shape_prev;
                            v.sub_xf_remain = xf_len;
                            v.sub_xf_len = xf_len;
                        }
                        v.sub_shape_prev = shape;
                        let shape_old = v.sub_shape_old;
                        let fade = v.sub_xf_remain > 0 && shape_old >= 0;
                        let (mut g_n, mut g_o, mut d_gn, mut d_go) = (1.0, 0.0, 0.0, 0.0);
                        if fade {
                            let t0 = 1.0 - (v.sub_xf_remain as f64) / (v.sub_xf_len as f64);
                            let t1 = (1.0 - ((v.sub_xf_remain.saturating_sub(n)) as f64) / (v.sub_xf_len as f64)).min(1.0);
                            g_n = (t0 * PI * 0.5).sin();
                            g_o = (t0 * PI * 0.5).cos();
                            d_gn = ((t1 * PI * 0.5).sin() - g_n) / (n as f64);
                            d_go = ((t1 * PI * 0.5).cos() - g_o) / (n as f64);
                        }
                        let sq_tbl = sub_square_table();
                        let sin_tbl = sub_sine_table();
                        let sq_mip = sub_square_mip(inc0.max(inc1));
                        let mut on_g = v.sub_on_sm;
                        let step = self.on_ramp_step;
                        for i in 0..n {
                            if on_g < sub_on_target {
                                on_g = sub_on_target.min(on_g + step);
                            } else if on_g > sub_on_target {
                                on_g = sub_on_target.max(on_g - step);
                            }
                            let inc = inc0 + d_inc * (i as f64);
                            let mut s = if shape == 1 {
                                sub_square_read(sq_tbl, &sq_mip, ph) * 0.7
                            } else {
                                sub_sine_read(sin_tbl, ph)
                            };
                            if fade {
                                let s_old = if shape_old == 1 {
                                    sub_square_read(sq_tbl, &sq_mip, ph) * 0.7
                                } else {
                                    sub_sine_read(sin_tbl, ph)
                                };
                                s = s * (g_n + d_gn * (i as f64)) + s_old * (g_o + d_go * (i as f64));
                            }
                            let o = (s * lvl * on_g) as f32;
                            self.tmp_l[i] += o;
                            self.tmp_r[i] += o;
                            ph += inc;
                            if ph >= 1.0 {
                                ph -= 1.0;
                            }
                        }
                        v.sub_on_sm = on_g;
                        if fade {
                            v.sub_xf_remain = v.sub_xf_remain.saturating_sub(n);
                        }
                        v.sub_phase = ph;
                        v.sub_inc_prev = inc1;
                    } else {
                        v.sub_inc_prev = -1.0;
                        v.sub_on_sm = sub_on_target;
                    }
                } else {
                    v.sub_on_sm = sub_on_target;
                }
            }
        }

        // Noise
        {
            let noise_on_target = if self.p[NOISE_ON] > 0.5 { 1.0 } else { 0.0 };
            let v = &mut self.voices[vi];
            if v.noise_on_sm < 0.0 {
                v.noise_on_sm = noise_on_target;
            }
            if noise_on_target > 0.5 || v.noise_on_sm > 1e-6 {
                let lvl = self.pm[NOISE_LEVEL] * self.pm[NOISE_LEVEL] * 0.35;
                if lvl > 1e-6 {
                    let mut on_g = v.noise_on_sm;
                    let step = self.on_ramp_step;
                    if (self.p[NOISE_TYPE] as i32) == 1 {
                        let b = &mut v.pb;
                        let pink_scale = self.pink_out_scale;
                        for i in 0..n {
                            if on_g < noise_on_target {
                                on_g = noise_on_target.min(on_g + step);
                            } else if on_g > noise_on_target {
                                on_g = noise_on_target.max(on_g - step);
                            }
                            let w = (self.rng.next() as f64) * 2.0 - 1.0;
                            b[0] = self.pink_p[0] * b[0] + w * self.pink_g[0];
                            b[1] = self.pink_p[1] * b[1] + w * self.pink_g[1];
                            b[2] = self.pink_p[2] * b[2] + w * self.pink_g[2];
                            b[3] = self.pink_p[3] * b[3] + w * self.pink_g[3];
                            b[4] = self.pink_p[4] * b[4] + w * self.pink_g[4];
                            b[5] = -self.pink_p[5] * b[5] - w * self.pink_g[5];
                            let pink = (b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362) * pink_scale;
                            b[6] = w * 0.115926;
                            let o = (pink * lvl * on_g) as f32;
                            self.tmp_l[i] += o;
                            self.tmp_r[i] += o;
                        }
                        for j in 0..7 {
                            b[j] = flush_state(b[j]);
                        }
                    } else {
                        for i in 0..n {
                            if on_g < noise_on_target {
                                on_g = noise_on_target.min(on_g + step);
                            } else if on_g > noise_on_target {
                                on_g = noise_on_target.max(on_g - step);
                            }
                            let w = (self.rng.next() as f64) * 2.0 - 1.0;
                            let o = (w * lvl * on_g) as f32;
                            self.tmp_l[i] += o;
                            self.tmp_r[i] += o;
                        }
                    }
                    v.noise_on_sm = on_g;
                } else {
                    v.noise_on_sm = noise_on_target;
                }
            }
        }

        // Per-voice filters
        let f1on = self.p[FILTER1_BASE + FLT_ON] > 0.5;
        let f2on = self.p[FILTER2_BASE + FLT_ON] > 0.5;
        let ft1 = self.p[FILTER1_BASE + FLT_TYPE] as i32;
        let ft2 = self.p[FILTER2_BASE + FLT_TYPE] as i32;
        {
            let v = &mut self.voices[vi];
            if v.f_have
                && (route != v.f_route
                    || f1on != v.f_on1
                    || f2on != v.f_on2
                    || ft1 != v.f1.c.ftype
                    || ft2 != v.f2.c.ftype)
            {
                v.f1.old = v.f1.c;
                v.f2.old = v.f2.c;
                v.o_route = v.f_route;
                v.o_on1 = v.f_on1;
                v.o_on2 = v.f_on2;
                v.f_xf_remain = xf_len;
                v.f_xf_len = xf_len;
            }
            v.f_route = route;
            v.f_on1 = f1on;
            v.f_on2 = f2on;
            v.f_have = true;

            let cut_coef = smooth_coef(n, CUT_TAU * self.sr);
            if f1on {
                setup_filter(
                    &mut v.f1.c,
                    FILTER1_BASE,
                    ft1,
                    self.p[FILTER1_BASE + FLT_CUTOFF] as f64,
                    v.note,
                    e2,
                    self.mod_accum[FILTER1_BASE + FLT_CUTOFF],
                    &self.pm,
                    self.sr,
                    cut_coef,
                    self.comb_capacity,
                );
            }
            if f2on {
                setup_filter(
                    &mut v.f2.c,
                    FILTER2_BASE,
                    ft2,
                    self.p[FILTER2_BASE + FLT_CUTOFF] as f64,
                    v.note,
                    e2,
                    self.mod_accum[FILTER2_BASE + FLT_CUTOFF],
                    &self.pm,
                    self.sr,
                    cut_coef,
                    self.comb_capacity,
                );
            }
        }

        let v = &mut self.voices[vi];
        let out_sel = if v.f_xf_remain > 0 {
            let p_sel = Self::run_filter_section(
                &mut v.f1.comb_l,
                &mut v.f1.comb_r,
                v.f1.comb_mask,
                &mut v.f2.comb_l,
                &mut v.f2.comb_r,
                v.f2.comb_mask,
                &mut v.f1.old,
                &mut v.f2.old,
                v.o_route,
                v.o_on1,
                v.o_on2,
                false,
                &self.tmp_l,
                &self.tmp_r,
                &self.b_l,
                &self.b_r,
                &mut self.g1_l,
                &mut self.g1_r,
                &mut self.g2_l,
                &mut self.g2_r,
                n,
                self.sr,
            );
            let o_sel = Self::run_filter_section(
                &mut v.f1.comb_l,
                &mut v.f1.comb_r,
                v.f1.comb_mask,
                &mut v.f2.comb_l,
                &mut v.f2.comb_r,
                v.f2.comb_mask,
                &mut v.f1.c,
                &mut v.f2.c,
                route,
                f1on,
                f2on,
                true,
                &self.tmp_l,
                &self.tmp_r,
                &self.b_l,
                &self.b_r,
                &mut self.f1_l,
                &mut self.f1_r,
                &mut self.f2_l,
                &mut self.f2_r,
                n,
                self.sr,
            );
            let t0 = 1.0 - (v.f_xf_remain as f64) / (v.f_xf_len as f64);
            let t1 = (1.0 - ((v.f_xf_remain.saturating_sub(n)) as f64) / (v.f_xf_len as f64)).min(1.0);
            let g_n0 = (t0 * PI * 0.5).sin();
            let g_o0 = (t0 * PI * 0.5).cos();
            let d_n = ((t1 * PI * 0.5).sin() - g_n0) / (n as f64);
            let d_o = ((t1 * PI * 0.5).cos() - g_o0) / (n as f64);
            if !(p_sel == 0 && o_sel == 0) {
                for i in 0..n {
                    let g_n = g_n0 + d_n * (i as f64);
                    let g_o = g_o0 + d_o * (i as f64);
                    let (pl, pr) = match p_sel {
                        1 => (self.g1_l[i], self.g1_r[i]),
                        2 => (self.g2_l[i], self.g2_r[i]),
                        _ => (self.tmp_l[i], self.tmp_r[i]),
                    };
                    match o_sel {
                        1 => {
                            self.f1_l[i] = ((self.f1_l[i] as f64) * g_n + (pl as f64) * g_o) as f32;
                            self.f1_r[i] = ((self.f1_r[i] as f64) * g_n + (pr as f64) * g_o) as f32;
                        }
                        2 => {
                            self.f2_l[i] = ((self.f2_l[i] as f64) * g_n + (pl as f64) * g_o) as f32;
                            self.f2_r[i] = ((self.f2_r[i] as f64) * g_n + (pr as f64) * g_o) as f32;
                        }
                        _ => {
                            self.tmp_l[i] = ((self.tmp_l[i] as f64) * g_n + (pl as f64) * g_o) as f32;
                            self.tmp_r[i] = ((self.tmp_r[i] as f64) * g_n + (pr as f64) * g_o) as f32;
                        }
                    }
                }
            }
            v.f_xf_remain = v.f_xf_remain.saturating_sub(n);
            o_sel
        } else {
            Self::run_filter_section(
                &mut v.f1.comb_l,
                &mut v.f1.comb_r,
                v.f1.comb_mask,
                &mut v.f2.comb_l,
                &mut v.f2.comb_r,
                v.f2.comb_mask,
                &mut v.f1.c,
                &mut v.f2.c,
                route,
                f1on,
                f2on,
                true,
                &self.tmp_l,
                &self.tmp_r,
                &self.b_l,
                &self.b_r,
                &mut self.f1_l,
                &mut self.f1_r,
                &mut self.f2_l,
                &mut self.f2_r,
                n,
                self.sr,
            )
        };

        let (o_l, o_r): (&[f32], &[f32]) = match out_sel {
            1 => (&self.f1_l[..n], &self.f1_r[..n]),
            2 => (&self.f2_l[..n], &self.f2_r[..n]),
            _ => (&self.tmp_l[..n], &self.tmp_r[..n]),
        };

        let amp_factor = (1.0 + m_amp).clamp(0.0, 2.0);
        let af0 = if v.amp_fac_prev >= 0.0 {
            v.amp_fac_prev
        } else {
            amp_factor
        };
        let d_af = (amp_factor - af0) / (n as f64);
        let slew_k = self.slew_k;
        let vel_k = self.vel_k;
        let dc_r = self.dc_r;
        if v.vel_sm < 0.0 {
            v.vel_sm = v.vel_gain;
        }
        for i in 0..n {
            let sl = o_l[i] as f64;
            let sr_s = o_r[i] as f64;
            let y_l = sl - v.dcx_l + dc_r * v.dcy_l;
            let y_r = sr_s - v.dcx_r + dc_r * v.dcy_r;
            v.dcx_l = sl;
            v.dcy_l = y_l;
            v.dcx_r = sr_s;
            v.dcy_r = y_r;
            v.amp_sm += (v.amp_env.process() - v.amp_sm) * slew_k;
            v.vel_sm += (v.vel_gain - v.vel_sm) * vel_k;
            let amp = v.amp_sm * v.vel_sm * (af0 + d_af * (i as f64));
            out_l[i] += (y_l * amp) as f32;
            out_r[i] += (y_r * amp) as f32;
        }
        v.dcy_l = flush_state(v.dcy_l);
        v.dcy_r = flush_state(v.dcy_r);
        v.amp_sm = flush_state(v.amp_sm);
        v.amp_fac_prev = amp_factor;

        let rate_mul = |base: usize| -> f64 {
            let x = self.mod_accum[base + LFO_RATE];
            if x == 0.0 {
                1.0
            } else {
                2.0_f64.powf(x * 5.0)
            }
        };
        let r1 = self.lfo_hz(LFO1_BASE) * rate_mul(LFO1_BASE);
        let r2 = self.lfo_hz(LFO2_BASE) * rate_mul(LFO2_BASE);
        let r3 = self.lfo_hz(LFO3_BASE) * rate_mul(LFO3_BASE);
        let r4 = self.lfo_hz(LFO4_BASE) * rate_mul(LFO4_BASE);
        let v = &mut self.voices[vi];
        v.lfo1.advance(r1, n, self.sr, os1, &mut self.rng);
        v.lfo2.advance(r2, n, self.sr, os2, &mut self.rng);
        v.lfo3.advance(r3, n, self.sr, os3, &mut self.mod_rng);
        v.lfo4.advance(r4, n, self.sr, os4, &mut self.mod_rng);
        v.mod_env.process_block(n);
        v.mod_env2.process_block(n);
    }

    fn snapshot_viz_mod(&mut self) {
        for d in 1..NUM_MOD_DESTS {
            let t = dst_target(d as i32);
            self.viz_mod[d] = if t >= 0 {
                self.mod_accum[t as usize]
            } else {
                0.0
            };
        }
        self.viz_mod_any = self.mod_any_route;
        self.viz_srcs = self.srcs;
    }

    fn render_block(&mut self, l: &mut [f32], r: &mut [f32], n: usize, ppq_chunk: f64) {
        l[..n].fill(0.0);
        r[..n].fill(0.0);

        Self::update_global_lfo(
            &mut self.g_lfo1, &self.p, self.bpm, self.playing, self.sr, &mut self.rng, LFO1_BASE, ppq_chunk, n, self.g_rate[0],
        );
        Self::update_global_lfo(
            &mut self.g_lfo2, &self.p, self.bpm, self.playing, self.sr, &mut self.rng, LFO2_BASE, ppq_chunk, n, self.g_rate[1],
        );
        Self::update_global_lfo(
            &mut self.g_lfo3, &self.p, self.bpm, self.playing, self.sr, &mut self.mod_rng, LFO3_BASE, ppq_chunk, n, self.g_rate[2],
        );
        Self::update_global_lfo(
            &mut self.g_lfo4, &self.p, self.bpm, self.playing, self.sr, &mut self.mod_rng, LFO4_BASE, ppq_chunk, n, self.g_rate[3],
        );

        const LFO_BASES: [usize; 4] = [LFO1_BASE, LFO2_BASE, LFO3_BASE, LFO4_BASE];
        let xf_len = self.xf_samples();
        for i in 0..4 {
            if self.lfo_xf_remain[i] > 0 {
                continue;
            }
            let shape = self.p[LFO_BASES[i] + LFO_SHAPE] as i32;
            if self.lfo_shape_prev[i] >= 0 && shape != self.lfo_shape_prev[i] {
                self.lfo_xf_remain[i] = xf_len;
                self.lfo_xf_len[i] = xf_len;
            } else {
                self.lfo_shape_prev[i] = shape;
            }
        }

        let mut act = 0usize;
        let mut viz_set = false;
        let ra = self.phase_rand(OSCA_WARP, OSCA_BASE);
        let rb = self.phase_rand(OSCB_WARP, OSCB_BASE);

        for vi in 0..NVOICES {
            if !self.voices[vi].active() && self.voices[vi].has_pending {
                self.voices[vi].has_pending = false;
                let pn = self.voices[vi].pend_note;
                let pv = self.voices[vi].pend_vel;
                let ps = self.voices[vi].pend_start;
                let clk = self.clock;
                self.clock += 1;
                self.voices[vi].note_on(pn, pv, ps, clk, &mut self.rng, &mut self.mod_rng, ra, rb);
            }
            if !self.voices[vi].active() {
                self.voices[vi].o_a.table = None;
                self.voices[vi].o_b.table = None;
                self.voices[vi].old_a.table = None;
                self.voices[vi].old_b.table = None;
                continue;
            }
            self.render_voice(vi, l, r, n);
            if self.voices[vi].gate || !viz_set {
                self.viz_a = self.voices[vi].o_a.pos_sm;
                self.viz_b = self.voices[vi].o_b.pos_sm;
                self.viz_cut[0] = self.voices[vi].f1.c.cut_sm;
                self.viz_cut[1] = self.voices[vi].f2.c.cut_sm;
                viz_set = true;
                self.snapshot_viz_mod();
            }
            act += 1;
        }
        self.viz_active = act;
        self.update_global_mods(act);
        if act == 0 {
            self.viz_cut = [-1.0; 2];
            self.viz_a = -1.0;
            self.viz_b = -1.0;
            self.viz_mod_any = false;
        }
        for i in 0..4 {
            if self.lfo_xf_remain[i] == 0 {
                continue;
            }
            self.lfo_xf_remain[i] = self.lfo_xf_remain[i].saturating_sub(n);
            if self.lfo_xf_remain[i] == 0 {
                self.lfo_shape_prev[i] = self.p[LFO_BASES[i] + LFO_SHAPE] as i32;
            }
        }
    }

    pub fn render(&mut self, l: &mut [f32], r: &mut [f32], n: usize) {
        self.begin_param_ramp();
        let beats_per_sample = (self.bpm / 60.0) / self.sr;
        let mut off = 0usize;
        while off < n {
            let run = CHUNK_MAX.min(n - off);
            let chunk_ppq = self.ppq + (off as f64) * beats_per_sample;
            self.smooth_params_step(run);
            self.render_block(&mut l[off..off + run], &mut r[off..off + run], run, chunk_ppq);
            off += run;
        }
        if self.playing {
            self.ppq += (n as f64) * beats_per_sample;
        }
    }
}
