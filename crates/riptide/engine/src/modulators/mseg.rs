// SPDX-License-Identifier: GPL-3.0-or-later
//! Multi-segment envelope evaluation: port of Surge XT `dsp/modulators/MSEGModulationHelper.cpp`
//! (`rebuildCache`, `valueAt`, `timeToSegment`, curve evaluators).
//! Surge XT, GPL-3.0-or-later, (c) Surge Synth Team.
//!
//! [`MsegModel`] is the runtime form of a patch [`Mseg`]: segments plus the cached timing Surge
//! keeps inside `MSEGStorage`. Build it once per patch load with [`MsegModel::from_patch`].
use alloc::vec::Vec;
use symp_riptide_core::bb::rng::SurgeRng;
use symp_riptide_core::patchdata::{Mseg, MsegSegment};
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub const LINEAR: i32 = 1;
pub const QUAD_BEZIER: i32 = 2;
pub const SCURVE: i32 = 3;
pub const SINE: i32 = 4;
pub const STAIRS: i32 = 5;
pub const BROWNIAN: i32 = 6;
pub const SQUARE: i32 = 7;
pub const TRIANGLE: i32 = 8;
pub const HOLD: i32 = 9;
pub const SAWTOOTH: i32 = 10;
pub const NONE: i32 = 11;
pub const BUMP: i32 = 12;
pub const SMOOTH_STAIRS: i32 = 13;
pub const RATCHET_1: i32 = 14;
pub const RATCHET_8: i32 = 21;

const UNSET: i32 = Mseg::LOOP_POINT_UNSET;
const MINIMUM_DURATION: f32 = 0.0;
const MAX_MSEGS: usize = symp_riptide_core::consts::MAX_MSEGS;

#[derive(Clone, Debug)]
pub struct MsegModel {
    pub segments: Vec<MsegSegment>,
    pub endpoint_mode: i32,
    pub edit_mode: i32,
    pub loop_mode: i32,
    pub loop_start: i32,
    pub loop_end: i32,
    pub total_duration: f32,
    pub segment_start: Vec<f32>,
    pub segment_end: Vec<f32>,
    pub duration_to_loop_end: f32,
    pub duration_loop_start_to_loop_end: f32,
}

impl MsegModel {
    pub fn from_patch(m: &Mseg) -> Self {
        let mut segments = m.segments.clone();
        segments.truncate(MAX_MSEGS);
        let n = segments.len();
        let mut s = MsegModel {
            segments,
            endpoint_mode: m.end_point_mode,
            edit_mode: m.edit_mode,
            loop_mode: m.loop_mode,
            loop_start: m.loop_start,
            loop_end: m.loop_end,
            total_duration: 0.0,
            segment_start: alloc::vec![0.0; n],
            segment_end: alloc::vec![0.0; n],
            duration_to_loop_end: 0.0,
            duration_loop_start_to_loop_end: 0.0,
        };
        s.rebuild_cache();
        s
    }

    #[inline]
    pub fn n_active(&self) -> i32 {
        self.segments.len() as i32
    }

    /// Surge `forceToConstrainedNormalForm`.
    fn force_normal_form(&mut self) {
        for seg in self.segments.iter_mut() {
            if !seg.v0.is_finite() {
                seg.v0 = 0.0;
            }
            if !seg.cpv.is_finite() {
                seg.cpv = 0.0;
            }
            if !seg.duration.is_finite() {
                seg.duration = 0.1;
            }
            if !seg.cpduration.is_finite() {
                seg.cpduration = 0.6;
            }
        }
    }

    /// Surge `constrainControlPointAt`.
    fn constrain_control_point(&mut self, idx: usize) {
        let seg = &mut self.segments[idx];
        if !seg.cpduration.is_finite() {
            seg.cpduration = 0.5;
        }
        if !seg.cpv.is_finite() {
            seg.cpv = 0.0;
        }
        seg.cpduration = limit_range(seg.cpduration, 0.0, 1.0);
        seg.cpv = limit_range(seg.cpv, -1.0, 1.0);
    }

