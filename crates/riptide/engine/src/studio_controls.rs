// SPDX-License-Identifier: GPL-3.0-or-later
//! Additional browser controls appended after the original 80 SYMP IDs.
//! Layout is identical across scenes. The two insert slots and two sends
//! use the same global FX addresses as studio/riptide.js.
use super::{gid, sid, FxType, OscType, ParamSpec, Target};
use crate::{
    core_::params::{self, Parameter, ValType},
    statics,
};
pub use symp_riptide_filters::{config::FILTER_TYPE_NAMES, waveshapers::WST_NAMES};

pub const EXTRA_BASE: usize = 80;
pub const EXTRA_STRIDE: usize = 42;
pub const FX_BASE: usize = EXTRA_BASE + 2 * EXTRA_STRIDE;
pub const FX_SLOTS: [usize; 4] = [0, 1, 4, 5];
pub const FX_STRIDE: usize = 13;

const EXTRA: [(usize, &str, &str, f32, f32, bool); 18] = [
    (sid::LEVEL_RING12, "Ring 1 × 2", "Mixer", 1., 0., false),
    (sid::LEVEL_RING23, "Ring 2 × 3", "Mixer", 1., 0., false),
    (sid::MUTE_O1, "Mute Osc 1", "Mixer", 1., 0., true),
    (sid::MUTE_O2, "Mute Osc 2", "Mixer", 1., 0., true),
    (sid::MUTE_O3, "Mute Osc 3", "Mixer", 1., 0., true),
    (sid::MUTE_RING12, "Mute Ring 1 × 2", "Mixer", 1., 0., true),
    (sid::MUTE_RING23, "Mute Ring 2 × 3", "Mixer", 1., 0., true),
    (sid::MUTE_NOISE, "Mute Noise", "Mixer", 1., 0., true),
    (
        sid::F1_TYPE,
        "Filter 1 Type",
        "Filters",
        (FILTER_TYPE_NAMES.len() - 1) as f32,
        0.,
        true,
    ),
    (
        sid::F2_TYPE,
        "Filter 2 Type",
        "Filters",
        (FILTER_TYPE_NAMES.len() - 1) as f32,
        0.,
        true,
    ),
    (
        sid::F2_ENVMOD,
        "Filter 2 Env Amount",
        "Filters",
        1.,
        0.5,
        false,
    ),
    (
        sid::WS_TYPE,
        "Waveshaper",
        "Filters",
        (WST_NAMES.len() - 1) as f32,
        0.,
        true,
    ),
    (sid::FEEDBACK, "Feedback", "Filters", 1., 0.5, false),
    (
        sid::lfo(0) + sid::LFO_SHAPE,
        "LFO 1 Shape",
        "Modulation",
        9.,
        0.,
        true,
    ),
    (
        sid::lfo(0) + sid::LFO_DEFORM,
        "LFO 1 Deform",
        "Modulation",
        1.,
        0.5,
        false,
    ),
    (sid::VOLUME, "Scene Volume", "Output", 1., 0.5, false),
    (sid::PAN, "Pan", "Output", 1., 0.5, false),
    (sid::WIDTH, "Width", "Output", 1., 1., false),
];

pub(super) const fn binding(index: usize) -> (ParamSpec, usize, Target) {
    let id = index as u32;
    if index >= FX_BASE {
        let slot = (index - FX_BASE) / FX_STRIDE;
        let j = (index - FX_BASE) % FX_STRIDE;
        let i = gid::fx(FX_SLOTS[slot]) + j;
        let group = ["Insert A1", "Insert A2", "Send 1", "Send 2"][slot];
        let name = [
            "FX Type", "FX 1", "FX 2", "FX 3", "FX 4", "FX 5", "FX 6", "FX 7", "FX 8", "FX 9",
            "FX 10", "FX 11", "FX 12",
        ][j];
        let target = if j == 0 {
            Target::GlobalInt(i)
        } else {
            Target::Global(i)
        };
        return (
            ParamSpec::new(
                id,
                name,
                group,
                0.,
                if j == 0 { 31. } else { 1. },
                0.,
                "",
                j == 0,
            ),
            0,
            target,
        );
    }
    let sc = (index - EXTRA_BASE) / EXTRA_STRIDE;
    let k = (index - EXTRA_BASE) % EXTRA_STRIDE;
    if k < 24 {
        let osc = k / 8;
        let j = k % 8;
        let group = ["Osc 1", "Osc 2", "Osc 3"][osc];
        if j == 0 {
            return (
                ParamSpec::new(id, "Octave", group, -3., 3., 0., "oct", true),
                sc,
                Target::SceneInt(sid::osc(osc) + sid::OSC_OCTAVE),
            );
        }
        let name = [
            "Control 1",
            "Control 2",
            "Control 3",
            "Control 4",
            "Control 5",
            "Control 6",
            "Control 7",
        ][j - 1];
        return (
            ParamSpec::new(id, name, group, 0., 1., 0., "", false),
            sc,
            Target::Scene(sid::osc(osc) + sid::OSC_P0 + j - 1),
        );
    }
    let (i, name, group, max, def, step) = EXTRA[k - 24];
    let target = if step {
        Target::SceneInt(i)
    } else {
        Target::Scene(i)
    };
    (
        ParamSpec::new(id, name, group, 0., max, def, "", step),
        sc,
        target,
    )
}

#[derive(Clone, Copy, Debug)]
pub struct StudioParam {
    pub label: &'static str,
    pub default: f32,
    pub bipolar: bool,
    pub disabled: bool,
    pub steps: i32,
}

fn metadata(p: &Parameter, osc: bool) -> StudioParam {
    let label = if p.ctrltype == crate::core_::ctrltypes::Ct::none {
        ""
    } else if osc && p.label.is_empty() {
        p.name
    } else {
        p.label
    };
    StudioParam {
        label,
        default: p.get_value_f01(),
        bipolar: p.valtype == ValType::Float && p.val_min.f < 0.,
        disabled: label.is_empty() || p.deactivated,
        steps: if p.valtype == ValType::Float {
            0
        } else {
            p.val_max.i.saturating_sub(p.val_min.i)
        },
    }
}

/// Resolve labels, stepped ranges and reset values with the same dispatch as the synth.
pub fn osc_controls(scene: usize, osc: usize, kind: i32) -> [StudioParam; 7] {
    let mut params = params::build_scene_params(scene, 0);
    params::apply_scene_constructor_defaults(&mut params);
    let b = sid::osc(osc);
    let controls = &mut params[b..b + 12];
    let t = OscType::from_i32(kind);
    controls[sid::OSC_TYPE].val.i = kind;
    statics::osc_init_ctrltypes(t, controls, scene, osc);
    statics::osc_init_default_values(t, controls);
    core::array::from_fn(|i| metadata(&controls[sid::OSC_P0 + i], true))
}

pub fn fx_controls(kind: i32) -> [StudioParam; 12] {
    let mut globals = params::build_global_params();
    let b = gid::fx(0);
    let p: &mut [Parameter; 12] = (&mut globals[b + 1..b + 13]).try_into().unwrap();
    let t = FxType::from_i32(kind);
    statics::fx_init_ctrltypes(t, p);
    statics::fx_init_default_values(t, p);
    core::array::from_fn(|i| metadata(&p[i], false))
}
