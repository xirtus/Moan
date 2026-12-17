//! `SympInstrument` bridge for `symp-chimera` (MIT, physical-modeling FDTD airway vocal synth).

use symp_chimera::anatomy::human::{ArticKey, ArticPatch, BodyMix};
use symp_chimera::engine::Engine;
use symp_chimera::voice::human_voice::SourcePatch;
use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument};

pub const CHIMERA_PARAM_COUNT: usize = 14;

pub const CHIMERA_PARAM_SPECS: [ParamSpec; CHIMERA_PARAM_COUNT] = [
    ParamSpec::new(0, "Body Female", "Body", 0.0, 1.0, 0.0, "", false),
    ParamSpec::new(1, "Body Child", "Body", 0.0, 1.0, 0.0, "", false),
    ParamSpec::new(2, "Jaw Open", "Tract", 0.0, 1.0, 0.55, "", false),
    ParamSpec::new(3, "Tongue Front", "Tract", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(4, "Tongue Height", "Tract", 0.0, 1.0, 0.40, "", false),
    ParamSpec::new(5, "Lip Aperture", "Tract", 0.0, 1.0, 0.60, "", false),
    ParamSpec::new(6, "Lip Protrusion", "Tract", 0.0, 1.0, 0.30, "", false),
    ParamSpec::new(7, "Nasal Velum", "Tract", 0.0, 1.0, 0.05, "", false),
    ParamSpec::new(8, "Breathiness", "Source", 0.0, 1.0, 0.12, "", false),
    ParamSpec::new(9, "Tension", "Source", 0.0, 1.0, 0.45, "", false),
    ParamSpec::new(10, "Vocal Fry", "Source", 0.0, 1.0, 0.0, "", false),
    ParamSpec::new(11, "Roughness", "Source", 0.0, 1.0, 0.05, "", false),
    ParamSpec::new(12, "Vibrato Depth", "Source", 0.0, 100.0, 22.0, "ct", false),
    ParamSpec::new(13, "Vibrato Rate", "Source", 2.0, 10.0, 5.4, "Hz", false),
];

const CHIMERA_PRESETS: [(&str, &str, [f32; CHIMERA_PARAM_COUNT]); 6] = [
    (
        "Baritone Ah",
        "Vocals",
        [
            0.0, 0.0, 0.65, 0.35, 0.30, 0.65, 0.25, 0.04, 0.10, 0.50, 0.0, 0.05, 18.0, 5.2,
        ],
    ),
    (
        "Soprano Oh",
        "Vocals",
        [
            1.0, 0.0, 0.50, 0.25, 0.45, 0.40, 0.75, 0.05, 0.16, 0.55, 0.0, 0.02, 28.0, 5.8,
        ],
    ),
    (
        "Child Ee",
        "Vocals",
        [
            0.3, 0.9, 0.35, 0.85, 0.80, 0.55, 0.15, 0.04, 0.12, 0.42, 0.0, 0.02, 14.0, 5.5,
        ],
    ),
    (
        "Breathy Whisper",
        "Vocals",
        [
            0.7, 0.0, 0.52, 0.55, 0.50, 0.58, 0.30, 0.08, 0.75, 0.22, 0.0, 0.04, 10.0, 4.8,
        ],
    ),
    (
        "Nasal Tenor",
        "Vocals",
        [
            0.2, 0.0, 0.58, 0.45, 0.45, 0.62, 0.25, 0.65, 0.08, 0.72, 0.0, 0.08, 22.0, 5.6,
        ],
    ),
    (
        "Growl Fry",
        "Vocals",
        [
            0.0, 0.0, 0.70, 0.30, 0.32, 0.68, 0.35, 0.05, 0.18, 0.68, 0.65, 0.55, 12.0, 4.5,
        ],
    ),
];

// Host automation is normalized. The physical model expects distances in cm.
// Zero means closed jaws/lips, not negative overlap (used for stop consonants).
const TRACT: [(ArticKey, f64, f64); 5] = [
    (ArticKey::Jaw, 0.0, 2.6),
    (ArticKey::TbX, 1.0, 4.8),
    (ArticKey::TbY, 4.8, 9.2),
    (ArticKey::LipAp, 0.0, 2.4),
    (ArticKey::LipProt, 0.0, 1.5),
];

/// The native model's calibrated vowel targets, projected onto the five oral controls.
pub fn vowel_controls(ipa: &str, female: f32, child: f32) -> Option<[f32; 5]> {
    let body = BodyMix::new(female as f64, child as f64);
    let patch = symp_chimera::phonetics::planner::vowel_artic(ipa, body)?;
    let mut controls = [0.; 5];
    for (i, (key, min, max)) in TRACT.into_iter().enumerate() {
        controls[i] = ((patch.get(key)? - min) / (max - min)).clamp(0., 1.) as f32;
    }
    Some(controls)
}

pub struct SympChimeraEngine {
    sr: f32,
    engine: Engine,
    params: [f32; CHIMERA_PARAM_COUNT],
    active_note: Option<u8>,
}

impl SympChimeraEngine {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(16_000.0);
        let engine = Engine::new(sr as f64);
        let mut s = Self {
            sr,
            engine,
            params: CHIMERA_PRESETS[0].2,
            active_note: None,
        };
        s.apply_body();
        s.apply_tract_and_source();
        s
    }

    fn apply_body(&mut self) {
        self.engine
            .set_body(BodyMix::new(self.params[0] as f64, self.params[1] as f64));
        // Installing a physical body resets the oscillator to its default pitch.
        if let Some(note) = self.active_note {
            self.engine.set_source(&SourcePatch::f0(
                440.0 * 2.0_f64.powf((note as f64 - 69.0) / 12.0),
            ));
        }
    }

    fn apply_tract_and_source(&mut self) {
        let mut artic = ArticPatch::default();
        for (i, (key, min, max)) in TRACT.into_iter().enumerate() {
            artic.set(key, min + (max - min) * self.params[2 + i] as f64);
        }
        artic.set(ArticKey::Velum, self.params[7] as f64);
        self.engine.set_artic(&artic, None);

        let mut src = SourcePatch::default();
        src.breathiness = Some(self.params[8] as f64);
        src.tension = Some(self.params[9] as f64);
        src.fry = Some(self.params[10] as f64);
        src.roughness = Some(self.params[11] as f64);
        src.vibrato_depth = Some(self.params[12] as f64);
        src.vibrato_rate = Some(self.params[13] as f64);
        self.engine.set_source(&src);
    }
}

