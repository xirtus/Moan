// SPDX-License-Identifier: GPL-3.0-or-later
//! **Sierra** family: ports of VCV Befaco (GPL-3.0-or-later, Copyright (C) 2017-2024 VCV,
//! Ewan Hemingway; after the Befaco hardware designs). Panels and names are our own.

pub mod atte;
pub mod chowdsp;
pub mod even;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin {
        plugin: "Befaco",
        model,
        license: "GPL-3.0-or-later",
        copyright: "Copyright (C) 2017-2024 VCV, Ewan Hemingway; ChowDSP parts (C) Jatin Chowdhury",
    }
}
