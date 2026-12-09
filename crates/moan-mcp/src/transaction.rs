// SPDX-License-Identifier: GPL-3.0-only
//! Atomic command safety layer (`snapshot -> validate -> apply -> readback -> rollback`)
//! and headless DAW session state backed by `prowave-project`, `prowave-engine`, and `moan-symp`.

use moan_symp::SympKind;
use prowave_engine::{
    Chain, Command, Engine, Fx, FxKind, NoteEvent, Pdc, SfPlayer, SignatureEvent, Song,
    TempoCurve, TempoEvent, TempoMap, TrackMix, MAX_FX_PARAMS, MAX_INSERTS, MAX_TRACKS,
};
use prowave_project::{InsertDoc, ProjectDoc, TrackDoc, TrackKindDoc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const MIN_BPM: f32 = 20.0;
pub const MAX_BPM: f32 = 300.0;
pub const MIN_GAIN_DB: f32 = -96.0;
pub const MAX_GAIN_DB: f32 = 6.0;
pub const DEFAULT_SAMPLE_RATE: u32 = 48_000;

/// Active SYMP instrument state bound to a track in the MCP DAW session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SympInstrumentState {
    pub id: String,
    pub preset: usize,
    pub params: Vec<f32>,
}

/// Active SYMP effect state bound to an insert slot on a track or the master bus.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SympFxState {
    pub id: String,
    pub preset: usize,
    pub params: Vec<f32>,
}

/// Self-contained headless DAW session for MCP automation and offline Mix Doctor analysis.
#[derive(Clone, Debug)]
pub struct McpDawSession {
    pub project: ProjectDoc,
    pub project_path: Option<PathBuf>,
    pub media_dir: PathBuf,
    pub song_rev: u64,
    pub sample_rate: u32,
    pub symp_instruments: BTreeMap<usize, SympInstrumentState>,
    pub symp_effects: BTreeMap<(usize, usize), SympFxState>,
    pub master_symp_effects: BTreeMap<usize, SympFxState>,
}

/// Pre-transaction snapshot restored atomically on validation, apply, or readback failure.
#[derive(Clone, Debug)]
pub struct DawSessionSnapshot {
    project: ProjectDoc,
    project_path: Option<PathBuf>,
    song_rev: u64,
    symp_instruments: BTreeMap<usize, SympInstrumentState>,
    symp_effects: BTreeMap<(usize, usize), SympFxState>,
    master_symp_effects: BTreeMap<usize, SympFxState>,
}

/// Structured transaction error returned when validation or post-condition readback fails.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionError {
    pub code: i32,
    pub stage: &'static str,
    pub message: String,
}

impl TransactionError {
    pub fn validation(message: impl Into<String>) -> Self {
        Self {
            code: -32602,
            stage: "validate",
            message: message.into(),
        }
    }

    pub fn apply(message: impl Into<String>) -> Self {
        Self {
            code: -32001,
            stage: "apply",
            message: message.into(),
        }
    }

    pub fn readback(message: impl Into<String>) -> Self {
        Self {
            code: -32002,
            stage: "readback",
            message: message.into(),
        }
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self {
            code: -32003,
            stage: "io",
            message: message.into(),
        }
    }
}

impl std::fmt::Display for TransactionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.stage, self.message)
    }
}

impl std::error::Error for TransactionError {}

/// Rendered stereo audio buffer from offline `prowave-engine` evaluation.
#[derive(Clone, Debug)]
pub struct RenderedAudio {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub sample_rate: u32,
}

impl Default for McpDawSession {
    fn default() -> Self {
        Self::new(ProjectDoc::default())
    }
}

impl McpDawSession {
    pub fn new(project: ProjectDoc) -> Self {
        let mut session = Self {
            project,
            project_path: None,
            media_dir: std::env::temp_dir().join("moan-mcp-media"),
            song_rev: 0,
            sample_rate: DEFAULT_SAMPLE_RATE,
            symp_instruments: BTreeMap::new(),
            symp_effects: BTreeMap::new(),
            master_symp_effects: BTreeMap::new(),
        };
        session.hydrate_symp_from_project();
        session
    }

    /// Creates a demo session with one ready-to-play software instrument track.
    pub fn with_default_track() -> Self {
        let mut project = ProjectDoc::default();
        project.tracks.push(TrackDoc {
            name: "Lead Synth".into(),
            kind: TrackKindDoc::Instrument,
            ..TrackDoc::default()
        });
        Self::new(project)
    }