impl SympInstrument for SympChimeraEngine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.chimera"
    }

    fn display_name(&self) -> &'static str {
        "MoanVox"
    }

    fn category(&self) -> &'static str {
        "Vocals"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &CHIMERA_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        self.params.get(id as usize).copied().unwrap_or(0.0)
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if let Some(spec) = CHIMERA_PARAM_SPECS.get(idx) {
            let clamped = value.clamp(spec.min, spec.max);
            let prev = self.params[idx];
            self.params[idx] = clamped;
            if idx <= 1 {
                if clamped != prev {
                    self.apply_body();
                    self.apply_tract_and_source();
                }
            } else {
                self.apply_tract_and_source();
            }
        }
    }

    fn preset_count(&self) -> usize {
        CHIMERA_PRESETS.len()
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(CHIMERA_PRESETS.len() - 1);
        PresetMeta {
            index: i,
            name: CHIMERA_PRESETS[i].0,
            category: CHIMERA_PRESETS[i].1,
            author: "Jameson DH / SYMP",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let i = index.min(CHIMERA_PRESETS.len() - 1);
        self.params = CHIMERA_PRESETS[i].2;
        self.apply_body();
        self.apply_tract_and_source();
    }

    fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(16_000.0);
        if (sr - self.sr).abs() > 1.0 {
            self.sr = sr;
            self.engine = Engine::new(sr as f64);
            self.apply_body();
            self.apply_tract_and_source();
        }
    }

    fn reset(&mut self) {
        self.active_note = None;
        self.engine.set_gate(0.0);
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut cursor = 0usize;
        let mut ev_idx = 0usize;
        let mut mono = [0.0_f32; 512];

        while cursor < n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= cursor {
                match events[ev_idx].kind {
                    SympEventKind::NoteOn { note, velocity } if velocity > 0.0 => {
                        let f0 = 440.0 * (2.0_f64).powf((note as f64 - 69.0) / 12.0);
                        self.engine.set_source(&SourcePatch::f0(f0));
                        self.engine.set_gate(velocity.clamp(0.1, 1.0) as f64);
                        self.active_note = Some(note);
                    }
                    SympEventKind::NoteOff { note } | SympEventKind::NoteOn { note, .. } => {
                        if self.active_note == Some(note) {
                            self.engine.set_gate(0.0);
                            self.active_note = None;
                        }
                    }
                    _ => {}
                }
                ev_idx += 1;
            }

            let next_ev = if ev_idx < events.len() {
                (events[ev_idx].sample_offset as usize).min(n)
            } else {
                n
            };
            let chunk = (next_ev.saturating_sub(cursor))
                .max(1)
                .min(512)
                .min(n - cursor);
            self.engine.render(&mut mono[..chunk]);
            for k in 0..chunk {
                let s = (mono[k] * 1.4).tanh();
                out_l[cursor + k] = s;
                out_r[cursor + k] = s;
            }
            cursor += chunk;
        }
    }
}

