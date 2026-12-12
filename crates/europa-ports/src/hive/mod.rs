// SPDX-License-Identifier: GPL-3.0-or-later
//! **Hive** family: ports of Extratone by Eater of Sheep (GPL-3.0-or-later).
//! Panels and names are our own.

pub mod ichneumonid;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "Extratone", model, license: "GPL-3.0-or-later", copyright: "Copyright (c) Eater of Sheep (extratone.xyz)" }
}