    /// Opens a `.prowave` project archive from disk.
    pub fn open(path: &Path) -> Result<Self, TransactionError> {
        let media_dir = std::env::temp_dir().join("moan-mcp-media");
        let _ = std::fs::create_dir_all(&media_dir);
        let project = prowave_project::load(path, &media_dir)
            .map_err(|e| TransactionError::io(format!("failed to open {}: {e}", path.display())))?;
        let mut session = Self::new(project);
        session.project_path = Some(path.to_path_buf());
        session.media_dir = media_dir;
        verify_session_invariants(&session)?;
        Ok(session)
    }

    /// Opens `path` if provided, otherwise initializes a default demo session.
    pub fn from_path_or_default(path: Option<&Path>) -> Result<Self, TransactionError> {
        match path {
            Some(p) => Self::open(p),
            None => Ok(Self::with_default_track()),
        }
    }

    /// Saves the current project document to `path` (or the previously opened path).
    pub fn save(&mut self, path: Option<&Path>) -> Result<PathBuf, TransactionError> {
        let target = path
            .map(Path::to_path_buf)
            .or_else(|| self.project_path.clone())
            .ok_or_else(|| {
                TransactionError::validation("no project path specified and no project open")
            })?;
        if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| {
                TransactionError::io(format!(
                    "failed to create directory {}: {e}",
                    parent.display()
                ))
            })?;
        }
        prowave_project::save(&target, &self.project, &[]).map_err(|e| {
            TransactionError::io(format!("failed to save {}: {e}", target.display()))
        })?;
        self.project_path = Some(target.clone());
        Ok(target)
    }

    /// Captures a complete atomic rollback snapshot of the session.
    pub fn snapshot(&self) -> DawSessionSnapshot {
        DawSessionSnapshot {
            project: self.project.clone(),
            project_path: self.project_path.clone(),
            song_rev: self.song_rev,
            symp_instruments: self.symp_instruments.clone(),
            symp_effects: self.symp_effects.clone(),
            master_symp_effects: self.master_symp_effects.clone(),
        }
    }

    /// Atomically restores a previously captured snapshot.
    pub fn restore(&mut self, snapshot: DawSessionSnapshot) {
        self.project = snapshot.project;
        self.project_path = snapshot.project_path;
        self.song_rev = snapshot.song_rev;
        self.symp_instruments = snapshot.symp_instruments;
        self.symp_effects = snapshot.symp_effects;
        self.master_symp_effects = snapshot.master_symp_effects;
    }

    fn hydrate_symp_from_project(&mut self) {
        self.symp_instruments.clear();
        self.symp_effects.clear();
        self.master_symp_effects.clear();
        let sr = self.sample_rate as f32;

        for (track_idx, track) in self.project.tracks.iter().enumerate() {
            if let Some(symp_doc) = track.symp.as_ref() {
                if let Some(entry) = moan_symp::find_entry(&symp_doc.id) {
                    if entry.kind == SympKind::Instrument {
                        if let Some(mut inst) = moan_symp::instantiate_instrument(&symp_doc.id, sr) {
                            let count = inst.preset_count().max(1);
                            let preset = symp_doc.preset.min(count - 1);
                            inst.load_preset(preset);
                            let params: Vec<f32> = inst
                                .param_specs()
                                .iter()
                                .enumerate()
                                .map(|(idx, spec)| {
                                    let raw = symp_doc
                                        .params
                                        .get(idx)
                                        .copied()
                                        .filter(|v| v.is_finite())
                                        .unwrap_or_else(|| inst.get_param(spec.id));
                                    spec.clamp(raw)
                                })
                                .collect();
                            self.symp_instruments.insert(
                                track_idx,
                                SympInstrumentState {
                                    id: symp_doc.id.clone(),
                                    preset,
                                    params,
                                },
                            );
                        }
                    }
                }
            } else if let Some(id) = track.instrument.as_deref() {
                if let Some(entry) = moan_symp::find_entry(id) {
                    if entry.kind == SympKind::Instrument {
                        if let Some(inst) = moan_symp::instantiate_instrument(id, sr) {
                            let params = inst
                                .param_specs()
                                .iter()
                                .map(|spec| inst.get_param(spec.id))
                                .collect();
                            self.symp_instruments.insert(
                                track_idx,
                                SympInstrumentState {
                                    id: id.to_string(),
                                    preset: 0,
                                    params,
                                },
                            );
                        }
                    }
                }
            }
            for (slot_idx, ins) in track.fx.iter().enumerate() {
                if let Some(fx_state) = hydrate_symp_fx(ins, sr) {
                    self.symp_effects.insert((track_idx, slot_idx), fx_state);
                }
            }
        }

        for (slot_idx, ins) in self.project.master_fx.iter().enumerate() {
            if let Some(fx_state) = hydrate_symp_fx(ins, sr) {
                self.master_symp_effects.insert(slot_idx, fx_state);
            }
        }
    }

    /// Renders `bars` starting at `start_bar` deterministically offline through `prowave-engine`.
    /// When `track_index` is `Some(i)`, isolates track `i`. When `include_fx` is `false`, renders
    /// dry pre-FX audio for Mix Doctor pre/post FX comparison.
    pub fn render_audio(
        &self,
        track_index: Option<usize>,
        start_bar: f32,
        bars: f32,
        include_fx: bool,
    ) -> Result<RenderedAudio, TransactionError> {
        if let Some(idx) = track_index {
            validate_track_index(&self.project, idx)?;
        }
        if !start_bar.is_finite() || start_bar < 0.0 {
            return Err(TransactionError::validation(
                "start_bar must be finite and >= 0.0",
            ));
        }
        if !bars.is_finite() || bars <= 0.0 || bars > 64.0 {
            return Err(TransactionError::validation(
                "bars must be finite and within (0.0, 64.0]",
            ));
        }

        let sr = self.sample_rate.clamp(16_000, 192_000);
        let mut engine = Engine::offline(sr)
            .map_err(|e| TransactionError::apply(format!("offline engine init failed: {e}")))?;

        let tempo_map = build_tempo_map(&self.project);
        let sig_num = f64::from(self.project.sig.0.max(1));
        let sig_den = f64::from(self.project.sig.1.max(1));
        let beats_per_bar = sig_num * 4.0 / sig_den;

        let start_beat = f64::from(start_bar) * beats_per_bar;
        let end_beat = start_beat + f64::from(bars) * beats_per_bar;
        let duration_secs = (tempo_map.seconds_at(end_beat) - tempo_map.seconds_at(start_beat))
            .max(0.01);
        let total_frames = ((duration_secs * f64::from(sr)).round() as usize).max(1);

        let mut notes = Vec::new();
        let mut mixes = Vec::with_capacity(self.project.tracks.len());

        for (t_idx, track) in self.project.tracks.iter().enumerate() {
            let muted = match track_index {
                Some(only) => t_idx != only,
                None => track.mute,
            };
            mixes.push(TrackMix {
                gain_db: track.volume_db.clamp(MIN_GAIN_DB, MAX_GAIN_DB),
                mute: muted,
                solo: track_index == Some(t_idx) || (track_index.is_none() && track.solo),
                pan: track.pan.clamp(-1.0, 1.0),
            });

            if matches!(
                track.kind,
                TrackKindDoc::Instrument | TrackKindDoc::Drummer
            ) {
                for region in &track.regions {
                    if region.mute {
                        continue;
                    }
                    let reg_start_beat = f64::from(region.start_bar) * beats_per_bar;
                    for note in &region.notes {
                        let pitch = (i16::from(note.pitch)
                            + i16::from(track.transpose)
                            + i16::from(region.transpose))
                        .clamp(0, 127) as u8;
                        let vel = (i16::from(note.vel)
                            + i16::from(track.velocity)
                            + i16::from(region.velocity))
                        .clamp(1, 127) as u8;
                        let s = reg_start_beat + f64::from(note.start.max(0.0));
                        let e = s + f64::from(note.len.max(0.05));
                        notes.push(NoteEvent {
                            start_beat: s,
                            end_beat: e,
                            pitch,
                            vel,
                            track: t_idx as u16,
                        });
                    }
                }
            }
        }

        send_with_drain(&mut engine, Command::SetTempoMap(Box::new(tempo_map)));
        send_with_drain(
            &mut engine,
            Command::SetMasterGain {
                linear: self.project.master_vol.clamp(0.0, 2.0),
            },
        );
        send_with_drain(&mut engine, Command::SetSong(Box::new(Song::new(notes, mixes))));

        let mut track_latencies = vec![0usize; self.project.tracks.len()];
        for (t_idx, track) in self.project.tracks.iter().enumerate() {
            if t_idx >= MAX_TRACKS {
                break;
            }
            if let Some(symp) = self.symp_instruments.get(&t_idx) {
                if let Some(inst) = moan_symp::instantiate_block_instrument(
                    &symp.id,
                    sr as f32,
                    symp.preset,
                    &symp.params,
                ) {
                    let player = SfPlayer::instrument(inst, sr as f32);
                    send_with_drain(
                        &mut engine,
                        Command::SetTrackSoundFont {
                            track: t_idx as u16,
                            player: Some(Box::new(player)),
                        },
                    );
                }
            }

            if include_fx && !track.fx.is_empty() {
                let chain = build_chain(
                    &track.fx,
                    |slot| self.symp_effects.get(&(t_idx, slot)),
                    sr as f32,
                );
                let lat: usize = track
                    .fx
                    .iter()
                    .filter(|ins| !ins.bypass)
                    .map(|ins| insert_latency(ins, sr as f32))
                    .sum();
                track_latencies[t_idx] = lat;
                send_with_drain(
                    &mut engine,
                    Command::SetInserts {
                        track: t_idx as u16,
                        chain,
                    },
                );
            }
        }
        let max_latency = track_latencies.iter().copied().max().unwrap_or(0);
        if max_latency > 0 {
            for (t_idx, &lat) in track_latencies.iter().enumerate().take(MAX_TRACKS) {
                let comp = max_latency - lat;
                if comp > 0 {
                    send_with_drain(
                        &mut engine,
                        Command::SetPdc {
                            track: t_idx as u16,
                            pdc: Box::new(Pdc::new(comp, 0)),
                        },
                    );
                }
            }
        }

        if include_fx && !self.project.master_fx.is_empty() {
            let master_chain = build_chain(
                &self.project.master_fx,
                |slot| self.master_symp_effects.get(&slot),
                sr as f32,
            );
            send_with_drain(&mut engine, Command::SetMasterInserts(master_chain));
        }

        send_with_drain(&mut engine, Command::SetPosition { beat: start_beat });
        // Drain queued setup commands while transport is stopped.
        let mut warmup = [0.0f32; 64];
        engine
            .render_offline(&mut warmup)
            .map_err(|e| TransactionError::apply(format!("offline warmup failed: {e}")))?;

        send_with_drain(&mut engine, Command::Play);

        let mut left = Vec::with_capacity(total_frames);
        let mut right = Vec::with_capacity(total_frames);
        let mut scratch = [0.0f32; 512 * 2];
        let mut done = 0usize;
        while done < total_frames {
            let chunk = (total_frames - done).min(512);
            let buf = &mut scratch[..chunk * 2];
            engine
                .render_offline(buf)
                .map_err(|e| TransactionError::apply(format!("offline render failed: {e}")))?;
            for frame in buf.chunks_exact(2) {
                left.push(if frame[0].is_finite() { frame[0] } else { 0.0 });
                right.push(if frame[1].is_finite() { frame[1] } else { 0.0 });
            }
            done += chunk;
        }

        Ok(RenderedAudio {
            left,
            right,
            sample_rate: sr,
        })
    }
}

