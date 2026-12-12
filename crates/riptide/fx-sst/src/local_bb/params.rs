// SPDX-License-Identifier: GPL-3.0-or-later
//! Parameter plumbing shared by the effects: Surge `Effect::init_ctrltypes`, the
//! `SurgeSSTFXBase` adapter's `configureControlsFromFXMetadata` / `init_default_values`
//! (Surge `SurgeSSTFXAdapter.h`, Copyright 2018-2026 the Surge Synth Team, GPL-3.0-or-later)
//! and a minimal `ParamMetaData` (sst-basic-blocks `params/ParamMetadata.h`) carrying what
//! those functions read: type, range, default and name.
//! TODO(dedupe): move to core.
use symp_riptide_core::consts::N_FX_PARAMS;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::FxCtx;
use symp_riptide_core::params::{FxParams, PData, Parameter};

#[derive(Clone, Copy, Debug)]
pub enum PmdType {
    None,
    Float,
    Int,
    Bool,
}

/// The subset of `ParamMetaData` the Surge adapter consumes.
#[derive(Clone, Copy, Debug)]
pub struct Pmd {
    pub ty: PmdType,
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
}

impl Pmd {
    pub const NONE: Pmd = Pmd {
        ty: PmdType::None,
        name: "",
        min: 0.0,
        max: 1.0,
        default: 0.0,
    };
    pub const fn float(name: &'static str, min: f32, max: f32, default: f32) -> Pmd {
        Pmd {
            ty: PmdType::Float,
            name,
            min,
            max,
            default,
        }
    }
    pub const fn int(name: &'static str, min: f32, max: f32, default: f32) -> Pmd {
        Pmd {
            ty: PmdType::Int,
            name,
            min,
            max,
            default,
        }
    }
    pub const fn boolean(name: &'static str, default: f32) -> Pmd {
        Pmd {
            ty: PmdType::Bool,
            name,
            min: 0.0,
            max: 1.0,
            default,
        }
    }
}

/// Surge `Parameter::set_type` + `set_name`. Core's `set_type` clears `deactivated` for most
/// control types; Surge's does not, so the flag is preserved here.
pub fn set_type(p: &mut Parameter, ct: Ct, label: &'static str) {
    let d = p.deactivated;
    p.set_type(ct);
    p.deactivated = d;
    p.label = label;
}

/// Surge `Parameter::set_type` without touching the name.
pub fn set_type_keep_label(p: &mut Parameter, ct: Ct) {
    let d = p.deactivated;
    p.set_type(ct);
    p.deactivated = d;
}

/// Surge `Parameter::set_extend_range` (the cases reachable from these effects' control types).
pub fn set_extend_range(p: &mut Parameter, er: bool) {
    p.extend_range = er;
    if !er && p.ctrltype == Ct::percent_with_extend_to_bipolar {
        p.val_default.f = 0.0;
    }
}

/// Surge `Effect::init_ctrltypes`: every slot modulateable, `ct_none`, unnamed.
pub fn effect_init_ctrltypes(params: &mut [Parameter; N_FX_PARAMS]) {
    for p in params.iter_mut() {
        p.modulateable = true;
        set_type(p, Ct::none, "-");
    }
}

/// `SurgeSSTFXBase::configureControlsFromFXMetadata`.
pub fn configure_controls_from_fx_metadata(params: &mut [Parameter; N_FX_PARAMS], pmds: &[Pmd]) {
    for (i, pmd) in pmds.iter().enumerate() {
        let p = &mut params[i];
        if p.ctrltype == Ct::none && matches!(pmd.ty, PmdType::None) {
            continue;
        }
        p.label = pmd.name;
        if matches!(pmd.ty, PmdType::Float) {
            p.val_default.f = pmd.default;
        }
    }
}

/// `SurgeSSTFXBase::init_default_values`.
pub fn adapter_init_default_values(params: &mut [Parameter; N_FX_PARAMS], pmds: &[Pmd]) {
    for (i, pmd) in pmds.iter().enumerate() {
        match pmd.ty {
            PmdType::Float => params[i].val.f = pmd.default,
            PmdType::Int => params[i].val.i = round_half_away(pmd.default) as i32,
            _ => {}
        }
    }
}

#[inline]
fn round_half_away(x: f32) -> f32 {
    if x >= 0.0 {
        let t = x as i32 as f32;
        if x - t >= 0.5 {
            t + 1.0
        } else {
            t
        }
    } else {
        -round_half_away(-x)
    }
}

/// The modulated values with the stored values copied in, as `SurgeSSTFXBase::init` (and the
/// Surge effects that read `fxdata->p[].val` in `setvars(true)`) see them at init time. The
/// engine's `FxCtx::fx.values` is read-only, so `init` builds this view instead of writing
/// `*pd_float[j] = p[j].val.f`.
pub fn init_values(params: &[Parameter; N_FX_PARAMS]) -> [PData; N_FX_PARAMS] {
    let mut v = [PData::default(); N_FX_PARAMS];
    for i in 0..N_FX_PARAMS {
        v[i] = params[i].val;
    }
    v
}

/// Read access used by the effect bodies: values, plus the static per-parameter flags.
#[derive(Clone, Copy)]
pub struct Vals<'a> {
    pub params: &'a [Parameter; N_FX_PARAMS],
    pub values: &'a [PData; N_FX_PARAMS],
}

impl<'a> Vals<'a> {
    pub fn from_ctx(ctx: &FxCtx<'a>) -> Self {
        Vals {
            params: ctx.fx.params,
            values: ctx.fx.values,
        }
    }
    pub fn from_fx(fx: &FxParams<'a>) -> Self {
        Vals {
            params: fx.params,
            values: fx.values,
        }
    }
    #[inline]
    pub fn f(&self, i: usize) -> f32 {
        self.values[i].f
    }
    #[inline]
    pub fn i(&self, i: usize) -> i32 {
        self.values[i].i
    }
    /// `floatValueExtended`.
    #[inline]
    pub fn fx(&self, i: usize) -> f32 {
        let p = &self.params[i];
        if p.extend_range {
            p.get_extended(self.values[i].f)
        } else {
            self.values[i].f
        }
    }
    #[inline]
    pub fn p(&self, i: usize) -> &'a Parameter {
        &self.params[i]
    }
    #[inline]
    pub fn deact(&self, i: usize) -> bool {
        self.params[i].deactivated
    }
    #[inline]
    pub fn ts(&self, i: usize) -> bool {
        self.params[i].temposync
    }
    #[inline]
    pub fn ext(&self, i: usize) -> bool {
        self.params[i].extend_range
    }
    #[inline]
    pub fn deform(&self, i: usize) -> i32 {
        self.params[i].deform_type
    }
    /// `FXConfig::temposyncRatio`.
    #[inline]
    pub fn tsr(&self, s: &symp_riptide_core::storage::Storage, i: usize) -> f32 {
        if self.params[i].temposync {
            s.temposyncratio
        } else {
            1.0
        }
    }
    /// `FXConfig::temposyncRatioInv`.
    #[inline]
    pub fn tsr_inv(&self, s: &symp_riptide_core::storage::Storage, i: usize) -> f32 {
        if self.params[i].temposync {
            s.temposyncratio_inv
        } else {
            1.0
        }
    }
}
