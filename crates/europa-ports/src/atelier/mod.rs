// SPDX-License-Identifier: GPL-3.0-or-later
//! **Atelier** family: ports of Bidoo by Vincent Grabner (GPL-3.0-or-later).
//! Panels and names are our own.

pub mod bar;
pub mod flame;
pub mod lourde;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "Bidoo", model, license: "GPL-3.0-or-later", copyright: "Copyright (c) Vincent Grabner (Bidoo)" }
}