    /// Surge `rebuildCache`.
    pub fn rebuild_cache(&mut self) {
        self.force_normal_form();
        let n = self.n_active();
        self.segment_start.resize(n as usize, 0.0);
        self.segment_end.resize(n as usize, 0.0);
        if self.loop_start != UNSET && self.loop_start > n {
            self.loop_start = UNSET;
        }
        if self.loop_end != UNSET && self.loop_end > n - 1 {
            self.loop_end = UNSET;
        }
        if self.loop_start != UNSET && self.loop_start < 0 {
            self.loop_start = UNSET;
        }
        if self.loop_end != UNSET && self.loop_end < -1 {
            self.loop_end = UNSET;
        }
        let mut totald = 0.0f32;
        for i in 0..n as usize {
            self.segment_start[i] = totald;
            totald += self.segments[i].duration;
            self.segment_end[i] = totald;
            let next = i + 1;
            if next >= n as usize {
                if self.endpoint_mode == Mseg::ENDPOINT_LOCKED {
                    self.segments[i].nv1 = self.segments[0].v0;
                }
            } else {
                self.segments[i].nv1 = self.segments[next].v0;
            }
        }
        self.total_duration = totald;
        if self.edit_mode == Mseg::EDIT_LFO && totald != 1.0 && n > 0 {
            self.total_duration = 1.0;
            self.segment_end[n as usize - 1] = 1.0;
        }
        for i in 0..n as usize {
            self.constrain_control_point(i);
        }
        self.duration_to_loop_end = self.total_duration;
        self.duration_loop_start_to_loop_end = self.total_duration;
        if n > 0 {
            self.duration_to_loop_end = if self.loop_end == UNSET {
                self.total_duration
            } else if self.loop_end == -1 {
                0.0
            } else {
                self.segment_end[self.loop_end as usize]
            };
            let le_idx = if self.loop_end == UNSET { n - 1 } else { self.loop_end };
            let ls_idx = if self.loop_start == UNSET { 0 } else { self.loop_start };
            let loop_end_time = if le_idx < 0 { 0.0 } else { self.segment_end[le_idx as usize] };
            let loop_start_time =
                if ls_idx >= n { self.total_duration } else { self.segment_start[ls_idx as usize] };
            self.duration_loop_start_to_loop_end = loop_end_time - loop_start_time;
        }
    }

    /// Surge `timeToSegment(ms, t, ignoreLoops, amountAlongSegment)`. Returns (idx, along).
    pub fn time_to_segment(&self, mut t: f64, ignore_loops: bool) -> (i32, f32) {
        if self.total_duration < MINIMUM_DURATION {
            return (-1, 0.0);
        }
        let n = self.segments.len();
        let td = self.total_duration as f64;
        if ignore_loops {
            if t >= td {
                let nup = t / td;
                t -= (nup as i32) as f64 * td;
                if t < 0.0 {
                    t += td;
                }
            }
            for i in 0..n {
                if t >= self.segment_start[i] as f64 && t < self.segment_end[i] as f64 {
                    return (i as i32, (t - self.segment_start[i] as f64) as f32);
                }
            }
            (-1, 0.0)
        } else {
            let ls = if self.loop_start == UNSET { 0 } else { self.loop_start };
            if t <= self.duration_to_loop_end as f64 {
                for i in 0..n {
                    if t >= self.segment_start[i] as f64 && t <= self.segment_end[i] as f64 {
                        return (i as i32, (t - self.segment_start[i] as f64) as f32);
                    }
                }
            } else if self.loop_start != UNSET && self.loop_end != UNSET && self.loop_start > self.loop_end {
                if self.loop_end < 0 {
                    return (0, 0.0);
                }
                let idx = self.loop_end;
                return (idx, self.segments[idx as usize].duration);
            } else {
                if self.duration_loop_start_to_loop_end <= 0.0 {
                    return (0, 0.0);
                }
                let dl = self.duration_loop_start_to_loop_end as f64;
                let mut nt = t - self.duration_to_loop_end as f64;
                let nup = nt / dl;
                nt -= (nup as i32) as f64 * dl;
                if nt < 0.0 {
                    nt += dl;
                }
                // ls may equal n (last point): Surge reads segmentStart[n] there, which is
                // the start of an inactive segment; we clamp to total duration instead.
                nt += if (ls as usize) < n { self.segment_start[ls as usize] as f64 } else { self.total_duration as f64 };
                for i in 0..n {
                    if nt >= self.segment_start[i] as f64 && nt <= self.segment_end[i] as f64 {
                        return (i as i32, (nt - self.segment_start[i] as f64) as f32);
                    }
                }
            }
            (0, 0.0)
        }
    }
}

