// SPDX-License-Identifier: GPL-3.0-only
//! Pure-Rust port of FableSynth WT-1 wavetable synthesizer for Project SYMP & Moan Studio.

pub mod engine;
pub mod env;
pub mod filter;
pub mod fx;
pub mod lab_fx;
pub mod lfo;
pub mod params;
pub mod presets;
pub mod wavetables;

use engine::Engine;
use fx::Fx;
use params::{default_params, id_from_string, param_infos, symp_param_specs, NUM_PARAMS, PERF_AFTERTOUCH, PERF_MODWHEEL};
use presets::FACTORY_PRESETS;
use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument};

pub const INSTRUMENT_ID: &str = "org.symp.fablesynth";
pub const DISPLAY_NAME: &str = "FableSynth WT-1";

pub struct FableSynth {
    pub engine: Engine,
    pub fx: Fx,
    sr: f64,
    bpm: f64,
}

impl FableSynth {
    pub fn new(sample_rate: f32) -> Self {
        let sr = (sample_rate as f64).max(1.0);
        let mut s = Self {
            engine: Engine::new(sr),
            fx: Fx::new(sr),
            sr,
            bpm: 120.0,
        };
        s.load_preset(0);
        s
    }

    pub fn preset_name(index: usize) -> &'static str {
        FACTORY_PRESETS
            .get(index.min(FACTORY_PRESETS.len() - 1))
            .map_or("INIT", |p| p.name)
    }

    /// Install a user wavetable into slot `0..MAX_USER_TABLES` (table index `6 + slot`).
    pub fn set_user_table(&mut self, slot: usize, name: &str, frames: &[Vec<f32>]) {
        if slot >= params::MAX_USER_TABLES {
            return;
        }
        let tbl = std::sync::Arc::new(wavetables::build_user_table(name, frames));
        let idx = params::TABLE_NAMES.len() + slot;
        if idx < self.engine.tables.len() {
            self.engine.tables[idx] = tbl;
        }
    }

    /// Slice a mono audio buffer into up to 16×2048-sample frames and install as a band-limited user wavetable.
    pub fn load_user_audio(&mut self, slot: usize, name: &str, mono_samples: &[f32]) {
        if mono_samples.is_empty() {
            return;
        }
        let max_frames = wavetables::FRAMES;
        let frame_len = wavetables::SIZE;
        let num_frames = (mono_samples.len() / frame_len).clamp(1, max_frames);
        let mut frames = Vec::with_capacity(num_frames);
        for f in 0..num_frames {
            let start = f * frame_len;
            let mut buf = vec![0.0_f32; frame_len];
            for (i, dst) in buf.iter_mut().enumerate() {
                let src_idx = if mono_samples.len() >= start + frame_len {
                    start + i
                } else {
                    (i * mono_samples.len()) / frame_len
                };
                *dst = mono_samples[src_idx];
            }
            frames.push(buf);
        }
        self.set_user_table(slot, name, &frames);
    }

    pub fn render_raw(&mut self, out_l: &mut [f32], out_r: &mut [f32], n: usize) {
        self.engine.render(out_l, out_r, n);
        self.fx.set_params(&self.engine.p, self.bpm);
        self.fx.set_mod(&self.engine.fx_mod);
        self.fx.process(out_l, out_r, n);
    }
}

