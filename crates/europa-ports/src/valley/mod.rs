// SPDX-License-Identifier: GPL-3.0-or-later
//! **Glacier** family: ports of ValleyRackFree modules (Copyright (C) 2020 Valley Audio Soft,
//! Dale Johnson, GPL-3.0-or-later, https://github.com/ValleyAudio/ValleyRackFree).
//! Panels and names are our own.

pub mod dsp;
pub mod plateau;
pub mod ota;
pub mod feline;
pub mod interzone;
pub mod terrorform;
pub mod terrorform_rom;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin {
        plugin: "Valley",
        model,
        license: "GPL-3.0-or-later",
        copyright: "Copyright (C) 2020 Valley Audio Soft, Dale Johnson",
    }
}

pub type Mesa = plateau::Plateau;