fn resolve_symp_fx_id(ins: &InsertDoc) -> Option<&str> {
    if let Some(id) = ins.symp_fx.as_deref() {
        return Some(id);
    }
    moan_symp::find_entry(&ins.kind)
        .filter(|e| e.kind == SympKind::Effect)
        .map(|e| e.id)
}

fn hydrate_symp_fx(ins: &InsertDoc, sr: f32) -> Option<SympFxState> {
    let symp_id = resolve_symp_fx_id(ins)?;
    let entry = moan_symp::find_entry(symp_id)?;
    if entry.kind != SympKind::Effect {
        return None;
    }
    let fx = moan_symp::instantiate_effect(symp_id, sr)?;
    let mut params = Vec::with_capacity(fx.param_specs().len());
    for (idx, spec) in fx.param_specs().iter().enumerate() {
        let v = if let Some(&norm) = ins.params.get(idx) {
            spec.min + norm.clamp(0.0, 1.0) * (spec.max - spec.min)
        } else {
            fx.get_param(spec.id)
        };
        params.push(spec.clamp(v));
    }
    Some(SympFxState {
        id: symp_id.to_string(),
        preset: 0,
        params,
    })
}

fn send_with_drain(engine: &mut Engine, cmd: Command) {
    if !engine.send(cmd) {
        let mut sink = [0.0f32; 32];
        let _ = engine.render_offline(&mut sink);
    }
}