/// Surge `MSEG::EvaluatorState`.
#[derive(Clone, Debug)]
pub struct MsegEvaluatorState {
    pub last_eval: i32,
    pub last_output: f32,
    pub mseg_state: [f32; 6],
    pub released: bool,
    pub retrigger_feg: bool,
    pub retrigger_aeg: bool,
    pub has_triggered: bool,
    pub releasing: bool,
    pub release_start_phase: f64,
    pub time_along_segment: f64,
    pub release_start_value: f32,
    pub gen: SurgeRng,
}

impl Default for MsegEvaluatorState {
    fn default() -> Self {
        Self::with_seed(1)
    }
}

impl MsegEvaluatorState {
    pub fn with_seed(seed: u32) -> Self {
        MsegEvaluatorState {
            last_eval: -1,
            last_output: 0.0,
            mseg_state: [0.0; 6],
            released: false,
            retrigger_feg: false,
            retrigger_aeg: false,
            has_triggered: false,
            releasing: false,
            release_start_phase: 0.0,
            time_along_segment: 0.0,
            release_start_value: 0.0,
            gen: SurgeRng::new(seed.max(1)),
        }
    }
}

fn eval_lin_and_scurve(mut frac: f32, v0: f32, v1: f32, cpv: f32, is_scurve: bool, df: f32) -> f32 {
    let mut scurve_mirrored = false;
    if is_scurve {
        if df.abs() > 1e-4 {
            let adf = df * 10.0;
            frac = ((adf * frac).exp() - 1.0) / (adf.exp() - 1.0);
        }
        if frac > 0.5 {
            frac = 1.0 - (frac - 0.5) * 2.0;
            scurve_mirrored = true;
        } else {
            frac *= 2.0;
        }
    }
    let mut v = 0.5 * cpv + 0.5;
    let mut amul = 1.0f32;
    if v < 0.5 {
        amul = -1.0;
        v = 1.0 - v;
    }
    let disc = 1.0 - 4.0 * v * (1.0 - v);
    let mut a = 0.0f32;
    if v.abs() > 1e-3 {
        let q = limit_range((1.0 - disc.sqrt()) / (2.0 * v), 0.00001, 1000000.0);
        a = amul * 2.0 * q.ln();
    }
    let mut cpline = frac;
    if a.abs() > 1e-3 {
        cpline = ((a * frac).exp() - 1.0) / (a.exp() - 1.0);
    }
    if !is_scurve {
        let dfa = -0.5 * limit_range(df, -3.0, 3.0);
        let mut x = 2.0 * cpline - 1.0;
        x = x - dfa * x * x + dfa;
        x = x - dfa * x * x + dfa;
        cpline = 0.5 * (x + 1.0);
    } else if !scurve_mirrored {
        cpline *= 0.5;
    } else {
        cpline = 1.0 - 0.5 * cpline;
    }
    cpline * (v1 - v0) + v0
}

