// SPDX-License-Identifier: GPL-3.0-or-later
//! **Meridian** family: ports of Bogaudio modules (Copyright (C) 2021 Matt Demanett,
//! GPL-3.0-or-later, https://github.com/bogaudio/BogaudioModules). Panels and names are our own.

pub mod base;
pub mod basic;
pub mod dsp;
pub mod gates;
pub mod lfo;
pub mod walk;
pub mod seq;
pub mod matrix;
pub mod vco;
pub mod dynamics;
pub mod multimode;

use crate::rack::Origin;

pub const SQUARE_ROOT_ONE_TENTH: f32 = 0.316_227_766_016_837_94;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "Bogaudio", model, license: "GPL-3.0-or-later", copyright: "Copyright (C) 2021 Matt Demanett" }
}

pub type Adsr = base::Bg<basic::AdsrM>;
pub type Mult = base::Bg<basic::MultM>;
pub type PolyMult = base::Bg<basic::PolyMultM>;
pub type Offset = base::Bg<basic::OffsetM>;
pub type Mix1 = base::Bg<basic::Mix1M>;
pub type Vca = base::Bg<basic::VcaM>;
pub type VcAmp = base::Bg<basic::VcAmpM>;
pub type Slew = base::Bg<gates::SlewM>;
pub type FlipFlop = base::Bg<gates::FlipFlopM>;
pub type DGate = base::Bg<gates::DGateM>;
pub type SampleHold = base::Bg<gates::SampleHoldM>;
pub type Lfo = base::Bg<lfo::LfoM>;
pub type EightFo = base::Bg<lfo::EightFoM>;
pub type Walk2 = base::Bg<walk::Walk2M>;
pub type AddrSeq = base::Bg<seq::AddrSeqM>;
pub type Matrix44 = base::Bg<matrix::Matrix44M>;
pub type Matrix81 = base::Bg<matrix::Matrix81M>;
pub type Unison = base::Bg<basic::UnisonM>;
pub type Vcm = base::Bg<basic::VcmM>;
pub type Vco = base::Bg<vco::VcoM>;
pub type Lvco = base::Bg<vco::LvcoM>;
pub type Pressor = base::Bg<dynamics::PressorM>;
pub type Vcf = base::Bg<multimode::VcfM>;