fn build_tempo_map(project: &ProjectDoc) -> TempoMap {
    let mut tempos = vec![TempoEvent {
        beat: 0.0,
        bpm: project.tempo.clamp(MIN_BPM, MAX_BPM),
        curve: if project.tempo_ramp {
            TempoCurve::Linear
        } else {
            TempoCurve::Step
        },
    }];
    for tc in &project.tempo_changes {
        if tc.beat.is_finite() && tc.bpm.is_finite() {
            tempos.push(TempoEvent {
                beat: tc.beat.max(0.0),
                bpm: tc.bpm.clamp(MIN_BPM, MAX_BPM),
                curve: if tc.ramp {
                    TempoCurve::Linear
                } else {
                    TempoCurve::Step
                },
            });
        }
    }
    let mut sigs = vec![SignatureEvent {
        bar: 0,
        num: project.sig.0.max(1),
        den: project.sig.1.max(1),
    }];
    for sc in &project.sig_changes {
        sigs.push(SignatureEvent {
            bar: sc.bar,
            num: sc.num.max(1),
            den: sc.den.max(1),
        });
    }
    TempoMap::new(tempos, sigs)
}

fn insert_latency(ins: &InsertDoc, sr: f32) -> usize {
    if ins.vibe_forge.is_some()
        || ins.plugin.is_some()
        || resolve_symp_fx_id(ins).is_some()
    {
        return FxKind::Plugin.latency_samples(sr);
    }
    FxKind::from_name(&ins.kind)
        .map(|k| k.latency_samples(sr))
        .unwrap_or(0)
}

