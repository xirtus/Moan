// SPDX-License-Identifier: GPL-3.0-or-later
//! **Halo** family: ports of 21kHz by Jake F. Huryn (MIT, Copyright (c) 2018).
//! Panels and names are our own.

pub mod palmloop;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "21kHz", model, license: "MIT", copyright: "Copyright (c) 2018 Jake F. Huryn" }
}
