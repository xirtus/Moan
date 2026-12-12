// SPDX-License-Identifier: GPL-3.0-or-later
//! **Nimbus** family: ports of VCV's E-Series (GPL-3.0-or-later, Copyright (c) VCV).
//! Panels and names are our own.

pub mod e340;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "ESeries", model, license: "GPL-3.0-or-later", copyright: "Copyright (c) VCV" }
}