fn build_chain<'a>(
    inserts: &[InsertDoc],
    symp_lookup: impl Fn(usize) -> Option<&'a SympFxState>,
    sr: f32,
) -> Box<Chain> {
    let mut fxs = Vec::with_capacity(inserts.len());
    for (slot, ins) in inserts.iter().enumerate() {
        if let Some(symp_fx) = symp_lookup(slot) {
            let mut params = [0.5f32; MAX_FX_PARAMS];
            if let Some(mut plugin) =
                moan_symp::instantiate_block_effect(&symp_fx.id, sr, symp_fx.preset)
            {
                if let Some(raw_fx) = moan_symp::instantiate_effect(&symp_fx.id, sr) {
                    for (i, (spec, &val)) in
                        raw_fx.param_specs().iter().zip(&symp_fx.params).enumerate()
                    {
                        if i < MAX_FX_PARAMS {
                            let span = (spec.max - spec.min).max(1e-6);
                            let norm = ((val - spec.min) / span).clamp(0.0, 1.0);
                            params[i] = norm;
                            plugin.set_param(i, norm);
                        }
                    }
                }
                let mut fx = Fx::new(FxKind::Plugin, params, ins.bypass, sr);
                fx.set_plugin(plugin);
                fxs.push(fx);
                continue;
            }
        }
        if let Some(symp_id) = resolve_symp_fx_id(ins) {
            let mut params = [0.5f32; MAX_FX_PARAMS];
            for (dst, &src) in params.iter_mut().zip(&ins.params) {
                *dst = src.clamp(0.0, 1.0);
            }
            let mut fx = Fx::new(FxKind::Plugin, params, ins.bypass, sr);
            if let Some(plugin) = moan_symp::instantiate_block_effect(symp_id, sr, 0) {
                fx.set_plugin(plugin);
            }
            fxs.push(fx);
            continue;
        }
        if ins.vibe_forge.is_some() || ins.plugin.is_some() {
            let mut params = [0.5f32; MAX_FX_PARAMS];
            for (dst, &src) in params.iter_mut().zip(&ins.params) {
                if src.is_finite() {
                    *dst = src.clamp(0.0, 1.0);
                }
            }
            fxs.push(Fx::new(FxKind::Plugin, params, ins.bypass, sr));
            continue;
        }
        let kind = FxKind::from_name(&ins.kind).unwrap_or(FxKind::ChannelEq);
        let mut params = kind.defaults();
        for (dst, &src) in params.iter_mut().zip(&ins.params) {
            if src.is_finite() {
                *dst = src;
            }
        }
        fxs.push(Fx::new(kind, params, ins.bypass, sr));
    }
    Box::new(Chain::new(fxs))
}

