// SPDX-License-Identifier: MIT
//! The 16 Plaits synthesis engines (Copyright 2016-2021 Emilie Gillet, MIT).

pub mod additive;
pub mod chord;
pub mod drums;
pub mod fm;
pub mod grain;
pub mod modal;
pub mod string;
pub mod noise;
pub mod speech;
pub mod particle;
pub mod swarm;
pub mod virtual_analog;
pub mod waveshaping;
pub mod wavetable;

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::{Engine, PostProcessingSettings};

/// All engines in registration order (upstream `Voice::Init`).
pub fn make_all() -> Vec<(Box<dyn Engine>, PostProcessingSettings)> {
    let engines: [Box<dyn Engine>; 16] = [
        Box::new(virtual_analog::VirtualAnalogEngine::default()),
        Box::new(waveshaping::WaveshapingEngine::default()),
        Box::new(fm::FmEngine::default()),
        Box::new(grain::GrainEngine::default()),
        Box::new(additive::AdditiveEngine::default()),
        Box::new(wavetable::WavetableEngine::default()),
        Box::new(chord::ChordEngine::default()),
        Box::new(speech::SpeechEngine::default()),
        Box::new(swarm::SwarmEngine::default()),
        Box::new(noise::NoiseEngine::default()),
        Box::new(particle::ParticleEngine::default()),
        Box::new(string::StringEngine::default()),
        Box::new(modal::ModalEngine::default()),
        Box::new(drums::BassDrumEngine::default()),
        Box::new(drums::SnareDrumEngine::default()),
        Box::new(drums::HiHatEngine::default()),
    ];
    engines.into_iter().map(|e| (e, PostProcessingSettings::default())).collect()
}
