//! `SympElementsEngine`: `SympInstrument` wrapper around the Mutable Instruments Elements
//! modal physical-modeling voice, with 4-voice polyphony (or mono), 20 automatable parameters,
//! and 16 curated physical-modeling presets. Zero allocations in `process()`.

use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument};

use crate::elements::{Patch, Voice, BLOCK};
use crate::stmlib::soft_clip;

/// Maximum polyphonic voices (4 voices x 64 modes = 256 modal resonators).
pub const ELEMENTS_VOICES: usize = 4;
pub const NUM_PARAMS: usize = 20;

/// Parameter indices for [`SympElementsEngine`].
pub mod pid {
    pub const CONTOUR: usize = 0;
    pub const BOW_LEVEL: usize = 1;
    pub const BOW_TIMBRE: usize = 2;
    pub const BLOW_LEVEL: usize = 3;
    pub const BLOW_FLOW: usize = 4;
    pub const BLOW_TIMBRE: usize = 5;
    pub const STRIKE_LEVEL: usize = 6;
    pub const STRIKE_MALLET: usize = 7;
    pub const STRIKE_TIMBRE: usize = 8;
    pub const SIGNATURE: usize = 9;
    pub const GEOMETRY: usize = 10;
    pub const BRIGHTNESS: usize = 11;
    pub const DAMPING: usize = 12;
    pub const POSITION: usize = 13;
    pub const SPACE: usize = 14;
    pub const MOD_RATE: usize = 15;
    pub const MOD_OFFSET: usize = 16;
    pub const TUNE: usize = 17;
    pub const VOICE_MODE: usize = 18;
    pub const MASTER_GAIN: usize = 19;
}

const fn p(
    id: u32,
    name: &'static str,
    group: &'static str,
    min: f32,
    max: f32,
    default: f32,
    unit: &'static str,
    is_stepped: bool,
) -> ParamSpec {
    ParamSpec::new(id, name, group, min, max, default, unit, is_stepped)
}

/// Complete automatable parameter specification for `org.symp.elements`.
pub static ELEMENTS_PARAMS: [ParamSpec; NUM_PARAMS] = [
    p(0, "Contour", "Exciter", 0.0, 1.0, 0.82, "", false),
    p(1, "Bow Level", "Exciter", 0.0, 1.0, 0.78, "", false),
    p(2, "Bow Timbre", "Exciter", 0.0, 1.0, 0.62, "", false),
    p(3, "Blow Level", "Exciter", 0.0, 1.0, 0.0, "", false),
    p(4, "Blow Flow", "Exciter", 0.0, 1.0, 0.5, "", false),
    p(5, "Blow Timbre", "Exciter", 0.0, 1.0, 0.5, "", false),
    p(6, "Strike Level", "Exciter", 0.0, 1.0, 0.0, "", false),
    p(7, "Strike Mallet", "Exciter", 0.0, 1.0, 0.5, "", false),
    p(8, "Strike Timbre", "Exciter", 0.0, 1.0, 0.5, "", false),
    p(9, "Signature", "Exciter", 0.0, 1.0, 0.0, "", false),
    p(10, "Geometry", "Resonator", 0.0, 1.0, 0.42, "", false),
    p(11, "Brightness", "Resonator", 0.0, 1.0, 0.72, "", false),
    p(12, "Damping", "Resonator", 0.0, 1.0, 0.82, "", false),
    p(13, "Position", "Resonator", 0.0, 1.0, 0.30, "", false),
    p(14, "Space", "Resonator", 0.0, 1.0, 0.75, "", false),
    p(15, "Mod Rate", "Modulation", 0.05, 8.0, 0.45, "Hz", false),
    p(16, "Mod Offset", "Modulation", 0.0, 1.0, 0.15, "", false),
    p(17, "Tune", "Master", -24.0, 24.0, 0.0, "st", true),
    p(18, "Voice Mode", "Master", 0.0, 1.0, 0.0, "poly/mono", true),
    p(19, "Master Gain", "Master", 0.0, 1.5, 0.85, "", false),
];