/// Validates a track index against `MAX_TRACKS` and current project track count.
pub fn validate_track_index(
    project: &ProjectDoc,
    track_index: usize,
) -> Result<(), TransactionError> {
    if track_index >= MAX_TRACKS {
        return Err(TransactionError::validation(format!(
            "track_index {track_index} exceeds MAX_TRACKS ({MAX_TRACKS})"
        )));
    }
    if track_index >= project.tracks.len() {
        return Err(TransactionError::validation(format!(
            "track_index {track_index} out of bounds (project has {} tracks)",
            project.tracks.len()
        )));
    }
    Ok(())
}

/// Validates a MIDI pitch (`0..=127`).
pub fn validate_pitch(pitch: i64) -> Result<u8, TransactionError> {
    if !(0..=127).contains(&pitch) {
        return Err(TransactionError::validation(format!(
            "MIDI pitch {pitch} out of range 0..=127"
        )));
    }
    Ok(pitch as u8)
}

/// Validates a MIDI velocity (`1..=127`).
pub fn validate_velocity(velocity: i64) -> Result<u8, TransactionError> {
    if !(1..=127).contains(&velocity) {
        return Err(TransactionError::validation(format!(
            "MIDI velocity {velocity} out of range 1..=127"
        )));
    }
    Ok(velocity as u8)
}

/// Validates a track gain in dB (`-96.0..=+6.0`).
pub fn validate_gain_db(gain_db: f32) -> Result<f32, TransactionError> {
    if !gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        return Err(TransactionError::validation(format!(
            "gain_db {gain_db} out of range [{MIN_GAIN_DB}, {MAX_GAIN_DB}] dB"
        )));
    }
    Ok(gain_db)
}

/// Validates tempo BPM (`20.0..=300.0`).
pub fn validate_bpm(bpm: f32) -> Result<f32, TransactionError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(TransactionError::validation(format!(
            "bpm {bpm} out of range [{MIN_BPM}, {MAX_BPM}]"
        )));
    }
    Ok(bpm)
}

/// Validates a SYMP instrument catalog ID.
pub fn validate_symp_instrument_id(id: &str) -> Result<(), TransactionError> {
    let Some(entry) = moan_symp::find_entry(id) else {
        return Err(TransactionError::validation(format!(
            "unknown SYMP catalog ID '{id}'"
        )));
    };
    if entry.kind != SympKind::Instrument {
        return Err(TransactionError::validation(format!(
            "SYMP catalog ID '{id}' is an effect, not an instrument"
        )));
    }
    Ok(())
}

/// Validates a SYMP effect catalog ID.
pub fn validate_symp_effect_id(id: &str) -> Result<(), TransactionError> {
    let Some(entry) = moan_symp::find_entry(id) else {
        return Err(TransactionError::validation(format!(
            "unknown SYMP catalog ID '{id}'"
        )));
    };
    if entry.kind != SympKind::Effect {
        return Err(TransactionError::validation(format!(
            "SYMP catalog ID '{id}' is an instrument, not an effect"
        )));
    }
    Ok(())
}

