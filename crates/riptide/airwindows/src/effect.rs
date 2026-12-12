// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `src/common/dsp/effects/airwindows/AirWindowsEffect.{h,cpp}` (Surge XT; Copyright
//! 2018-2024 the Surge Synth Team and various authors, GPL-3.0-or-later): the "Airwindows"
//! effect, which hosts one of the registered Airwindows algorithms (Chris Johnson, MIT).
//!
//! Slot layout: `p[0]` selects the algorithm (`airwindows_fx`, streaming id into
//! [`REGISTRY`]); `p[1..=11]` are the algorithm's own 0..1 parameters.
//!
//! Upstream the effect rewrites its slot's parameters (types, names, defaults) from `process()`
//! whenever the selection changes (`setupSubFX` / `resetCtrlTypes`). Here the effect only sees
//! the parameters read-only, so that half lives in the static [`setup_sub_fx`], which the engine
//! calls where upstream would: when `p[0]` is changed from the UI or automation
//! (`use_streamed_values = false`) and after a patch or preset was loaded
//! (`updateAfterReload`, `use_streamed_values = true`). The effect itself rebuilds the algorithm
//! instance on its own whenever `p[0]` changes.
use crate::base::AirWin;
use crate::meta::META;
use crate::registry::REGISTRY;
use alloc::boxed::Box;
use alloc::string::String;
use symp_riptide_core::bb::lag::SurgeLag;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;

/// `subblock_factor`: the block is processed in 2^3 sub-blocks of 4 samples, with the
/// parameter lags advanced once per sub-block.
pub const SUBBLOCK_FACTOR: usize = 3;
const QBLOCK: usize = BLOCK_SIZE >> SUBBLOCK_FACTOR;
const N_AW_PARAMS: usize = N_FX_PARAMS - 1;

/// Upstream generic names for unused / not-yet-set-up parameter slots ("Param " + i).
pub const PARAM_NAMES: [&str; N_AW_PARAMS] = [
    "Param 0", "Param 1", "Param 2", "Param 3", "Param 4", "Param 5", "Param 6", "Param 7",
    "Param 8", "Param 9", "Param 10",
];

/// `AWFxSelectorMapper::safeIdx` (see Surge #6619).
#[inline]
pub fn safe_idx(i: i32) -> i32 {
    i.clamp(0, REGISTRY.len() as i32 - 1)
}

/// `AirWinBaseClass::pluginRegistryOrdering()`: streaming ids in menu order (groups sorted by
/// name, entries by display order; retired entries appear once per group as -1).
pub fn registry_ordering() -> alloc::vec::Vec<i32> {
    use alloc::collections::BTreeMap;
    let mut q: BTreeMap<&str, BTreeMap<i32, i32>> = BTreeMap::new();
    for el in REGISTRY.iter() {
        let g = q.entry(el.group_name).or_default();
        if el.display_order >= 0 {
            g.insert(el.display_order, el.id);
        } else {
            g.insert(100_000_000, -1);
        }
    }
    q.values().flat_map(|m| m.values().copied()).collect()
}

/// `AWFxSelectorMapper::remapStreamedIndexToDisplayIndex`.
pub fn display_order_at(i: i32) -> i32 {
    REGISTRY[safe_idx(i) as usize].display_order
}
/// `AWFxSelectorMapper::nameAtStreamedIndex`.
pub fn name_at(i: i32) -> &'static str {
    REGISTRY[safe_idx(i) as usize].name
}
/// `AWFxSelectorMapper::groupNameAtStreamedIndex`.
pub fn group_name_at(i: i32) -> &'static str {
    REGISTRY[safe_idx(i) as usize].group_name
}

/// `AirWindowsEffect::group_label(id)`: "Type", then the selected algorithm's name.
pub fn group_label(params: &[Parameter; N_FX_PARAMS], id: i32) -> Option<&'static str> {
    match id {
        0 => Some("Type"),
        1 => Some(name_at(params[0].val.i)),
        _ => None,
    }
}
/// `AirWindowsEffect::group_label_ypos(id)`.
pub fn group_label_ypos(id: i32) -> i32 {
    match id {
        0 => 1,
        1 => 5,
        _ => 0,
    }
}

