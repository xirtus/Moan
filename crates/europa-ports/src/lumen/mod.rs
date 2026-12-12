// SPDX-License-Identifier: GPL-3.0-or-later
//! **Lumen** family: ports of VCV Audible Instruments (GPL-3.0-or-later, (C) 2016-2023 VCV)
//! and the Mutable Instruments eurorack DSP inside them (MIT, (C) 2012-2021 Emilie Gillet).
//! Panels and names are our own.

pub mod stmlib;
pub mod stmlib_tables;
pub mod plaits;
pub mod plaits_module;
pub mod clouds;
pub mod clouds_module;
pub mod braids;
pub mod braids_module;
pub mod rings;
pub mod rings_module;
pub mod neil;
pub mod neil_module;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin {
        plugin: "AudibleInstruments",
        model,
        license: "GPL-3.0-or-later (module), MIT (Mutable Instruments DSP)",
        copyright: "Copyright (C) 2016-2023 VCV; DSP Copyright (C) 2012-2021 Emilie Gillet",
    }
}
pub mod ripples;
pub mod branches;
pub mod veils;