/// Verifies full post-condition invariants on `McpDawSession` during readback.
pub fn verify_session_invariants(session: &McpDawSession) -> Result<(), TransactionError> {
    let p = &session.project;
    if p.tracks.len() > MAX_TRACKS {
        return Err(TransactionError::readback(format!(
            "track count {} exceeds MAX_TRACKS ({MAX_TRACKS})",
            p.tracks.len()
        )));
    }
    if !p.tempo.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&p.tempo) {
        return Err(TransactionError::readback(format!(
            "invalid session BPM {} (expected {MIN_BPM}..={MAX_BPM})",
            p.tempo
        )));
    }
    if p.sig.0 == 0 || p.sig.1 == 0 {
        return Err(TransactionError::readback("invalid time signature 0"));
    }
    if !p.master_vol.is_finite() || !(0.0..=2.0).contains(&p.master_vol) {
        return Err(TransactionError::readback(format!(
            "invalid master_vol {}",
            p.master_vol
        )));
    }

    for (t_idx, track) in p.tracks.iter().enumerate() {
        if !track.volume_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&track.volume_db) {
            return Err(TransactionError::readback(format!(
                "track {t_idx} volume_db {} out of bounds [{MIN_GAIN_DB}, {MAX_GAIN_DB}]",
                track.volume_db
            )));
        }
        if !track.pan.is_finite() || !(-1.0..=1.0).contains(&track.pan) {
            return Err(TransactionError::readback(format!(
                "track {t_idx} pan {} out of bounds [-1.0, 1.0]",
                track.pan
            )));
        }
        if track.fx.len() > MAX_INSERTS {
            return Err(TransactionError::readback(format!(
                "track {t_idx} insert count {} exceeds MAX_INSERTS ({MAX_INSERTS})",
                track.fx.len()
            )));
        }
        for (slot, ins) in track.fx.iter().enumerate() {
            verify_insert_doc(t_idx, slot, ins)?;
        }
        if let Some(ref symp) = track.symp {
            validate_symp_instrument_id(&symp.id)?;
            if symp.params.iter().any(|v| !v.is_finite()) {
                return Err(TransactionError::readback(format!(
                    "track {t_idx} TrackDoc.symp '{}' has non-finite parameter",
                    symp.id
                )));
            }
        }
        if let Some(ref vf) = track.vibe_forge {
            if vf.params.iter().any(|v| !v.is_finite()) {
                return Err(TransactionError::readback(format!(
                    "track {t_idx} TrackDoc.vibe_forge has non-finite parameter"
                )));
            }
        }
        for (r_idx, reg) in track.regions.iter().enumerate() {
            if !reg.start_bar.is_finite() || reg.start_bar < 0.0 {
                return Err(TransactionError::readback(format!(
                    "track {t_idx} region {r_idx} has invalid start_bar {}",
                    reg.start_bar
                )));
            }
            if !reg.len_bars.is_finite() || reg.len_bars <= 0.0 {
                return Err(TransactionError::readback(format!(
                    "track {t_idx} region {r_idx} has invalid len_bars {}",
                    reg.len_bars
                )));
            }
            for (n_idx, note) in reg.notes.iter().enumerate() {
                if note.pitch > 127 {
                    return Err(TransactionError::readback(format!(
                        "track {t_idx} region {r_idx} note {n_idx} pitch {} > 127",
                        note.pitch
                    )));
                }
                if note.vel == 0 || note.vel > 127 {
                    return Err(TransactionError::readback(format!(
                        "track {t_idx} region {r_idx} note {n_idx} velocity {} out of 1..=127",
                        note.vel
                    )));
                }
                if !note.start.is_finite()
                    || note.start < 0.0
                    || !note.len.is_finite()
                    || note.len <= 0.0
                {
                    return Err(TransactionError::readback(format!(
                        "track {t_idx} region {r_idx} note {n_idx} has invalid timing ({}, {})",
                        note.start, note.len
                    )));
                }
            }
        }
    }

    for (slot, ins) in p.master_fx.iter().enumerate() {
        verify_insert_doc(usize::MAX, slot, ins)?;
    }

    for (&t_idx, symp) in &session.symp_instruments {
        if t_idx >= p.tracks.len() {
            return Err(TransactionError::readback(format!(
                "symp_instruments references missing track {t_idx}"
            )));
        }
        validate_symp_instrument_id(&symp.id)?;
        if symp.params.iter().any(|v| !v.is_finite()) {
            return Err(TransactionError::readback(format!(
                "track {t_idx} SYMP instrument '{}' has non-finite parameter",
                symp.id
            )));
        }
    }

    for (&(t_idx, slot), symp_fx) in &session.symp_effects {
        let Some(track) = p.tracks.get(t_idx) else {
            return Err(TransactionError::readback(format!(
                "symp_effects references missing track {t_idx}"
            )));
        };
        if slot >= track.fx.len() {
            return Err(TransactionError::readback(format!(
                "symp_effects references missing slot {slot} on track {t_idx}"
            )));
        }
        validate_symp_effect_id(&symp_fx.id)?;
        if symp_fx.params.iter().any(|v| !v.is_finite()) {
            return Err(TransactionError::readback(format!(
                "track {t_idx} slot {slot} SYMP effect '{}' has non-finite parameter",
                symp_fx.id
            )));
        }
    }

    Ok(())
}

