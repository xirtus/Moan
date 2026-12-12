// SPDX-License-Identifier: GPL-3.0-or-later
//! **Breeze** family: ports of Rackwindows by Jens Robert Janke (MIT, Copyright (c) 2020),
//! itself a Rack adaptation of Chris Johnson's Airwindows plugins (MIT). Panels and names
//! are our own.

pub mod chorus;
pub mod mv;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin {
        plugin: "rackwindows",
        model,
        license: "MIT",
        copyright: "Copyright (c) 2020 Jens Robert Janke; Airwindows DSP Copyright (c) Chris Johnson",
    }
}

pub(crate) const GAIN_CUT: f64 = 0.03125;
pub(crate) const GAIN_BOOST: f64 = 32.0;