/// Curated factory preset for SYMP Elements.
#[derive(Clone, Copy, Debug)]
pub struct ElementsPreset {
    pub name: &'static str,
    pub category: &'static str,
    pub patch: Patch,
    pub tune: f32,
    pub mono: bool,
    pub gain: f32,
}

/// 16 curated physical-modeling factory presets.
pub const ELEMENTS_PRESETS: [ElementsPreset; 16] = [
    // 0: Bowed Glass
    ElementsPreset {
        name: "Bowed Glass",
        category: "Glass",
        patch: Patch {
            exciter_envelope_shape: 0.82,
            exciter_bow_level: 0.78,
            exciter_bow_timbre: 0.62,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.0,
            exciter_strike_meta: 0.35,
            exciter_strike_timbre: 0.5,
            exciter_signature: 0.08,
            resonator_geometry: 0.42,
            resonator_brightness: 0.72,
            resonator_damping: 0.82,
            resonator_position: 0.30,
            modulation_hz: 0.45,
            resonator_modulation_offset: 0.15,
            space: 0.75,
        },
        tune: 0.0,
        mono: false,
        gain: 0.85,
    },
    // 1: Tibetan Bowl
    ElementsPreset {
        name: "Tibetan Bowl",
        category: "Bell",
        patch: Patch {
            exciter_envelope_shape: 0.88,
            exciter_bow_level: 0.24,
            exciter_bow_timbre: 0.48,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.82,
            exciter_strike_meta: 0.22,
            exciter_strike_timbre: 0.44,
            exciter_signature: 0.12,
            resonator_geometry: 0.68,
            resonator_brightness: 0.52,
            resonator_damping: 0.88,
            resonator_position: 0.42,
            modulation_hz: 0.35,
            resonator_modulation_offset: 0.18,
            space: 0.72,
        },
        tune: 0.0,
        mono: false,
        gain: 0.85,
    },
    // 2: Plucked Harp
    ElementsPreset {
        name: "Plucked Harp",
        category: "Pluck",
        patch: Patch {
            exciter_envelope_shape: 0.95,
            exciter_bow_level: 0.0,
            exciter_bow_timbre: 0.5,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.88,
            exciter_strike_meta: 0.56,
            exciter_strike_timbre: 0.62,
            exciter_signature: 0.05,
            resonator_geometry: 0.27,
            resonator_brightness: 0.64,
            resonator_damping: 0.68,
            resonator_position: 0.22,
            modulation_hz: 0.30,
            resonator_modulation_offset: 0.08,
            space: 0.45,
        },
        tune: 0.0,
        mono: false,
        gain: 0.88,
    },
    // 3: Bamboo Flute
    ElementsPreset {
        name: "Bamboo Flute",
        category: "Wind",
        patch: Patch {
            exciter_envelope_shape: 0.74,
            exciter_bow_level: 0.0,
            exciter_bow_timbre: 0.5,
            exciter_blow_level: 0.88,
            exciter_blow_meta: 0.42,
            exciter_blow_timbre: 0.58,
            exciter_strike_level: 0.0,
            exciter_strike_meta: 0.5,
            exciter_strike_timbre: 0.5,
            exciter_signature: 0.18,
            resonator_geometry: 0.27,
            resonator_brightness: 0.56,
            resonator_damping: 0.58,
            resonator_position: 0.35,
            modulation_hz: 0.55,
            resonator_modulation_offset: 0.10,
            space: 0.48,
        },
        tune: 0.0,
        mono: true,
        gain: 0.90,
    },
    // 4: Brass Bell
    ElementsPreset {
        name: "Brass Bell",
        category: "Bell",
        patch: Patch {
            exciter_envelope_shape: 0.95,
            exciter_bow_level: 0.0,
            exciter_bow_timbre: 0.5,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.95,
            exciter_strike_meta: 0.18,
            exciter_strike_timbre: 0.82,
            exciter_signature: 0.10,
            resonator_geometry: 0.76,
            resonator_brightness: 0.78,
            resonator_damping: 0.85,
            resonator_position: 0.28,
            modulation_hz: 0.40,
            resonator_modulation_offset: 0.14,
            space: 0.65,
        },
        tune: 0.0,
        mono: false,
        gain: 0.82,
    },
    // 5: Mallet Marimba
    ElementsPreset {
        name: "Mallet Marimba",
        category: "Mallet",
        patch: Patch {
            exciter_envelope_shape: 0.95,
            exciter_bow_level: 0.0,
            exciter_bow_timbre: 0.5,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.90,
            exciter_strike_meta: 0.30,
            exciter_strike_timbre: 0.38,
            exciter_signature: 0.0,
            resonator_geometry: 0.38,
            resonator_brightness: 0.42,
            resonator_damping: 0.46,
            resonator_position: 0.48,
            modulation_hz: 0.25,
            resonator_modulation_offset: 0.06,
            space: 0.35,
        },
        tune: 0.0,
        mono: false,
        gain: 0.90,
    },
    // 6: Granular Cloud
    ElementsPreset {
        name: "Granular Cloud",
        category: "Ambient",
        patch: Patch {
            exciter_envelope_shape: 0.68,
            exciter_bow_level: 0.18,
            exciter_bow_timbre: 0.55,
            exciter_blow_level: 0.62,
            exciter_blow_meta: 0.78,
            exciter_blow_timbre: 0.70,
            exciter_strike_level: 0.55,
            exciter_strike_meta: 0.92,
            exciter_strike_timbre: 0.66,
            exciter_signature: 0.40,
            resonator_geometry: 0.33,
            resonator_brightness: 0.68,
            resonator_damping: 0.86,
            resonator_position: 0.44,
            modulation_hz: 0.85,
            resonator_modulation_offset: 0.25,
            space: 0.92,
        },
        tune: 0.0,
        mono: false,
        gain: 0.80,
    },
    // 7: Resonant String
    ElementsPreset {
        name: "Resonant String",
        category: "Strings",
        patch: Patch {
            exciter_envelope_shape: 0.85,
            exciter_bow_level: 0.85,
            exciter_bow_timbre: 0.52,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.18,
            exciter_strike_meta: 0.52,
            exciter_strike_timbre: 0.45,
            exciter_signature: 0.05,
            resonator_geometry: 0.27,
            resonator_brightness: 0.58,
            resonator_damping: 0.64,
            resonator_position: 0.18,
            modulation_hz: 0.40,
            resonator_modulation_offset: 0.10,
            space: 0.42,
        },
        tune: 0.0,
        mono: false,
        gain: 0.85,
    },
    // 8: Metallic Gong
    ElementsPreset {
        name: "Metallic Gong",
        category: "Percussion",
        patch: Patch {
            exciter_envelope_shape: 0.92,
            exciter_bow_level: 0.0,
            exciter_bow_timbre: 0.5,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 1.0,
            exciter_strike_meta: 0.12,
            exciter_strike_timbre: 0.46,
            exciter_signature: 0.65,
            resonator_geometry: 0.90,
            resonator_brightness: 0.66,
            resonator_damping: 0.92,
            resonator_position: 0.36,
            modulation_hz: 0.28,
            resonator_modulation_offset: 0.22,
            space: 0.85,
        },
        tune: -12.0,
        mono: false,
        gain: 0.82,
    },
    // 9: Breath Pipe
    ElementsPreset {
        name: "Breath Pipe",
        category: "Wind",
        patch: Patch {
            exciter_envelope_shape: 0.78,
            exciter_bow_level: 0.0,
            exciter_bow_timbre: 0.5,
            exciter_blow_level: 0.96,
            exciter_blow_meta: 0.25,
            exciter_blow_timbre: 0.48,
            exciter_strike_level: 0.0,
            exciter_strike_meta: 0.5,
            exciter_strike_timbre: 0.5,
            exciter_signature: 0.35,
            resonator_geometry: 0.28,
            resonator_brightness: 0.46,
            resonator_damping: 0.62,
            resonator_position: 0.40,
            modulation_hz: 0.50,
            resonator_modulation_offset: 0.12,
            space: 0.55,
        },
        tune: 0.0,
        mono: false,
        gain: 0.86,
    },
    // 10: Kalimba Tine
    ElementsPreset {
        name: "Kalimba Tine",
        category: "Mallet",
        patch: Patch {
            exciter_envelope_shape: 0.95,
            exciter_bow_level: 0.0,
            exciter_bow_timbre: 0.5,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.92,
            exciter_strike_meta: 0.48,
            exciter_strike_timbre: 0.72,
            exciter_signature: 0.04,
            resonator_geometry: 0.35,
            resonator_brightness: 0.66,
            resonator_damping: 0.54,
            resonator_position: 0.26,
            modulation_hz: 0.30,
            resonator_modulation_offset: 0.08,
            space: 0.38,
        },
        tune: 0.0,
        mono: false,
        gain: 0.88,
    },
    // 11: Glass Harmonica
    ElementsPreset {
        name: "Glass Harmonica",
        category: "Glass",
        patch: Patch {
            exciter_envelope_shape: 0.68,
            exciter_bow_level: 0.68,
            exciter_bow_timbre: 0.78,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.0,
            exciter_strike_meta: 0.5,
            exciter_strike_timbre: 0.5,
            exciter_signature: 0.0,
            resonator_geometry: 0.31,
            resonator_brightness: 0.76,
            resonator_damping: 0.84,
            resonator_position: 0.34,
            modulation_hz: 0.28,
            resonator_modulation_offset: 0.16,
            space: 0.80,
        },
        tune: 12.0,
        mono: false,
        gain: 0.82,
    },
    // 12: Steel Drum
    ElementsPreset {
        name: "Steel Drum",
        category: "Percussion",
        patch: Patch {
            exciter_envelope_shape: 0.95,
            exciter_bow_level: 0.0,
            exciter_bow_timbre: 0.5,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.94,
            exciter_strike_meta: 0.34,
            exciter_strike_timbre: 0.78,
            exciter_signature: 0.15,
            resonator_geometry: 0.52,
            resonator_brightness: 0.72,
            resonator_damping: 0.48,
            resonator_position: 0.36,
            modulation_hz: 0.45,
            resonator_modulation_offset: 0.10,
            space: 0.45,
        },
        tune: 0.0,
        mono: false,
        gain: 0.86,
    },
    // 13: Sitar Drone
    ElementsPreset {
        name: "Sitar Drone",
        category: "World",
        patch: Patch {
            exciter_envelope_shape: 0.86,
            exciter_bow_level: 0.18,
            exciter_bow_timbre: 0.65,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.86,
            exciter_strike_meta: 0.64,
            exciter_strike_timbre: 0.84,
            exciter_signature: 0.45,
            resonator_geometry: 0.26,
            resonator_brightness: 0.74,
            resonator_damping: 0.78,
            resonator_position: 0.12,
            modulation_hz: 0.35,
            resonator_modulation_offset: 0.12,
            space: 0.52,
        },
        tune: 0.0,
        mono: false,
        gain: 0.84,
    },
    // 14: Ice Chimes
    ElementsPreset {
        name: "Ice Chimes",
        category: "Bell",
        patch: Patch {
            exciter_envelope_shape: 0.84,
            exciter_bow_level: 0.0,
            exciter_bow_timbre: 0.5,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.82,
            exciter_strike_meta: 0.88,
            exciter_strike_timbre: 0.86,
            exciter_signature: 0.22,
            resonator_geometry: 0.82,
            resonator_brightness: 0.88,
            resonator_damping: 0.80,
            resonator_position: 0.24,
            modulation_hz: 1.20,
            resonator_modulation_offset: 0.20,
            space: 0.88,
        },
        tune: 12.0,
        mono: false,
        gain: 0.80,
    },
    // 15: Cello Sul Ponticello
    ElementsPreset {
        name: "Cello Sul Ponticello",
        category: "Strings",
        patch: Patch {
            exciter_envelope_shape: 0.84,
            exciter_bow_level: 0.90,
            exciter_bow_timbre: 0.82,
            exciter_blow_level: 0.0,
            exciter_blow_meta: 0.5,
            exciter_blow_timbre: 0.5,
            exciter_strike_level: 0.08,
            exciter_strike_meta: 0.50,
            exciter_strike_timbre: 0.55,
            exciter_signature: 0.25,
            resonator_geometry: 0.27,
            resonator_brightness: 0.74,
            resonator_damping: 0.60,
            resonator_position: 0.08,
            modulation_hz: 0.35,
            resonator_modulation_offset: 0.12,
            space: 0.48,
        },
        tune: -12.0,
        mono: true,
        gain: 0.86,
    },
];