fn eval_bezier(time_along: f32, duration: f32, v0: f32, v1: f32, cpdur_norm: f32, cpv: f32, df: f32) -> f32 {
    let mut cpt = cpdur_norm * duration;
    if (cpt - duration * 0.5).abs() < 1e-5 {
        cpt += 1e-4;
    }
    let tp = duration * 0.5;
    let vp = (v1 - v0) * 0.5 + v0;
    let dt = cpt - tp;
    let dy = cpv - vp;
    let px1 = tp + 2.0 * dt;
    let py1 = vp + 2.0 * dy;
    let px2 = duration;
    let a = px2 - 2.0 * px1;
    let b = 2.0 * px1;
    let c = -time_along;
    let disc = b * b - 4.0 * a * c;
    if a == 0.0 || disc < 0.0 {
        return (time_along / duration) * v1 + (1.0 - time_along / duration) * v0;
    }
    let mut bt = (-b + disc.sqrt()) / (2.0 * a);
    if df < 0.0 {
        bt = bt.powf(1.0 + df * 0.7);
    }
    if df > 0.0 {
        bt = bt.powf(1.0 + df * 3.0);
    }
    (1.0 - bt) * (1.0 - bt) * v0 + 2.0 * (1.0 - bt) * bt * py1 + bt * bt * v1
}

