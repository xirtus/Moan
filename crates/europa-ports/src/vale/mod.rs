// SPDX-License-Identifier: GPL-3.0-or-later
//! **Vale** family: ports of ChowDSP's VCV modules by Jatin Chowdhury (GPL-3.0-or-later),
//! including the r8lib matrix exponential they use (LGPL, John Burkardt / Moler & Van Loan).
//! Panels and names are our own.

pub mod delay_line;
pub mod fdn;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "ChowDSP", model, license: "GPL-3.0-or-later", copyright: "Copyright (c) Jatin Chowdhury" }
}