struct VoiceSlot {
    voice: Voice,
    note: u8,
    gate: bool,
    held_by_pedal: bool,
    strength: f32,
    age: u64,
    active: bool,
    silence_samples: u32,
}

impl VoiceSlot {
    fn new(sr: f32, seed: u32) -> Self {
        Self {
            voice: Voice::new(sr, seed),
            note: 60,
            gate: false,
            held_by_pedal: false,
            strength: 0.8,
            age: 0,
            active: false,
            silence_samples: 0,
        }
    }

    fn reset(&mut self) {
        self.voice.reset();
        self.gate = false;
        self.held_by_pedal = false;
        self.active = false;
        self.silence_samples = 0;
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.voice.set_sample_rate(sr);
        self.gate = false;
        self.held_by_pedal = false;
        self.active = false;
        self.silence_samples = 0;
    }
}

/// SYMP Elements polyphonic physical-modeling modal synthesizer.
pub struct SympElementsEngine {
    sr: f32,
    params: [f32; NUM_PARAMS],
    #[cfg(feature = "std")]
    voices: std::boxed::Box<[VoiceSlot]>,
    #[cfg(not(feature = "std"))]
    voices: [VoiceSlot; ELEMENTS_VOICES],
    tmp_l: [f32; BLOCK],
    tmp_r: [f32; BLOCK],
    pitch_bend: f32,
    mod_wheel: f32,
    cc_brightness: f32,
    aftertouch: f32,
    sustain: bool,
    age: u64,
    current_preset: usize,
}

