// SPDX-License-Identifier: GPL-3.0-or-later
//! **Griddle** family: ports of BaconPlugs by Paul Walker (GPL-3.0-or-later).
//! Panels and names are our own.

pub mod bitulator;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "BaconMusic", model, license: "GPL-3.0-or-later", copyright: "Copyright (c) Paul Walker (baconpaul)" }
}
