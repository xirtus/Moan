// SPDX-License-Identifier: GPL-3.0-or-later
//! **Core** family: ports of VCV Fundamental (GPL-3.0-or-later, (c) 2016-2023 VCV,
//! https://github.com/VCVRack/Fundamental). Panels and names are our own.

use crate::rack::Origin;

pub mod adsr;
pub mod wavetable;
pub mod scope;
pub mod delay;
pub mod stereo;
pub mod sampling;
pub mod process;
pub mod logic;
pub mod seq3;
pub mod pitch;
pub mod random;
pub mod noise;
pub mod lfo;
pub mod mixing;
pub mod utility;
pub mod vcf;
pub mod vco;

pub(crate) const FUNDAMENTAL: Origin = Origin {
    plugin: "Fundamental",
    model: "",
    license: "GPL-3.0-or-later",
    copyright: "(c) 2016-2023 VCV",
};