impl SympElementsEngine {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.clamp(8_000.0, 192_000.0);
        let mut params = [0.0f32; NUM_PARAMS];
        for spec in ELEMENTS_PARAMS.iter() {
            params[spec.id as usize] = spec.default;
        }
        #[cfg(feature = "std")]
        let voices = {
            let mut v = std::vec::Vec::with_capacity(ELEMENTS_VOICES);
            for i in 0..ELEMENTS_VOICES {
                v.push(VoiceSlot::new(sr, (i as u32 + 1).wrapping_mul(0x9E37_79B9)));
            }
            v.into_boxed_slice()
        };
        #[cfg(not(feature = "std"))]
        let voices = core::array::from_fn(|i| {
            VoiceSlot::new(sr, (i as u32 + 1).wrapping_mul(0x9E37_79B9))
        });

        let mut engine = Self {
            sr,
            params,
            voices,
            tmp_l: [0.0; BLOCK],
            tmp_r: [0.0; BLOCK],
            pitch_bend: 0.0,
            mod_wheel: 0.0,
            cc_brightness: 0.0,
            aftertouch: 0.0,
            sustain: false,
            age: 0,
            current_preset: 0,
        };
        engine.load_preset(0);
        engine
    }

    pub fn current_preset(&self) -> usize {
        self.current_preset
    }

    #[inline]
    fn build_patch(&self) -> Patch {
        let p = &self.params;
        let mod_bright = (self.mod_wheel * 0.22 + self.cc_brightness * 0.35).clamp(-0.5, 0.5);
        let at_excite = self.aftertouch * 0.25;
        Patch {
            exciter_envelope_shape: p[pid::CONTOUR],
            exciter_bow_level: (p[pid::BOW_LEVEL] + at_excite * p[pid::BOW_LEVEL]).clamp(0.0, 1.0),
            exciter_bow_timbre: p[pid::BOW_TIMBRE],
            exciter_blow_level: (p[pid::BLOW_LEVEL] + at_excite * p[pid::BLOW_LEVEL])
                .clamp(0.0, 1.0),
            exciter_blow_meta: p[pid::BLOW_FLOW],
            exciter_blow_timbre: p[pid::BLOW_TIMBRE],
            exciter_strike_level: p[pid::STRIKE_LEVEL],
            exciter_strike_meta: p[pid::STRIKE_MALLET],
            exciter_strike_timbre: p[pid::STRIKE_TIMBRE],
            exciter_signature: p[pid::SIGNATURE],
            resonator_geometry: p[pid::GEOMETRY],
            resonator_brightness: (p[pid::BRIGHTNESS] + mod_bright).clamp(0.0, 1.0),
            resonator_damping: p[pid::DAMPING],
            resonator_position: p[pid::POSITION],
            modulation_hz: p[pid::MOD_RATE],
            resonator_modulation_offset: p[pid::MOD_OFFSET],
            space: p[pid::SPACE],
        }
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        if velocity <= 0.0 {
            self.note_off(note);
            return;
        }
        self.age = self.age.wrapping_add(1);
        let mono = self.params[pid::VOICE_MODE] >= 0.5;
        let idx = if mono {
            0
        } else {
            self.voices
                .iter()
                .position(|v| v.active && v.note == note)
                .or_else(|| self.voices.iter().position(|v| !v.active))
                .unwrap_or_else(|| {
                    let mut best = 0;
                    for (i, v) in self.voices.iter().enumerate() {
                        let b = &self.voices[best];
                        if (v.gate as u8, v.age) < (b.gate as u8, b.age) {
                            best = i;
                        }
                    }
                    best
                })
        };

        let slot = &mut self.voices[idx];
        if slot.gate {
            slot.voice.retrigger();
        }
        slot.note = note;
        slot.gate = true;
        slot.held_by_pedal = false;
        slot.strength = velocity.clamp(0.01, 1.0);
        slot.age = self.age;
        slot.active = true;
        slot.silence_samples = 0;
    }

    fn note_off(&mut self, note: u8) {
        for slot in self.voices.iter_mut() {
            if slot.active && slot.note == note && slot.gate {
                if self.sustain {
                    slot.held_by_pedal = true;
                } else {
                    slot.gate = false;
                }
            }
        }
    }

    fn handle_event(&mut self, kind: &SympEventKind) {
        match *kind {
            SympEventKind::NoteOn { note, velocity } => self.note_on(note, velocity),
            SympEventKind::NoteOff { note } => self.note_off(note),
            SympEventKind::PitchBend { semitones } => {
                self.pitch_bend = semitones.clamp(-24.0, 24.0);
            }
            SympEventKind::ControlChange { cc, value } => match cc {
                1 => self.mod_wheel = value.clamp(0.0, 1.0),
                64 => {
                    let down = value >= 0.5;
                    if self.sustain && !down {
                        for slot in self.voices.iter_mut() {
                            if slot.held_by_pedal {
                                slot.held_by_pedal = false;
                                slot.gate = false;
                            }
                        }
                    }
                    self.sustain = down;
                }
                74 => self.cc_brightness = (value.clamp(0.0, 1.0) - 0.5) * 2.0,
                120 => self.reset(),
                123 => {
                    self.sustain = false;
                    for slot in self.voices.iter_mut() {
                        slot.gate = false;
                        slot.held_by_pedal = false;
                    }
                }
                _ => {}
            },
            SympEventKind::ChannelPressure { pressure } => {
                self.aftertouch = pressure.clamp(0.0, 1.0);
            }
            SympEventKind::ParamSet { .. } => {}
            _ => {}
        }
    }

    fn render_slice(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        if n == 0 {
            return;
        }
        out_l[..n].fill(0.0);
        out_r[..n].fill(0.0);

        let patch = self.build_patch();
        let tune = self.params[pid::TUNE] + self.pitch_bend;
        let mono = self.params[pid::VOICE_MODE] >= 0.5;
        let voice_scale = if mono { 1.0 } else { 0.65 };
        let master = self.params[pid::MASTER_GAIN];
        let silence_limit = (self.sr * 0.35) as u32;

        let mut offset = 0;
        while offset < n {
            let chunk = BLOCK.min(n - offset);
            for slot in self.voices.iter_mut() {
                if !slot.active {
                    continue;
                }
                let midi = (slot.note as f32 + tune).clamp(12.0, 120.0);
                slot.voice.render(
                    &patch,
                    midi,
                    slot.strength,
                    slot.gate,
                    &mut self.tmp_l[..chunk],
                    &mut self.tmp_r[..chunk],
                );
                let mut peak = 0.0f32;
                for j in 0..chunk {
                    let l = self.tmp_l[j];
                    let r = self.tmp_r[j];
                    out_l[offset + j] += l * voice_scale;
                    out_r[offset + j] += r * voice_scale;
                    let a = l.abs().max(r.abs());
                    if a > peak {
                        peak = a;
                    }
                }
                if !slot.gate {
                    if peak < 1.0e-5 {
                        slot.silence_samples = slot.silence_samples.saturating_add(chunk as u32);
                        if slot.silence_samples >= silence_limit {
                            slot.active = false;
                        }
                    } else {
                        slot.silence_samples = 0;
                    }
                }
            }
            for j in 0..chunk {
                out_l[offset + j] = soft_clip(out_l[offset + j] * master);
                out_r[offset + j] = soft_clip(out_r[offset + j] * master);
            }
            offset += chunk;
        }
    }
}

