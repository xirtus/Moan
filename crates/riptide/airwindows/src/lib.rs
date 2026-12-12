// SPDX-License-Identifier: GPL-3.0-or-later
//! SYMP Riptide `airwindows` module. Rust port of Surge XT code (Copyright 2018-2026 the Surge Synth
//! Team and various authors; 2004-2018 Claes Johanson / Vember Audio), GPL-3.0-or-later.
//! The Airwindows algorithms are by Chris Johnson (MIT licence), see `NOTICE.md`.
//!
//! * [`effect`]: the Airwindows effect (`AirWindowsEffect`), FX type [`FxType::Airwindows`].
//! * [`registry`]: the 77 registered entries (75 algorithms + 2 retired no-ops), patch-stable ids.
//! * [`algos`]: one module per algorithm, translated from the C++ by `tools/transpile.py`.
//! * [`base`]: the `AirWinBaseClass` interface ([`base::AirWin`]) and the libc bits it uses.
#![cfg_attr(not(feature = "std"), no_std)]
extern crate alloc;

pub mod algos;
pub mod base;
pub mod effect;
pub mod meta;
pub mod registry;

use alloc::boxed::Box;
use symp_riptide_core::consts::{FxType, N_FX_PARAMS};
use symp_riptide_core::fx::Effect;
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;

pub use effect::AirWindowsEffect;

/// Create the effect for `t` (only [`FxType::Airwindows`] is ours).
pub fn spawn(t: FxType, storage: &Storage) -> Option<Box<dyn Effect>> {
    match t {
        FxType::Airwindows => Some(Box::new(AirWindowsEffect::new(storage))),
        _ => None,
    }
}

/// `init_ctrltypes` for `t`; false if `t` isn't ours.
pub fn init_ctrltypes(t: FxType, params: &mut [Parameter; N_FX_PARAMS]) -> bool {
    match t {
        FxType::Airwindows => {
            effect::init_ctrltypes(params);
            true
        }
        _ => false,
    }
}

/// `init_default_values` for `t`; false if `t` isn't ours.
pub fn init_default_values(t: FxType, params: &mut [Parameter; N_FX_PARAMS]) -> bool {
    match t {
        FxType::Airwindows => {
            effect::init_default_values(params);
            true
        }
        _ => false,
    }
}

/// `handleStreamingMismatches` for `t` (the Airwindows effect has none upstream); false if `t`
/// isn't ours.
pub fn handle_streaming_mismatches(
    t: FxType,
    _params: &mut [Parameter; N_FX_PARAMS],
    _streaming_revision: i32,
    _current_revision: i32,
) -> bool {
    matches!(t, FxType::Airwindows)
}

/// After a patch load (`updateAfterReload`): turn the streamed `p[1..]` into the selected
/// algorithm's parameters, keeping the streamed values. False if `t` isn't ours.
pub fn update_after_reload(t: FxType, params: &mut [Parameter; N_FX_PARAMS]) -> bool {
    match t {
        FxType::Airwindows => {
            effect::update_after_reload(params);
            true
        }
        _ => false,
    }
}

/// After `p[0]` (the algorithm) was changed from the UI / automation: set the new algorithm's
/// parameter types, names and default values. False if `t` isn't ours.
pub fn select_algorithm(t: FxType, params: &mut [Parameter; N_FX_PARAMS]) -> bool {
    match t {
        FxType::Airwindows => {
            effect::setup_sub_fx(params, false);
            true
        }
        _ => false,
    }
}