/// Upstream `Parameter::set_type` leaves `deactivated` alone; core's clears it for most types.
fn set_type_keep(p: &mut Parameter, ct: Ct) {
    let d = p.deactivated;
    p.set_type(ct);
    p.deactivated = d;
}

fn setup_selector(p0: &mut Parameter) {
    set_type_keep(p0, Ct::airwindows_fx);
    p0.label = "FX";
    p0.val_max.i = REGISTRY.len() as i32 - 1;
}

/// `AirWindowsEffect::init_ctrltypes()`. Leaves `p[1..]` as plain percent params named
/// "Param i" so that unstreaming can write values onto them; [`setup_sub_fx`] then turns them
/// into the algorithm's parameters.
pub fn init_ctrltypes(params: &mut [Parameter; N_FX_PARAMS]) {
    reset_ctrltypes(params);
    setup_selector(&mut params[0]);
    params[0].deactivated = false;
    for i in 0..N_AW_PARAMS {
        set_type_keep(&mut params[i + 1], Ct::percent); // ct_none would not stream onto this
        params[i + 1].label = PARAM_NAMES[i];
    }
}

/// `AirWindowsEffect::init_default_values()` (upstream only resets p[1..=10]).
pub fn init_default_values(params: &mut [Parameter; N_FX_PARAMS]) {
    params[0].val.i = 0;
    for i in 0..10 {
        params[i + 1].val.f = 0.0;
    }
}

/// The parameter half of `AirWindowsEffect::setupSubFX(fx, useStreamedValues)` +
/// `resetCtrlTypes`: bound `p[0]`, give `p[1..]` the selected algorithm's types and names, set
/// their values (the streamed ones, or the algorithm's defaults) and snap those as defaults.
///
/// Integral parameters: upstream's `pdata` is a union, so after `resetCtrlTypes` writes `val.f`
/// the integer lane keeps the streamed integer (or 0, every integral default being 0.0). We keep
/// a streamed `val.i` when it is in range and otherwise derive it from the float lane like
/// upstream's `(int)(v * (ub + 0.999))`.
pub fn setup_sub_fx(params: &mut [Parameter; N_FX_PARAMS], use_streamed_values: bool) {
    let sfx = safe_idx(params[0].val.i);
    params[0].val.i = sfx;
    setup_selector(&mut params[0]);
    let meta = META[sfx as usize];
    for (i, m) in meta.iter().enumerate().take(N_AW_PARAMS) {
        let p = &mut params[i + 1];
        let prior = p.val;
        p.label = m.name;
        if m.integral {
            set_type_keep(p, Ct::airwindows_param_integral);
            p.val_min.i = 0;
            p.val_max.i = m.integral_upper_bound;
            let ubf = m.integral_upper_bound as f64 + 0.999;
            if use_streamed_values {
                p.val.i = if (0..=m.integral_upper_bound).contains(&prior.i) {
                    prior.i
                } else {
                    ((prior.f as f64 * ubf) as i32).clamp(0, m.integral_upper_bound)
                };
            } else {
                p.val.i = (m.default as f64 * ubf) as i32;
            }
        } else if m.bipolar {
            set_type_keep(p, Ct::airwindows_param_bipolar);
        } else {
            set_type_keep(p, Ct::airwindows_param);
        }
        p.val.f = if use_streamed_values {
            prior.f
        } else {
            m.default
        };
    }
    // set any FX parameters the current algorithm isn't using to none / generic name
    for i in meta.len()..N_AW_PARAMS {
        set_type_keep(&mut params[i + 1], Ct::none);
        params[i + 1].label = PARAM_NAMES[i];
    }
    // Snap the init values as defaults onto the params (slot 0 is the selector)
    for p in params.iter_mut().skip(1) {
        if p.ctrltype != Ct::none {
            p.val_default = p.val;
        }
    }
}