impl SympInstrument for SympElementsEngine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.elements"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Elements"
    }

    fn category(&self) -> &'static str {
        "Physical"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &ELEMENTS_PARAMS
    }

    fn get_param(&self, id: u32) -> f32 {
        self.params.get(id as usize).copied().unwrap_or(0.0)
    }

    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(spec) = ELEMENTS_PARAMS.get(id as usize) {
            if value.is_finite() {
                self.params[id as usize] = spec.clamp(value);
            }
        }
    }

    fn preset_count(&self) -> usize {
        ELEMENTS_PRESETS.len()
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let index = index.min(ELEMENTS_PRESETS.len() - 1);
        let p = &ELEMENTS_PRESETS[index];
        PresetMeta {
            index,
            name: p.name,
            category: p.category,
            author: "SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let index = index.min(ELEMENTS_PRESETS.len() - 1);
        self.current_preset = index;
        let preset = &ELEMENTS_PRESETS[index];
        let pt = &preset.patch;
        self.params[pid::CONTOUR] = pt.exciter_envelope_shape;
        self.params[pid::BOW_LEVEL] = pt.exciter_bow_level;
        self.params[pid::BOW_TIMBRE] = pt.exciter_bow_timbre;
        self.params[pid::BLOW_LEVEL] = pt.exciter_blow_level;
        self.params[pid::BLOW_FLOW] = pt.exciter_blow_meta;
        self.params[pid::BLOW_TIMBRE] = pt.exciter_blow_timbre;
        self.params[pid::STRIKE_LEVEL] = pt.exciter_strike_level;
        self.params[pid::STRIKE_MALLET] = pt.exciter_strike_meta;
        self.params[pid::STRIKE_TIMBRE] = pt.exciter_strike_timbre;
        self.params[pid::SIGNATURE] = pt.exciter_signature;
        self.params[pid::GEOMETRY] = pt.resonator_geometry;
        self.params[pid::BRIGHTNESS] = pt.resonator_brightness;
        self.params[pid::DAMPING] = pt.resonator_damping;
        self.params[pid::POSITION] = pt.resonator_position;
        self.params[pid::SPACE] = pt.space;
        self.params[pid::MOD_RATE] = pt.modulation_hz;
        self.params[pid::MOD_OFFSET] = pt.resonator_modulation_offset;
        self.params[pid::TUNE] = preset.tune;
        self.params[pid::VOICE_MODE] = if preset.mono { 1.0 } else { 0.0 };
        self.params[pid::MASTER_GAIN] = preset.gain;
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.clamp(8_000.0, 192_000.0);
        for slot in self.voices.iter_mut() {
            slot.set_sample_rate(self.sr);
        }
        self.sustain = false;
    }

    fn reset(&mut self) {
        for slot in self.voices.iter_mut() {
            slot.reset();
        }
        self.sustain = false;
        self.pitch_bend = 0.0;
        self.mod_wheel = 0.0;
        self.cc_brightness = 0.0;
        self.aftertouch = 0.0;
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let len = out_l.len().min(out_r.len());
        let mut pos = 0usize;
        for ev in events {
            let at = (ev.sample_offset as usize).min(len);
            if at > pos {
                self.render_slice(&mut out_l[pos..at], &mut out_r[pos..at]);
                pos = at;
            }
            self.handle_event(&ev.kind);
        }
        if pos < len {
            self.render_slice(&mut out_l[pos..len], &mut out_r[pos..len]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::rms;

    #[test]
    fn all_16_presets_render_finite_audible_audio() {
        let mut engine = SympElementsEngine::new(48_000.0);
        assert_eq!(engine.instrument_id(), "org.symp.elements");
        assert_eq!(engine.display_name(), "SYMP Elements");
        assert_eq!(engine.preset_count(), 16);

        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];
        let note_on = [SympEvent {
            sample_offset: 0,
            kind: SympEventKind::NoteOn {
                note: 60,
                velocity: 0.85,
            },
        }];

        for idx in 0..engine.preset_count() {
            engine.reset();
            engine.load_preset(idx);
            let meta = engine.preset_meta(idx);
            assert!(!meta.name.is_empty());

            let mut peak = 0.0f32;
            for block in 0..40 {
                let evs = if block == 0 { &note_on[..] } else { &[] };
                engine.process(evs, &mut l, &mut r);
                assert!(
                    l.iter().chain(r.iter()).all(|s| s.is_finite() && s.abs() <= 1.0),
                    "preset {} ({}) produced invalid sample",
                    idx,
                    meta.name
                );
                peak = peak.max(rms(&l)).max(rms(&r));
            }
            assert!(
                peak > 1.0e-4,
                "preset {} ({}) was silent (peak rms {})",
                idx,
                meta.name,
                peak
            );
        }
    }

    #[test]
    fn polyphonic_chord_and_note_off_decay() {
        let mut engine = SympElementsEngine::new(48_000.0);
        engine.load_preset(2); // Plucked Harp (poly)
        let chord = [
            SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOn {
                    note: 60,
                    velocity: 0.8,
                },
            },
            SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOn {
                    note: 64,
                    velocity: 0.8,
                },
            },
            SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOn {
                    note: 67,
                    velocity: 0.8,
                },
            },
        ];
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];
        engine.process(&chord, &mut l, &mut r);
        assert!(engine.voices.iter().filter(|v| v.active).count() == 3);

        let mut early = 0.0f32;
        for _ in 0..16 {
            engine.process(&[], &mut l, &mut r);
            early = early.max(rms(&l));
        }
        assert!(early > 1.0e-3);

        let offs = [
            SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOff { note: 60 },
            },
            SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOff { note: 64 },
            },
            SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOff { note: 67 },
            },
        ];
        engine.process(&offs, &mut l, &mut r);
        assert!(engine.voices.iter().all(|v| !v.gate));
    }
}