/// Surge `MSEG::valueAt`.
pub fn value_at(ip: i32, fup: f32, mut df: f32, ms: &MsegModel, es: &mut MsegEvaluatorState, force_one_shot: bool) -> f32 {
    let n = ms.n_active();
    if n <= 0 {
        return df;
    }
    es.has_triggered = false;
    es.retrigger_feg = false;
    es.retrigger_aeg = false;
    let up = ip as f64 + fup as f64;
    if up >= ms.total_duration as f64
        && (ms.loop_mode == Mseg::LOOP_ONESHOT || force_one_shot)
        && ms.edit_mode != Mseg::EDIT_LFO
    {
        return ms.segments[n as usize - 1].nv1;
    }
    df = limit_range(df, -1.0, 1.0);
    let time_along_segment: f32;
    if !es.releasing && es.released {
        es.release_start_phase = up;
        es.release_start_value = es.last_output;
        es.releasing = true;
    }
    let idx: i32;
    if !es.releasing || ms.loop_mode != Mseg::LOOP_GATED {
        let (i, t) = ms.time_to_segment(
            up,
            force_one_shot || ms.loop_mode == Mseg::LOOP_ONESHOT || ms.edit_mode == Mseg::EDIT_LFO,
        );
        if i < 0 || i >= n {
            return 0.0;
        }
        idx = i;
        time_along_segment = t;
    } else {
        if ms.loop_end == UNSET || ms.loop_end >= n - 1 || ms.loop_end < 0 {
            return es.release_start_value;
        }
        if es.release_start_phase == up {
            idx = ms.loop_end + 1;
            time_along_segment = 0.0;
        } else {
            let adjusted = up - es.release_start_phase
                + if ms.loop_end == -1 { 0.0 } else { ms.segment_end[ms.loop_end as usize] as f64 };
            let mut found = -1;
            for ai in 0..n as usize {
                if (ms.segment_start[ai] as f64) <= adjusted && (ms.segment_end[ai] as f64) > adjusted {
                    found = ai as i32;
                    break;
                }
            }
            if found < 0 {
                return ms.segments[n as usize - 1].nv1;
            }
            idx = found;
            time_along_segment = (adjusted - ms.segment_start[idx as usize] as f64) as f32;
        }
    }

    if (time_along_segment as f64) < es.time_along_segment {
        es.has_triggered = true;
    }
    let r = ms.segments[idx as usize];
    let mut seg_init = false;
    if idx != es.last_eval || es.has_triggered {
        seg_init = true;
        es.last_eval = idx;
        es.retrigger_feg = r.retrigger_feg;
        es.retrigger_aeg = r.retrigger_aeg;
        es.has_triggered = false;
    }
    if !r.use_deform {
        df = 0.0;
    }
    if r.invert_deform {
        df = -df;
    }
    if r.duration <= MINIMUM_DURATION {
        return (r.v0 + r.nv1) * 0.5;
    }
    let mut res = r.v0;
    let mut lv0 = r.v0;
    let lv1 = r.nv1;
    let mut lcpv = r.cpv;
    if es.releasing
        && ms.loop_mode == Mseg::LOOP_GATED
        && ms.loop_end != UNSET
        && idx == if ms.loop_end == -1 { 0 } else { ms.loop_end + 1 }
    {
        let mut cpratio = 0.5;
        lv0 = es.release_start_value;
        if r.nv1 != r.v0 {
            cpratio = (r.cpv - r.v0) / (r.nv1 - r.v0);
        }
        lcpv = cpratio * (r.nv1 - lv0) + lv0;
    }

    match r.seg_type {
        HOLD => res = lv0,
        LINEAR | SCURVE => {
            if lv0 == lv1 {
                es.time_along_segment = time_along_segment as f64;
                es.last_output = lv0;
                return lv0;
            }
            let frac = time_along_segment / r.duration;
            res = eval_lin_and_scurve(frac, lv0, lv1, r.cpv, r.seg_type == SCURVE, df);
        }
        QUAD_BEZIER => {
            res = eval_bezier(time_along_segment, r.duration, lv0, lv1, r.cpduration, lcpv, df);
        }
        BUMP => {
            let t = time_along_segment / r.duration;
            let d = (-df * 0.5) + 0.5;
            let deform = 20.0 + ((d * d * d) * 500.0);
            let c = r.cpv;
            let g = (-deform * (t - 0.5) * (t - 0.5)).exp();
            let l = ((lv1 - lv0) * t) + lv0;
            let q = c - ((lv0 + lv1) * 0.5);
            res = l + (q * g);
        }
        SINE | SAWTOOTH | TRIANGLE | SQUARE => {
            let pct = (r.cpv + 1.0) * 0.5;
            let as_ = 5.0f32;
            let scaledpct = ((as_ * pct).exp() - 1.0) / (as_.exp() - 1.0);
            let steps = (scaledpct * 100.0) as i32;
            let frac = time_along_segment / r.duration;
            let mut kernel = 0.0f32;
            if r.seg_type == SINE {
                let mul = (1 + 2 * steps) as f32 * core::f32::consts::PI;
                kernel = (mul * frac).cos();
            }
            if r.seg_type == SAWTOOTH {
                let mul = (steps + 1) as f64;
                let phase = mul * frac as f64;
                let dphase = phase - (phase as i32) as f64;
                kernel = (1.0 - 2.0 * dphase) as f32;
            }
            if r.seg_type == TRIANGLE {
                let mul = 0.5 + steps as f64;
                let phase = mul * frac as f64;
                let dphase = phase - (phase as i32) as f64;
                kernel = if dphase < 0.5 { (1.0 - 4.0 * dphase) as f32 } else { (4.0 * (dphase - 0.5) - 1.0) as f32 };
            }
            if r.seg_type == SQUARE {
                let mul = (steps + 1) as f32;
                let tphase = mul * frac;
                let phase = tphase - (tphase as i32) as f32;
                let pw = (df + 1.0) / 2.0;
                kernel = if phase < pw { 1.0 } else { -1.0 };
            }
            let a = -0.5 * limit_range(df, -3.0, 3.0);
            kernel = kernel - a * kernel * kernel + a;
            kernel = kernel - a * kernel * kernel + a;
            res = (lv0 - lv1) * ((kernel + 1.0) * 0.5) + lv1;
        }
        STAIRS => {
            let pct = (r.cpv as f64 + 1.0) * 0.5;
            let as_ = 5.0f64;
            let scaledpct = ((as_ * pct).exp() - 1.0) / (as_.exp() - 1.0);
            let steps = (scaledpct * 100.0) as i32 + 2;
            let mut frac = ((steps as f32 * time_along_segment / r.duration) as i32) as f32 / (steps - 1) as f32;
            if df < 0.0 {
                frac = (frac as f64).powf(1.0 + df as f64 * 0.7) as f32;
            }
            if df > 0.0 {
                frac = (frac as f64).powf(1.0 + df as f64 * 3.0) as f32;
            }
            res = frac * lv1 + (1.0 - frac) * lv0;
        }
        SMOOTH_STAIRS => {
            let pct = (r.cpv as f64 + 1.0) * 0.5;
            let as_ = 5.0f64;
            let scaledpct = ((as_ * pct).exp() - 1.0) / (as_.exp() - 1.0);
            let steps = ((scaledpct * 100.0) as i32 + 2) as f64;
            let frac = (time_along_segment / r.duration) as f64;
            let c = if df < 0.0 { 1.0 + df as f64 * 0.7 } else { 1.0 + df as f64 * 3.0 };
            let z = frac.powf(c);
            let q = (z * steps).floor() / steps;
            let rr = (z - q) * steps;
            let b = rr * 2.0 - 1.0;
            let mut v = (((b * b * b) + 1.0) / (2.0 * steps)) + q;
            v = (v * (lv1 - lv0) as f64) + lv0 as f64;
            res = v as f32;
        }
        BROWNIAN => {
            const VALIDX: usize = 0;
            const LASTTIME: usize = 1;
            const OUTIDX: usize = 2;
            if seg_init {
                es.mseg_state[VALIDX] = lv0;
                es.mseg_state[OUTIDX] = lv0;
                es.mseg_state[LASTTIME] = 0.0;
            }
            let target_time = time_along_segment / r.duration;
            if target_time >= 1.0 {
                res = lv1;
            } else if target_time <= 0.0 {
                res = lv0;
            } else if target_time <= es.mseg_state[LASTTIME] {
                res = es.mseg_state[OUTIDX];
            } else {
                while es.mseg_state[LASTTIME] < target_time && es.mseg_state[LASTTIME] < 1.0 {
                    let ncd = r.cpduration;
                    let sdt = 0.2 * (1.0 - ncd) * (1.0 - ncd);
                    let dt = sdt.max(0.0001).min(1.0 - es.mseg_state[LASTTIME]);
                    let lincoef = (lv1 - es.mseg_state[VALIDX]) / (1.0 - es.mseg_state[LASTTIME]);
                    let randcoef = 0.1 * lcpv;
                    let uniform_rand = es.gen.unifpm1();
                    let linstp = es.mseg_state[VALIDX] + lincoef * dt;
                    let mut randup = randcoef;
                    let mut randdn = randcoef;
                    if linstp + randup > 1.0 {
                        randup = 1.0 - linstp;
                    } else if linstp - randdn < -1.0 {
                        randdn = linstp + 1.0;
                    }
                    let randadj = if uniform_rand > 0.0 { randup * uniform_rand } else { randdn * uniform_rand };
                    es.mseg_state[VALIDX] += limit_range(lincoef * dt + randadj, -1.0, 1.0);
                    es.mseg_state[LASTTIME] += dt;
                }
                if lcpv < 0.0 {
                    let a = (-lcpv * 24.0).floor() as i32 + 1;
                    es.mseg_state[OUTIDX] = (es.mseg_state[VALIDX] * a as f32).floor() / a as f32;
                } else {
                    es.mseg_state[OUTIDX] = es.mseg_state[VALIDX];
                }
                es.mseg_state[OUTIDX] = limit_range(es.mseg_state[OUTIDX], -1.0, 1.0);
                res = es.mseg_state[OUTIDX];
            }
        }
        t if (RATCHET_1..=RATCHET_8).contains(&t) => {
            let num = (t - RATCHET_1 + 1) as f32;
            let frac = time_along_segment / r.duration;
            let total_frac = frac * num;
            let ratchet_idx = total_frac.floor();
            let ratchet_start_frac = ratchet_idx / num;
            let mut local_frac = total_frac - ratchet_idx;
            let cp_x = r.cpduration.clamp(0.0001, 0.9999);
            let start_env = if ratchet_start_frac < cp_x {
                lv0 + (lcpv - lv0) * (ratchet_start_frac / cp_x)
            } else {
                lcpv + (lv1 - lcpv) * ((ratchet_start_frac - cp_x) / (1.0 - cp_x))
            };
            if frac >= 1.0 {
                local_frac = lv1;
            }
            let mut k = 3.0f32;
            if df < 0.0 {
                k += df.abs() * 9.0;
            } else if df > 0.0 {
                k -= df * 2.999;
            }
            let curve = (1.0 - (-k * local_frac).exp()) / (1.0 - (-k).exp());
            res = start_env + (lv1 - start_env) * curve;
        }
        _ => {}
    }
    es.time_along_segment = time_along_segment as f64;
    res = limit_range(res, -1.0, 1.0);
    es.last_output = res;
    res
}
