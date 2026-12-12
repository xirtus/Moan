// SPDX-License-Identifier: GPL-3.0-or-later
//! Ports of `plaits/dsp/speech/*` (Copyright 2016 Emilie Gillet, MIT licence): the naive
//! formant synth, the SAM-inspired synth and the LPC10 synth with its word banks.
pub mod lpc_speech_synth;
pub mod lpc_speech_synth_controller;
pub mod lpc_speech_synth_words;
pub mod naive_speech_synth;
pub mod sam_speech_synth;
