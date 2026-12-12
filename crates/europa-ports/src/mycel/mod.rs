// SPDX-License-Identifier: GPL-3.0-or-later
//! **Mycel** family: ports of Mog by Mog (CC0-1.0, public domain dedication).
//! Panels and names are our own.

pub mod network;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "Mog", model, license: "CC0-1.0", copyright: "Mog (public domain dedication)" }
}
