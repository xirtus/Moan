// SPDX-License-Identifier: GPL-3.0-or-later
//! Ports of `src/common/dsp/effects/chowdsp/tape/` (Surge XT, GPL-3.0-or-later; Jatin
//! Chowdhury, from the CHOW Tape Model, <https://github.com/jatinchowdhury18/AnalogTapeModel>).
pub mod chew;
pub mod degrade;
pub mod hysteresis_ops;
pub mod hysteresis_processing;
pub mod hysteresis_processor;
pub mod loss_filter;
pub mod tone_control;