fn verify_insert_doc(track_idx: usize, slot: usize, ins: &InsertDoc) -> Result<(), TransactionError> {
    if ins.params.iter().any(|v| !v.is_finite()) {
        return Err(TransactionError::readback(format!(
            "track {track_idx} insert slot {slot} ('{}') contains non-finite parameter",
            ins.kind
        )));
    }
    if let Some(ref vf) = ins.vibe_forge {
        if vf.params.iter().any(|v| !v.is_finite()) {
            return Err(TransactionError::readback(format!(
                "track {track_idx} insert slot {slot} Vibe Forge contains non-finite parameter"
            )));
        }
        return Ok(());
    }
    if let Some(ref symp_id) = ins.symp_fx {
        let Some(entry) = moan_symp::find_entry(symp_id) else {
            return Err(TransactionError::readback(format!(
                "track {track_idx} insert slot {slot} has unknown SYMP effect ID '{symp_id}'"
            )));
        };
        if entry.kind != SympKind::Effect {
            return Err(TransactionError::readback(format!(
                "track {track_idx} insert slot {slot} SYMP ID '{symp_id}' is not an effect"
            )));
        }
        return Ok(());
    }
    if let Some(entry) = moan_symp::find_entry(&ins.kind) {
        if entry.kind != SympKind::Effect {
            return Err(TransactionError::readback(format!(
                "track {track_idx} insert slot {slot} SYMP ID '{}' is not an effect",
                ins.kind
            )));
        }
        return Ok(());
    }
    if ins.plugin.is_some() {
        return Ok(());
    }
    let Some(kind) = FxKind::from_name(&ins.kind) else {
        return Err(TransactionError::readback(format!(
            "track {track_idx} insert slot {slot} has unknown effect kind '{}'",
            ins.kind
        )));
    };
    for (p_idx, (&val, info)) in ins.params.iter().zip(kind.params()).enumerate() {
        if !(info.min..=info.max).contains(&val) {
            return Err(TransactionError::readback(format!(
                "track {track_idx} insert slot {slot} param {p_idx} ('{}') value {val} outside [{}, {}]",
                info.name, info.min, info.max
            )));
        }
    }
    Ok(())
}

/// Atomic transaction coordinator: `snapshot -> validate -> apply -> readback -> rollback`.
pub struct SessionTransaction;

impl SessionTransaction {
    /// Executes an atomic mutation against `session`, rolling back completely on any failure.
    pub fn run<V, A, R>(
        session: &mut McpDawSession,
        validate_fn: V,
        apply_fn: A,
    ) -> Result<R, TransactionError>
    where
        V: FnOnce(&McpDawSession) -> Result<(), TransactionError>,
        A: FnOnce(&mut McpDawSession) -> Result<R, TransactionError>,
    {
        Self::run_with_readback(session, validate_fn, apply_fn, |_| Ok(()))
    }

    /// Executes an atomic mutation with an additional custom post-condition readback check.
    pub fn run_with_readback<V, A, RB, R>(
        session: &mut McpDawSession,
        validate_fn: V,
        apply_fn: A,
        readback_fn: RB,
    ) -> Result<R, TransactionError>
    where
        V: FnOnce(&McpDawSession) -> Result<(), TransactionError>,
        A: FnOnce(&mut McpDawSession) -> Result<R, TransactionError>,
        RB: FnOnce(&McpDawSession) -> Result<(), TransactionError>,
    {
        // 1. Snapshot
        let snapshot = session.snapshot();

        // 2. Validate
        if let Err(err) = validate_fn(session) {
            session.restore(snapshot);
            return Err(err);
        }

        // 3. Apply
        let result = match apply_fn(session) {
            Ok(val) => {
                session.song_rev = session.song_rev.wrapping_add(1);
                val
            }
            Err(err) => {
                session.restore(snapshot);
                return Err(err);
            }
        };

        // 4. Readback verification
        if let Err(err) = verify_session_invariants(session).and_then(|()| readback_fn(session)) {
            // 5. Rollback
            session.restore(snapshot);
            return Err(err);
        }

        Ok(result)
    }
}
