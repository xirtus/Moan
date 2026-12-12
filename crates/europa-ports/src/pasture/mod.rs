// SPDX-License-Identifier: GPL-3.0-or-later
//! **Pasture** family: ports of Good Sheperd by Jens Schulze (GPL-3.0-or-later).
//! Panels and names are our own.

pub mod seq3st;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "GoodSheperd", model, license: "GPL-3.0-or-later", copyright: "Copyright (c) Jens Schulze" }
}
