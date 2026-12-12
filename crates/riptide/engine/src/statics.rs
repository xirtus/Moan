// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-type parameter metadata across the oscillator and effect crates (Surge
//! `Oscillator::init_ctrltypes` / `init_default_values` and the `Effect` equivalents, reached
//! through `spawn_osc` / `spawn_effect` upstream).
use symp_riptide_core::consts::*;
use symp_riptide_core::params::{sid, PData, Parameter};

/// The streamed state of a parameter that a control-type change must not clobber.
#[derive(Clone, Copy)]
struct Kept {
    val: PData,
    temposync: bool,
    absolute: bool,
    deactivated: bool,
    extend_range: bool,
    deform_type: i32,
}

fn keep(p: &Parameter) -> Kept {
    Kept { val: p.val, temposync: p.temposync, absolute: p.absolute, deactivated: p.deactivated, extend_range: p.extend_range, deform_type: p.deform_type }
}

fn restore(p: &mut Parameter, k: Kept) {
    p.val = k.val;
    p.temposync = k.temposync;
    p.absolute = k.absolute;
    p.deactivated = k.deactivated;
    p.extend_range = k.extend_range;
    p.deform_type = k.deform_type;
}

/// `init_ctrltypes` for an oscillator; `osc` is the oscillator's 12-parameter slice.
pub fn osc_init_ctrltypes(t: OscType, osc: &mut [Parameter], scene: usize, oscnum: usize) -> bool {
    symp_riptide_osc_a::init_ctrltypes(t, osc, scene, oscnum) || symp_riptide_osc_b::init_ctrltypes(t, osc, scene, oscnum) || symp_riptide_twist::init_ctrltypes(t, osc, scene, oscnum)
}

pub fn osc_init_default_values(t: OscType, osc: &mut [Parameter]) -> bool {
    symp_riptide_osc_a::init_default_values(t, osc) || symp_riptide_osc_b::init_default_values(t, osc) || symp_riptide_twist::init_default_values(t, osc)
}

pub fn fx_init_ctrltypes(t: FxType, p: &mut [Parameter; N_FX_PARAMS]) -> bool {
    symp_riptide_fx_surge::init_ctrltypes(t, p) || symp_riptide_fx_chow::init_ctrltypes(t, p) || symp_riptide_fx_sst::init_ctrltypes(t, p) || symp_riptide_airwindows::init_ctrltypes(t, p)
}

pub fn fx_init_default_values(t: FxType, p: &mut [Parameter; N_FX_PARAMS]) -> bool {
    symp_riptide_fx_surge::init_default_values(t, p) || symp_riptide_fx_chow::init_default_values(t, p) || symp_riptide_fx_sst::init_default_values(t, p) || symp_riptide_airwindows::init_default_values(t, p)
}

/// Set the control types of a patch's oscillator after loading, keeping streamed values.
pub fn osc_refresh_ctrltypes(scene_params: &mut [Parameter], scene: usize, o: usize) {
    let b = sid::osc(o);
    let t = OscType::from_i32(scene_params[b + sid::OSC_TYPE].val.i);
    let slice = &mut scene_params[b..b + 12];
    let kept: [Kept; 12] = core::array::from_fn(|i| keep(&slice[i]));
    osc_init_ctrltypes(t, slice, scene, o);
    for (p, k) in slice.iter_mut().zip(kept) {
        restore(p, k);
    }
}

/// Set the control types of an effect slot after loading, keeping streamed values.
pub fn fx_refresh_ctrltypes(t: FxType, p: &mut [Parameter; N_FX_PARAMS]) {
    let kept: [Kept; N_FX_PARAMS] = core::array::from_fn(|i| keep(&p[i]));
    fx_init_ctrltypes(t, p);
    for (q, k) in p.iter_mut().zip(kept) {
        restore(q, k);
    }
    symp_riptide_airwindows::update_after_reload(t, p);
}

/// The module half of Surge `SurgePatch::update_controls(from_streaming = true)`: for every
/// oscillator and every active effect slot, set the control types (keeping streamed values) and
/// apply the module's streaming-revision fixes. Passed as the hook of
/// `patch_xml::update_controls_from_streaming`.
pub fn streaming_hook(pd: &mut symp_riptide_core::patchdata::PatchData) {
    use symp_riptide_core::params::gid;
    let srev = pd.revision;
    let crev = FF_REVISION;
    for sc in 0..N_SCENES {
        for o in 0..N_OSCS {
            osc_refresh_ctrltypes(&mut pd.scenes[sc], sc, o);
            let b = sid::osc(o);
            let t = OscType::from_i32(pd.scenes[sc][b + sid::OSC_TYPE].val.i);
            let slice = &mut pd.scenes[sc][b..b + 12];
            let _ = symp_riptide_osc_a::handle_streaming_mismatches(t, slice, srev, crev)
                || symp_riptide_osc_b::handle_streaming_mismatches(t, slice, srev, crev)
                || symp_riptide_twist::handle_streaming_mismatches(t, slice, srev, crev);
            if t == OscType::Twist {
                symp_riptide_twist::apply_revision_27_pitch_fix(slice, srev);
            }
        }
    }
    for s in 0..N_FX_SLOTS {
        let b = gid::fx(s);
        let t = FxType::from_i32(pd.globals[b].val.i);
        if t == FxType::Off {
            continue;
        }
        let p: &mut [Parameter; N_FX_PARAMS] = (&mut pd.globals[b + 1..b + 1 + N_FX_PARAMS]).try_into().unwrap();
        fx_refresh_ctrltypes(t, p);
        let _ = symp_riptide_fx_surge::handle_streaming_mismatches(t, p, srev, crev)
            || symp_riptide_fx_chow::handle_streaming_mismatches(t, p, srev, crev)
            || symp_riptide_fx_sst::handle_streaming_mismatches(t, p, srev, crev)
            || symp_riptide_airwindows::handle_streaming_mismatches(t, p, srev, crev);
    }
}
