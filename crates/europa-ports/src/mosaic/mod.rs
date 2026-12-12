// SPDX-License-Identifier: GPL-3.0-or-later
//! **Mosaic** family: ports of ML_modules by Martin Lueders (BSD-3-Clause / MIT,
//! Copyright (c) 2017 Martin Lueders). Panels and names are our own.

pub mod quantum;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "ML_modules", model, license: "BSD-3-Clause", copyright: "Copyright (c) 2017 Martin Lueders" }
}