impl SympInstrument for FableSynth {
    fn instrument_id(&self) -> &'static str {
        INSTRUMENT_ID
    }

    fn display_name(&self) -> &'static str {
        DISPLAY_NAME
    }

    fn category(&self) -> &'static str {
        "Synth"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        symp_param_specs()
    }

    fn get_param(&self, id: u32) -> f32 {
        self.engine.pt.get(id as usize).copied().unwrap_or(0.0)
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx < NUM_PARAMS {
            let info = &param_infos()[idx];
            self.engine.pt[idx] = value.clamp(info.min, info.max);
        }
    }

    fn preset_count(&self) -> usize {
        FACTORY_PRESETS.len()
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let idx = index.min(FACTORY_PRESETS.len() - 1);
        PresetMeta {
            index: idx,
            name: FACTORY_PRESETS[idx].name,
            category: "Wavetable",
            author: "FableSynth",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let idx = index.min(FACTORY_PRESETS.len() - 1);
        let mut vals = default_params();
        for &(pid, val) in FACTORY_PRESETS[idx].params {
            if let Some(i) = id_from_string(pid) {
                let info = &param_infos()[i];
                vals[i] = val.clamp(info.min, info.max);
            }
        }
        self.engine.snap_params(&vals);
        self.fx.snap_params(&self.engine.p, self.bpm);
    }

    fn set_sample_rate(&mut self, sr: f32) {
        let sr64 = (sr as f64).max(1.0);
        if (sr64 - self.sr).abs() > 0.5 {
            self.sr = sr64;
            self.engine.prepare(sr64);
            self.fx.prepare(sr64);
            self.fx.set_params(&self.engine.p, self.bpm);
        }
    }

    fn set_tempo(&mut self, bpm: f32) {
        let b = (bpm as f64).clamp(20.0, 400.0);
        self.bpm = b;
        self.engine.bpm = b;
        self.engine.playing = true;
    }

    fn reset(&mut self) {
        self.engine.reset();
        self.fx.reset();
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        if n == 0 {
            return;
        }
        let mut ev_idx = 0usize;
        let mut pos = 0usize;

        while pos < n {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= pos {
                let ev = &events[ev_idx];
                match ev.kind {
                    SympEventKind::NoteOn { note, velocity } => {
                        let vel = (velocity as f64).clamp(0.0, 1.0);
                        self.engine.note_on(note as i32, vel);
                    }
                    SympEventKind::NoteOff { note } => {
                        self.engine.note_off(note as i32);
                    }
                    SympEventKind::PitchBend { semitones } => {
                        self.engine.bend = semitones as f64;
                    }
                    SympEventKind::ControlChange { cc, value } => {
                        if cc == 1 {
                            self.engine.pt[PERF_MODWHEEL] = value.clamp(0.0, 1.0);
                        } else if cc == 64 {
                            self.engine.set_sustain(value >= 0.5);
                        } else if cc == 120 || cc == 123 {
                            self.engine.panic();
                        }
                    }
                    SympEventKind::ChannelPressure { pressure } => {
                        self.engine.pt[PERF_AFTERTOUCH] = pressure.clamp(0.0, 1.0);
                    }
                    SympEventKind::ParamSet { id, norm } => {
                        let idx = id as usize;
                        if idx < NUM_PARAMS {
                            let info = &param_infos()[idx];
                            self.engine.pt[idx] = params::norm_to_value(info, norm);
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
            let run = next_ev - pos;
            if run > 0 {
                self.engine.render(&mut out_l[pos..pos + run], &mut out_r[pos..pos + run], run);
                self.fx.set_params(&self.engine.p, self.bpm);
                self.fx.set_mod(&self.engine.fx_mod);
                self.fx.process(&mut out_l[pos..pos + run], &mut out_r[pos..pos + run], run);
                pos += run;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_factory_presets_cleanly() {
        let mut synth = FableSynth::new(48000.0);
        let mut l = vec![0.0_f32; 1024];
        let mut r = vec![0.0_f32; 1024];
        let events = [SympEvent {
            sample_offset: 0,
            kind: SympEventKind::NoteOn { note: 60, velocity: 0.85 },
        }];
        for idx in 0..synth.preset_count() {
            synth.reset();
            synth.load_preset(idx);
            synth.process(&events, &mut l, &mut r);
            let peak = l.iter().chain(r.iter()).fold(0.0_f32, |acc, &x| {
                assert!(x.is_finite(), "non-finite sample in preset {idx}");
                acc.max(x.abs())
            });
            assert!(peak > 1e-4, "preset {idx} ({}) produced silence", FableSynth::preset_name(idx));
        }
    }

    #[test]
    fn matches_cpp_reference_wavetables_and_counts() {
        let synth = FableSynth::new(48000.0);
        assert_eq!(synth.param_specs().len(), 500);
        assert_eq!(synth.preset_count(), 69);

        let tables = wavetables::shared_factory_tables();
        assert_eq!(tables.len(), 6);
        let expected_rms = [
            ("PRIME", 0.584986_f64),
            ("BLOOM", 0.513706),
            ("PULSE", 0.150331),
            ("VOX", 0.306216),
            ("CHIME", 0.523838),
            ("GLITCH", 0.532728),
        ];
        for (i, (name, exp_rms)) in expected_rms.iter().enumerate() {
            assert_eq!(tables[i].name, *name);
            let sumsq: f64 = tables[i].data.iter().map(|&v| (v as f64) * (v as f64)).sum();
            let rms = (sumsq / (tables[i].data.len() as f64)).sqrt();
            assert!((rms - exp_rms).abs() < 1e-5, "table {name} rms {rms} != {exp_rms}");
        }
        let sq = wavetables::sub_square_table();
        let sq_sumsq: f64 = sq.iter().map(|&v| (v as f64) * (v as f64)).sum();
        let sq_rms = (sq_sumsq / (sq.len() as f64)).sqrt();
        assert!((sq_rms - 0.973001).abs() < 1e-5, "subsq rms {sq_rms} != 0.973001");
    }

    #[test]
    fn lab_fx_stages_and_user_wavetables_render_cleanly() {
        let mut synth = FableSynth::new(48000.0);
        // Load a custom user wavetable into slot 0 (table index 6)
        let saw: Vec<f32> = (0..wavetables::SIZE)
            .map(|i| 1.0 - 2.0 * (i as f32 / wavetables::SIZE as f32))
            .collect();
        synth.load_user_audio(0, "USER SAW", &saw);
        synth.set_param(params::OSCA_BASE as u32 + params::OSC_TABLE as u32, 6.0);

        // Enable all 5 LAB FX stages
        for pid in [
            params::FXCRUSH_ON,
            params::FXRESO_ON,
            params::FXSHIFT_ON,
            params::FXSPRAY_ON,
            params::FXGLITCH_ON,
        ] {
            synth.set_param(pid as u32, 1.0);
        }
        synth.set_tempo(128.0);

        let mut l = vec![0.0_f32; 4096];
        let mut r = vec![0.0_f32; 4096];
        let evs = [SympEvent {
            sample_offset: 0,
            kind: SympEventKind::NoteOn { note: 48, velocity: 0.9 },
        }];
        synth.process(&evs, &mut l, &mut r);
        let peak = l.iter().chain(r.iter()).fold(0.0_f32, |acc, &x| {
            assert!(x.is_finite());
            acc.max(x.abs())
        });
        assert!(peak > 1e-4, "user table + LAB FX produced silence");
    }

    #[test]
    fn deterministic_reset_and_sample_rate_invariance() {
        let mut synth = FableSynth::new(48000.0);
        synth.load_preset(1);
        let evs = [SympEvent {
            sample_offset: 0,
            kind: SympEventKind::NoteOn { note: 60, velocity: 0.8 },
        }];
        let mut l1 = vec![0.0_f32; 512];
        let mut r1 = vec![0.0_f32; 512];
        synth.process(&evs, &mut l1, &mut r1);

        synth.reset();
        let mut l2 = vec![0.0_f32; 512];
        let mut r2 = vec![0.0_f32; 512];
        synth.process(&evs, &mut l2, &mut r2);
        assert_eq!(l1, l2, "reset() must be bit-deterministic");
        assert_eq!(r1, r2, "reset() must be bit-deterministic");

        for sr in [44100.0_f32, 88200.0, 96000.0] {
            synth.set_sample_rate(sr);
            synth.process(&evs, &mut l2, &mut r2);
            assert!(l2.iter().chain(r2.iter()).all(|x| x.is_finite()));
        }
    }

    #[test]
    fn all_warp_modes_and_filter_types_render_cleanly() {
        let mut synth = FableSynth::new(48000.0);
        synth.set_param(params::OSCB_BASE as u32 + params::OSC_ON as u32, 1.0);
        let evs = [SympEvent {
            sample_offset: 0,
            kind: SympEventKind::NoteOn { note: 57, velocity: 0.85 },
        }];
        let mut l = vec![0.0_f32; 512];
        let mut r = vec![0.0_f32; 512];
        for w in 0..params::WARP_MODES.len() {
            synth.set_param(params::OSCA_WARP as u32, w as f32);
            synth.set_param(params::OSCA_WARPAMT as u32, 0.65);
            synth.set_param(params::FILTER1_BASE as u32 + params::FLT_TYPE as u32, (w % 7) as f32);
            synth.set_param(params::FILTER_ROUTE as u32, (w % 3) as f32);
            synth.process(&evs, &mut l, &mut r);
            assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()));
        }
    }
}