/// `AirWindowsEffect::updateAfterReload()`.
pub fn update_after_reload(params: &mut [Parameter; N_FX_PARAMS]) {
    params[0].deactivated = true; // assume I'm suspended unless I run
    setup_sub_fx(params, true);
}

/// Parameter value formatting of algorithm `fx` param `idx` (0-based plugin index) for a 0..1
/// value, as `AWFxParamFormatter::formatValue` does ("<display> <unit>"). `precision` is the
/// user's value-display precision. Instantiates the algorithm; prefer
/// [`AirWindowsEffect::format_value`] when an instance exists.
pub fn format_value(fx: i32, idx: usize, value: f32, precision: i32) -> String {
    let mut aw = (REGISTRY[safe_idx(fx) as usize].create)();
    format_with(&mut *aw, idx, value, precision, true)
}

/// `AWFxParamFormatter::stringToValue` for algorithm `fx` param `idx`.
pub fn parse_value(fx: i32, idx: usize, txt: &str) -> Option<f32> {
    let mut aw = (REGISTRY[safe_idx(fx) as usize].create)();
    parse_with(&mut *aw, idx, txt)
}

fn format_with(
    aw: &mut dyn AirWin,
    idx: usize,
    value: f32,
    precision: i32,
    set_param: bool,
) -> String {
    let mut lab = String::new();
    let mut dis = String::new();
    let i = idx as i32;
    if aw.is_parameter_integral(i) {
        aw.get_integral_display_for_value(i, value, &mut dis);
        lab.clear();
    } else {
        if set_param {
            aw.set_parameter(i, value);
        }
        aw.base_mut().display_precision = precision;
        aw.get_parameter_label(i, &mut lab);
        aw.get_parameter_display(i, &mut dis, value, true);
    }
    if !lab.is_empty() {
        dis.push(' ');
        dis.push_str(&lab);
    }
    dis
}

fn parse_with(aw: &mut dyn AirWin, idx: usize, txt: &str) -> Option<f32> {
    let mut v = 0.0f32;
    if aw.parse_parameter_value_from_string(idx as i32, txt, &mut v) {
        if !(0.0..=1.0).contains(&v) {
            return None;
        }
        return Some(v);
    }
    None
}

/// The Airwindows effect (`AirWindowsEffect`).
pub struct AirWindowsEffect {
    /// The running algorithm (`airwin`).
    pub airwin: Option<Box<dyn AirWin>>,
    /// Streaming id of `airwin` (`lastSelected`).
    pub last_selected: i32,
    param_lags: [SurgeLag<f32, true>; N_AW_PARAMS],
    samplerate: f64,
    /// Set when the slot was suspended (upstream `p[0].deactivated`).
    pub suspended: bool,
    ringout: i32,
    out_l: [f32; BLOCK_SIZE],
    out_r: [f32; BLOCK_SIZE],
}

impl AirWindowsEffect {
    pub fn new(storage: &Storage) -> Self {
        let mut param_lags = [SurgeLag::<f32, true>::new(); N_AW_PARAMS];
        for l in param_lags.iter_mut() {
            l.new_value(0.0);
            l.instantize();
            l.set_rate((0.004 * (BLOCK_SIZE >> SUBBLOCK_FACTOR) as f64) as f32);
        }
        AirWindowsEffect {
            airwin: None,
            last_selected: -1,
            param_lags,
            samplerate: storage.dsamplerate,
            suspended: false,
            ringout: 0,
            out_l: [0.0; BLOCK_SIZE],
            out_r: [0.0; BLOCK_SIZE],
        }
    }