#[cfg(test)]
mod moan_vox_tests {
    use super::*;

    #[test]
    fn tongue_controls_change_the_physical_voice_and_audio() {
        let render = |front, height| {
            let mut synth = SympChimeraEngine::new(48000.);
            synth.set_param(3, front);
            synth.set_param(4, height);
            let target = &synth.engine.voice().artic.target;
            assert!((target.get(ArticKey::TbX) - (1. + 3.8 * front as f64)).abs() < 1e-5);
            assert!((target.get(ArticKey::TbY) - (4.8 + 4.4 * height as f64)).abs() < 1e-5);
            let mut wave = vec![0.; 8192];
            synth.process(
                &[SympEvent {
                    sample_offset: 0,
                    kind: SympEventKind::NoteOn {
                        note: 69,
                        velocity: 1.,
                    },
                }],
                &mut wave,
                &mut vec![0.; 8192],
            );
            assert!(wave.iter().all(|s| s.is_finite()));
            assert!(wave.iter().any(|s| s.abs() > 1e-5));
            synth.set_param(0, 0.01);
            assert!((synth.engine.info().body.female - 0.01).abs() < 1e-6);
            assert_eq!(synth.engine.voice().source.f0, 440.);
            wave
        };
        let neutral = render(0.4, 0.4);
        for other in [render(0.7, 0.4), render(0.4, 0.7)] {
            assert!(neutral.iter().zip(other).any(|(x, y)| (x - y).abs() > 1e-4));
        }
    }

    #[test]
    fn source_controls_reach_the_voice() {
        let mut synth = SympChimeraEngine::new(48_000.);
        let params = [0.41, 0.63, 0.16, 0.22, 33., 5.67];
        for (i, value) in params.into_iter().enumerate() {
            synth.set_param(8 + i as u32, value);
        }
        let s = &synth.engine.voice().source;
        assert_eq!(
            [
                s.breathiness,
                s.tension,
                s.fry,
                s.roughness,
                s.vibrato_depth,
                s.vibrato_rate
            ],
            params.map(f64::from)
        );
    }

    #[test]
    fn calibrated_vowels_are_available() {
        for vowel in ["a", "i", "e", "o", "u"] {
            let controls = vowel_controls(vowel, 0.6, 0.1).expect(vowel);
            assert!(controls.iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }
}