    /// The DSP half of `setupSubFX`: (re)create the algorithm. Allocates (upstream does too).
    pub fn setup_sub_fx(&mut self, sfx: i32, dsamplerate: f64) {
        self.samplerate = dsamplerate;
        let sfx = safe_idx(sfx);
        let r = &REGISTRY[sfx as usize];
        let mut aw = (r.create)();
        aw.set_sample_rate(self.samplerate);
        aw.base_mut().denorm_before_process = r.denorm_before_process;
        self.airwin = Some(aw);
        self.last_selected = sfx;
    }

    /// Value formatting through the running instance (`AWFxParamFormatter::formatValue`).
    /// `idx` is the plugin parameter index (slot param `idx + 1`).
    pub fn format_value(&mut self, idx: usize, value: f32, precision: i32) -> String {
        let sus = self.suspended;
        match self.airwin.as_deref_mut() {
            Some(aw) => format_with(aw, idx, value, precision, sus),
            None => alloc::format!("AWA.ERROR {:.6}", value),
        }
    }

    /// `AWFxParamFormatter::stringToValue` through the running instance.
    pub fn parse_value(&mut self, idx: usize, txt: &str) -> Option<f32> {
        self.airwin
            .as_deref_mut()
            .and_then(|aw| parse_with(aw, idx, txt))
    }
}

impl Effect for AirWindowsEffect {
    fn init(&mut self, _ctx: &FxCtx) {}

    fn process(
        &mut self,
        ctx: &FxCtx,
        data_l: &mut [f32; BLOCK_SIZE],
        data_r: &mut [f32; BLOCK_SIZE],
    ) {
        // We are un-suspended
        self.suspended = false;

        let sel = ctx.fx.p(0).val.i;
        if self.airwin.is_none() || safe_idx(sel) != self.last_selected {
            self.setup_sub_fx(sel, ctx.storage.dsamplerate);
        }
        let Some(aw) = self.airwin.as_deref_mut() else {
            return;
        };

        // See Surge #4900
        if aw.base().denorm_before_process {
            for i in 0..BLOCK_SIZE {
                if (data_l[i] as f64).abs() <= 2e-15 {
                    data_l[i] = 0.0;
                }
                if (data_r[i] as f64).abs() <= 2e-15 {
                    data_r[i] = 0.0;
                }
            }
        }

        let pc = (aw.param_count().max(0) as usize).min(N_AW_PARAMS);
        for subb in 0..(1 << SUBBLOCK_FACTOR) {
            for i in 0..pc {
                self.param_lags[i].new_value(ctx.fx.f(i + 1).clamp(0.0, 1.0));
                let p = ctx.fx.p(i + 1);
                if p.ctrltype == Ct::airwindows_param_integral {
                    aw.set_parameter(i as i32, p.get_value_f01());
                } else {
                    aw.set_parameter(i as i32, self.param_lags[i].v);
                }
                self.param_lags[i].process();
            }
            let o = subb * QBLOCK;
            let (il, ir) = (&data_l[o..o + QBLOCK], &data_r[o..o + QBLOCK]);
            let (ol, or) = (
                &mut self.out_l[o..o + QBLOCK],
                &mut self.out_r[o..o + QBLOCK],
            );
            aw.process_replacing([il, ir], [ol, or], QBLOCK as i32);
        }
        data_l.copy_from_slice(&self.out_l);
        data_r.copy_from_slice(&self.out_r);
    }

    fn suspend(&mut self) {
        self.suspended = true;
    }

    fn sample_rate_reset(&mut self, ctx: &FxCtx) {
        self.samplerate = ctx.storage.dsamplerate;
        if let Some(aw) = self.airwin.as_deref_mut() {
            // upstream assigns the float `storage->samplerate` here
            aw.set_sample_rate(ctx.storage.samplerate as f64);
        }
    }

    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}

impl EffectStatics for AirWindowsEffect {
    fn init_ctrltypes(params: &mut [Parameter; N_FX_PARAMS]) {
        init_ctrltypes(params)
    }
    fn init_default_values(params: &mut [Parameter; N_FX_PARAMS]) {
        init_default_values(params)
    }
}
