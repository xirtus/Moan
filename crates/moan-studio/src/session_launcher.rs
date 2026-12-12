//! Ableton / Logic Live Loops-style Session Clip Launcher for Moan Studio.
//!
//! Provides a Tracks × Scenes clip grid with:
//! - Global launch quantization (`Immediate`, `1/4`, `1/2`, `1 Bar`)
//! - Per-clip playback states (`Stopped`, `Queued`, `Playing`, `Stopping`)
//! - Per-clip follow actions (`Loop`, `Next`, `Prev`, `First`, `Random`, `Stop`)
//! - Scene launch across all tracks (with optional BPM override)
//! - Track stop and master Stop All
//! - Studio-grade `egui` grid panel integrated with [`Project`] tracks

use crate::model::Project;
use crate::theme::{ACCENT_ARIEL, ACCENT_BLUE, GRID_BG, PANEL, PANEL_RAISED, TEXT, TEXT_DIM};
use egui::{Align2, Color32, CornerRadius, FontId, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};

const BEAT_EPS: f64 = 1e-9;
const DEFAULT_SCENES: usize = 4;

/// Accent color for the Session Launcher button and active badges.
pub const ACCENT_SESSION: Color32 = ACCENT_ARIEL;

/// Global launch quantization grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchQuant {
    Immediate,
    Quarter,
    Half,
    Bar1,
}

impl LaunchQuant {
    pub const ALL: [Self; 4] = [Self::Immediate, Self::Quarter, Self::Half, Self::Bar1];

    pub fn label(self) -> &'static str {
        match self {
            Self::Immediate => "Immediate",
            Self::Quarter => "1/4",
            Self::Half => "1/2",
            Self::Bar1 => "1 Bar",
        }
    }

    /// Grid spacing in beats (`0.0` for [`LaunchQuant::Immediate`]).
    #[inline]
    pub fn grid_beats(self, beats_per_bar: f64) -> f64 {
        match self {
            Self::Immediate => 0.0,
            Self::Quarter => 1.0,
            Self::Half => 2.0,
            Self::Bar1 => beats_per_bar.max(1.0),
        }
    }
}

/// Action executed automatically after a clip finishes its follow duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowAction {
    Loop,
    Next,
    Prev,
    First,
    Random,
    Stop,
}

impl FollowAction {
    pub const ALL: [Self; 6] = [
        Self::Loop,
        Self::Next,
        Self::Prev,
        Self::First,
        Self::Random,
        Self::Stop,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Loop => "Loop",
            Self::Next => "Next",
            Self::Prev => "Prev",
            Self::First => "First",
            Self::Random => "Random",
            Self::Stop => "Stop",
        }
    }
}

/// Runtime playback state of a clip slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipPlayState {
    Stopped,
    Queued,
    Playing,
    Stopping,
}

/// A populated clip in the Tracks × Scenes session grid.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionClip {
    pub name: String,
    pub length_bars: u32,
    pub color: Color32,
    pub follow_action: FollowAction,
    pub follow_after_bars: u32,
    pub state: ClipPlayState,
    /// Optional index into `Project::tracks[t].regions`.
    pub region_idx: Option<usize>,
}

impl SessionClip {
    pub fn new(name: impl Into<String>, length_bars: u32, color: Color32) -> Self {
        let bars = length_bars.max(1);
        Self {
            name: name.into(),
            length_bars: bars,
            color,
            follow_action: FollowAction::Loop,
            follow_after_bars: bars,
            state: ClipPlayState::Stopped,
            region_idx: None,
        }
    }

    pub fn with_follow_action(mut self, action: FollowAction, after_bars: u32) -> Self {
        self.follow_action = action;
        self.follow_after_bars = after_bars.max(1);
        self
    }
}

/// A scene row in the Session Launcher with an optional tempo override.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionScene {
    pub name: String,
    pub tempo_bpm: Option<f32>,
}

impl SessionScene {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            tempo_bpm: None,
        }
    }

    pub fn with_tempo(mut self, bpm: f32) -> Self {
        self.tempo_bpm = Some(bpm.clamp(20.0, 300.0));
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PendingTrackAction {
    Launch { scene: usize, target_beat: f64 },
    Stop { target_beat: f64 },
}

impl PendingTrackAction {
    #[inline]
    fn target_beat(self) -> f64 {
        match self {
            Self::Launch { target_beat, .. } => target_beat,
            Self::Stop { target_beat } => target_beat,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct TrackRuntime {
    playing_scene: Option<usize>,
    play_start_beat: f64,
    pending: Option<PendingTrackAction>,
}

/// Lightweight events emitted by [`SessionState`] when clips transition to `Playing`,
/// tracks stop, or a scene overrides tempo. Consumed by the live engine loop in `main.rs`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionEvents {
    /// `(track, scene)` pairs that transitioned to [`ClipPlayState::Playing`].
    pub launched: Vec<(usize, usize)>,
    /// Track indices that stopped playing (via `stop_track`, `stop_all`, empty-slot launch, or follow action).
    pub stopped_tracks: Vec<usize>,
    /// Optional scene tempo override in BPM.
    pub tempo_override: Option<f64>,
}

impl SessionEvents {
    /// Returns `true` when no launches, track stops, or tempo overrides were emitted.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.launched.is_empty()
            && self.stopped_tracks.is_empty()
            && self.tempo_override.is_none()
    }
}

/// Complete Session Launcher state for desktop `moan-studio`.
#[derive(Clone, Debug)]
pub struct SessionState {
    pub scenes: Vec<SessionScene>,
    /// Clip grid indexed as `clips[track][scene]`.
    pub clips: Vec<Vec<Option<SessionClip>>>,
    pub quant: LaunchQuant,
    pub beats_per_bar: f64,
    pub current_beat: f64,
    pub selected_slot: Option<(usize, usize)>,
    /// Tempo override emitted by a launched scene, consumed by the UI/project loop.
    pub pending_tempo_bpm: Option<f32>,
    track_rt: Vec<TrackRuntime>,
    pending_scene: Option<(usize, f64)>,
    pending_events: SessionEvents,
    rng_state: u64,
    seeded_from_project: bool,
}

impl Default for SessionState {
    fn default() -> Self {
        Self::new(0, DEFAULT_SCENES)
    }
}

impl SessionState {
    /// Create a new `num_tracks × num_scenes` Session Launcher state.
    pub fn new(num_tracks: usize, num_scenes: usize) -> Self {
        let scenes = (0..num_scenes)
            .map(|s| SessionScene::new(format!("Scene {}", s + 1)))
            .collect();
        let clips = (0..num_tracks).map(|_| vec![None; num_scenes]).collect();
        let track_rt = vec![TrackRuntime::default(); num_tracks];
        Self {
            scenes,
            clips,
            quant: LaunchQuant::Bar1,
            beats_per_bar: 4.0,
            current_beat: 0.0,
            selected_slot: None,
            pending_tempo_bpm: None,
            track_rt,
            pending_scene: None,
            pending_events: SessionEvents::default(),
            rng_state: 0x9E37_79B9_7F4A_7C15,
            seeded_from_project: false,
        }
    }

    /// Synchronize grid dimensions and time signature with `Project`.
    /// On first call, populates initial clip slots from existing project regions.
    pub fn sync_with_project(&mut self, p: &mut Project) {
        let num = p.sig.0.max(1) as f64;
        let den = p.sig.1.max(1) as f64;
        self.beats_per_bar = (num * 4.0 / den).max(1.0);

        if self.scenes.is_empty() {
            for s in 0..DEFAULT_SCENES {
                self.scenes.push(SessionScene::new(format!("Scene {}", s + 1)));
            }
        }
        let num_scenes = self.scenes.len();
        let num_tracks = p.tracks.len();

        while self.clips.len() < num_tracks {
            self.clips.push(vec![None; num_scenes]);
            self.track_rt.push(TrackRuntime::default());
        }
        if self.clips.len() > num_tracks {
            self.clips.truncate(num_tracks);
            self.track_rt.truncate(num_tracks);
        }
        for row in &mut self.clips {
            if row.len() < num_scenes {
                row.resize(num_scenes, None);
            } else if row.len() > num_scenes {
                row.truncate(num_scenes);
            }
        }

        if !self.seeded_from_project && num_tracks > 0 {
            self.seeded_from_project = true;
            for (t, track) in p.tracks.iter().enumerate() {
                for (r_idx, reg) in track.regions.iter().take(num_scenes).enumerate() {
                    let bars = reg.len_bars.round().max(1.0) as u32;
                    let mut clip = SessionClip::new(reg.name.clone(), bars, track.color);
                    clip.region_idx = Some(r_idx);
                    self.clips[t][r_idx] = Some(clip);
                }
            }
        }

        if let Some(bpm) = self.pending_tempo_bpm.take() {
            p.tempo = bpm.clamp(20.0, 300.0);
        }
    }

    /// Append a new empty scene row to the grid.
    pub fn add_scene(&mut self) {
        let idx = self.scenes.len() + 1;
        self.scenes.push(SessionScene::new(format!("Scene {idx}")));
        for row in &mut self.clips {
            row.push(None);
        }
    }

    /// Place or replace a clip at `(track, scene)`.
    pub fn set_clip(&mut self, track: usize, scene: usize, clip: SessionClip) -> bool {
        if let Some(slot) = self.clips.get_mut(track).and_then(|r| r.get_mut(scene)) {
            *slot = Some(clip);
            true
        } else {
            false
        }
    }

    /// Remove a clip at `(track, scene)`.
    pub fn clear_clip(&mut self, track: usize, scene: usize) -> bool {
        if let Some(slot) = self.clips.get_mut(track).and_then(|r| r.get_mut(scene)) {
            if self.track_rt[track].playing_scene == Some(scene) {
                self.track_rt[track].playing_scene = None;
            }
            if let Some(PendingTrackAction::Launch { scene: s, .. }) = self.track_rt[track].pending
            {
                if s == scene {
                    self.track_rt[track].pending = None;
                }
            }
            *slot = None;
            true
        } else {
            false
        }
    }

    /// Returns the currently playing scene index on `track`, if any.
    #[inline]
    pub fn playing_scene(&self, track: usize) -> Option<usize> {
        self.track_rt.get(track).and_then(|rt| rt.playing_scene)
    }

    /// Returns the playback state of the clip at `(track, scene)`, if populated.
    #[inline]
    pub fn clip_state(&self, track: usize, scene: usize) -> Option<ClipPlayState> {
        self.clips
            .get(track)?
            .get(scene)?
            .as_ref()
            .map(|c| c.state)
    }

    #[inline]
    fn next_quant_beat(&self) -> Option<f64> {
        let grid = self.quant.grid_beats(self.beats_per_bar);
        if grid <= 0.0 {
            None
        } else {
            Some(((self.current_beat / grid).floor() + 1.0) * grid)
        }
    }

    /// Launch the clip at `(track, scene)`, respecting [`SessionState::quant`].
    /// Launching an empty slot stops `track` (Ableton Session View convention).
    pub fn launch_clip(&mut self, track: usize, scene: usize) {
        if track >= self.clips.len() || scene >= self.scenes.len() {
            return;
        }
        if self.clips[track][scene].is_none() {
            self.stop_track(track);
            return;
        }

        self.clear_pending_visuals(track);
        if let Some(target_beat) = self.next_quant_beat() {
            if let Some(clip) = self.clips[track][scene].as_mut() {
                clip.state = ClipPlayState::Queued;
            }
            self.track_rt[track].pending = Some(PendingTrackAction::Launch { scene, target_beat });
        } else {
            self.execute_clip_launch(track, scene, self.current_beat);
        }
    }

    /// Launch an entire scene row across all tracks, respecting [`SessionState::quant`].
    /// Tracks with a clip in `scene` launch it; tracks with an empty slot stop.
    pub fn launch_scene(&mut self, scene: usize) {
        if scene >= self.scenes.len() {
            return;
        }
        if let Some(target_beat) = self.next_quant_beat() {
            self.pending_scene = Some((scene, target_beat));
            for t in 0..self.clips.len() {
                self.clear_pending_visuals(t);
                if let Some(clip) = self.clips[t][scene].as_mut() {
                    clip.state = ClipPlayState::Queued;
                    self.track_rt[t].pending =
                        Some(PendingTrackAction::Launch { scene, target_beat });
                } else if let Some(playing) = self.track_rt[t].playing_scene {
                    if let Some(clip) = self.clips[t][playing].as_mut() {
                        clip.state = ClipPlayState::Stopping;
                    }
                    self.track_rt[t].pending = Some(PendingTrackAction::Stop { target_beat });
                }
            }
        } else {
            self.pending_scene = None;
            self.apply_scene_meta(scene);
            for t in 0..self.clips.len() {
                self.clear_pending_visuals(t);
                if self.clips[t][scene].is_some() {
                    self.execute_clip_launch(t, scene, self.current_beat);
                } else {
                    self.execute_track_stop(t);
                }
            }
        }
    }

    /// Stop playback on `track`, respecting [`SessionState::quant`].
    pub fn stop_track(&mut self, track: usize) {
        if track >= self.clips.len() {
            return;
        }
        self.clear_pending_visuals(track);
        if let Some(target_beat) = self.next_quant_beat() {
            if let Some(playing) = self.track_rt[track].playing_scene {
                if let Some(clip) = self.clips[track][playing].as_mut() {
                    clip.state = ClipPlayState::Stopping;
                }
                self.track_rt[track].pending = Some(PendingTrackAction::Stop { target_beat });
            }
        } else {
            self.execute_track_stop(track);
        }
    }

    /// Immediately stop all tracks and cancel all queued launches/stops.
    pub fn stop_all(&mut self) {
        self.pending_scene = None;
        for t in 0..self.clips.len() {
            self.track_rt[t].pending = None;
            if self.track_rt[t].playing_scene.take().is_some() {
                self.pending_events.stopped_tracks.push(t);
            }
            for clip in self.clips[t].iter_mut().flatten() {
                clip.state = ClipPlayState::Stopped;
            }
        }
    }

    /// Drains all accumulated [`SessionEvents`] since the last drain or [`SessionState::advance_beat`].
    pub fn drain_events(&mut self) -> SessionEvents {
        std::mem::take(&mut self.pending_events)
    }

    /// Advance the session clock to `beat`, committing any due quantized launches,
    /// stops, scene overrides, and per-clip follow actions in chronological order, and returning
    /// all [`SessionEvents`] emitted since the last drain.
    pub fn advance_beat(&mut self, beat: f64) -> SessionEvents {
        if !beat.is_finite() {
            return self.drain_events();
        }
        if beat < self.current_beat - BEAT_EPS {
            // Transport rewound or cycle-looped back.
            self.current_beat = beat;
            return self.drain_events();
        }

        // Process every scheduled event in chronological order up to `beat`.
        let mut guard = 0usize;
        while let Some(next_b) = self.earliest_due_beat(beat) {
            guard += 1;
            if guard > 1024 {
                break;
            }
            self.current_beat = next_b;

            // 1. Pending scene metadata
            if let Some((scene, due)) = self.pending_scene {
                if (due - next_b).abs() <= BEAT_EPS {
                    self.pending_scene = None;
                    self.apply_scene_meta(scene);
                }
            }

            // 2. Pending quantized track launches / stops
            let mut handled = vec![false; self.clips.len()];
            for t in 0..self.clips.len() {
                if let Some(action) = self.track_rt[t].pending {
                    if (action.target_beat() - next_b).abs() <= BEAT_EPS {
                        self.track_rt[t].pending = None;
                        handled[t] = true;
                        match action {
                            PendingTrackAction::Launch { scene, .. } => {
                                self.execute_clip_launch(t, scene, next_b);
                            }
                            PendingTrackAction::Stop { .. } => {
                                self.execute_track_stop(t);
                            }
                        }
                    }
                }
            }

            // 3. Per-clip follow actions for tracks not overridden above
            for t in 0..self.clips.len() {
                if handled[t] {
                    continue;
                }
                if let Some((from_scene, action)) = self.follow_action_due_at(t, next_b) {
                    self.execute_follow_action(t, from_scene, action, next_b);
                }
            }
        }

        self.current_beat = beat;
        self.drain_events()
    }

    // --- Internal execution helpers ---

    fn clear_pending_visuals(&mut self, track: usize) {
        if let Some(prev) = self.track_rt[track].pending.take() {
            match prev {
                PendingTrackAction::Launch { scene, .. } => {
                    let is_playing = self.track_rt[track].playing_scene == Some(scene);
                    if let Some(clip) = self.clips[track].get_mut(scene).and_then(|c| c.as_mut()) {
                        clip.state = if is_playing {
                            ClipPlayState::Playing
                        } else {
                            ClipPlayState::Stopped
                        };
                    }
                }
                PendingTrackAction::Stop { .. } => {
                    if let Some(playing) = self.track_rt[track].playing_scene {
                        if let Some(clip) =
                            self.clips[track].get_mut(playing).and_then(|c| c.as_mut())
                        {
                            clip.state = ClipPlayState::Playing;
                        }
                    }
                }
            }
        }
    }

    fn apply_scene_meta(&mut self, scene: usize) {
        if let Some(s) = self.scenes.get(scene) {
            if let Some(bpm) = s.tempo_bpm {
                self.pending_tempo_bpm = Some(bpm);
                self.pending_events.tempo_override = Some(f64::from(bpm));
            }
        }
    }

    fn execute_clip_launch(&mut self, track: usize, scene: usize, beat: f64) {
        if self.clips[track][scene].is_none() {
            return;
        }
        if let Some(prev) = self.track_rt[track].playing_scene {
            if prev != scene {
                if let Some(prev_clip) = self.clips[track][prev].as_mut() {
                    prev_clip.state = ClipPlayState::Stopped;
                }
            }
        }
        if let Some(clip) = self.clips[track][scene].as_mut() {
            clip.state = ClipPlayState::Playing;
        }
        self.track_rt[track].playing_scene = Some(scene);
        self.track_rt[track].play_start_beat = beat;
        self.pending_events.launched.push((track, scene));
    }

    fn execute_track_stop(&mut self, track: usize) {
        if let Some(prev) = self.track_rt[track].playing_scene.take() {
            if let Some(prev_clip) = self.clips[track][prev].as_mut() {
                prev_clip.state = ClipPlayState::Stopped;
            }
            self.pending_events.stopped_tracks.push(track);
        }
    }

    fn follow_action_due_beat(&self, track: usize) -> Option<f64> {
        let rt = self.track_rt[track];
        let scene = rt.playing_scene?;
        let clip = self.clips[track].get(scene)?.as_ref()?;
        if clip.follow_action == FollowAction::Loop || clip.follow_after_bars == 0 {
            return None;
        }
        let dur_beats = clip.follow_after_bars as f64 * self.beats_per_bar.max(1.0);
        if dur_beats <= 0.0 {
            return None;
        }
        Some(rt.play_start_beat + dur_beats)
    }

    fn follow_action_due_at(&self, track: usize, beat: f64) -> Option<(usize, FollowAction)> {
        let due = self.follow_action_due_beat(track)?;
        if (due - beat).abs() <= BEAT_EPS {
            let scene = self.track_rt[track].playing_scene?;
            let action = self.clips[track][scene].as_ref()?.follow_action;
            Some((scene, action))
        } else {
            None
        }
    }

    fn earliest_due_beat(&self, target_beat: f64) -> Option<f64> {
        let mut earliest: Option<f64> = None;
        let mut consider = |b: f64| {
            if b > self.current_beat - BEAT_EPS && b <= target_beat + BEAT_EPS {
                earliest = Some(match earliest {
                    Some(cur) => cur.min(b),
                    None => b,
                });
            }
        };

        if let Some((_, b)) = self.pending_scene {
            consider(b);
        }
        for t in 0..self.clips.len() {
            if let Some(p) = self.track_rt[t].pending {
                consider(p.target_beat());
            }
            if let Some(fa_b) = self.follow_action_due_beat(t) {
                consider(fa_b);
            }
        }
        earliest
    }

    fn populated_scenes(&self, track: usize) -> Vec<usize> {
        self.clips[track]
            .iter()
            .enumerate()
            .filter_map(|(i, c)| c.is_some().then_some(i))
            .collect()
    }

    fn next_rand_usize(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) as usize) % bound
    }

    fn execute_follow_action(
        &mut self,
        track: usize,
        from_scene: usize,
        action: FollowAction,
        beat: f64,
    ) {
        let populated = self.populated_scenes(track);
        if populated.is_empty() {
            return;
        }
        match action {
            FollowAction::Loop => {
                self.track_rt[track].play_start_beat = beat;
            }
            FollowAction::Stop => {
                self.execute_track_stop(track);
            }
            FollowAction::Next => {
                let target = populated
                    .iter()
                    .copied()
                    .find(|&s| s > from_scene)
                    .unwrap_or(populated[0]);
                self.execute_clip_launch(track, target, beat);
            }
            FollowAction::Prev => {
                let target = populated
                    .iter()
                    .copied()
                    .rev()
                    .find(|&s| s < from_scene)
                    .unwrap_or(*populated.last().unwrap());
                self.execute_clip_launch(track, target, beat);
            }
            FollowAction::First => {
                self.execute_clip_launch(track, populated[0], beat);
            }
            FollowAction::Random => {
                let idx = self.next_rand_usize(populated.len());
                self.execute_clip_launch(track, populated[idx], beat);
            }
        }
    }

    /// Fractional playback progress `[0.0, 1.0)` for a playing clip slot.
    fn clip_progress(&self, track: usize, scene: usize, current_beat: f64) -> Option<f32> {
        let rt = self.track_rt.get(track)?;
        if rt.playing_scene != Some(scene) {
            return None;
        }
        let clip = self.clips.get(track)?.get(scene)?.as_ref()?;
        let len_beats = (clip.length_bars.max(1) as f64) * self.beats_per_bar.max(1.0);
        let elapsed = (current_beat - rt.play_start_beat).max(0.0);
        Some(((elapsed % len_beats) / len_beats) as f32)
    }
}

/// Applies live [`SessionEvents`] to `project`:
/// - Applies any scene tempo override
/// - Unmutes tracks whose clips transitioned to `Playing` and solos their mapped `region_idx`
/// - Mutes tracks stopped by `stop_track` / `stop_all` when no clip is playing on that track
pub fn apply_session_events(
    project: &mut Project,
    session: &SessionState,
    events: &SessionEvents,
) {
    if events.is_empty() {
        return;
    }
    if let Some(bpm) = events.tempo_override {
        project.tempo = (bpm as f32).clamp(20.0, 300.0);
    }

    let mut song_dirty = false;
    for &(track_idx, scene_idx) in &events.launched {
        let Some(track) = project.tracks.get_mut(track_idx) else {
            continue;
        };
        track.mute = false;
        let target_region = session
            .clips
            .get(track_idx)
            .and_then(|row| row.get(scene_idx))
            .and_then(|slot| slot.as_ref())
            .and_then(|clip| clip.region_idx);
        if let Some(r_idx) = target_region {
            if r_idx < track.regions.len() {
                for (idx, reg) in track.regions.iter_mut().enumerate() {
                    let want_mute = idx != r_idx;
                    if reg.params.mute != want_mute {
                        reg.params.mute = want_mute;
                        song_dirty = true;
                    }
                }
            }
        }
    }

    for &track_idx in &events.stopped_tracks {
        if session.playing_scene(track_idx).is_none() {
            if let Some(track) = project.tracks.get_mut(track_idx) {
                track.mute = true;
            }
        }
    }

    if song_dirty {
        project.song_rev += 1;
    }
}

/// Render the Ableton / Logic Live Loops Session Launcher grid inside `ui`.
pub fn draw_session_launcher(
    ui: &mut Ui,
    p: &mut Project,
    state: &mut SessionState,
    current_beat: f64,
) {
    state.sync_with_project(p);

    egui::Frame::new()
        .fill(PANEL)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            // --- Top toolbar ---
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("SESSION LAUNCHER")
                        .strong()
                        .size(12.0)
                        .color(ACCENT_SESSION),
                );
                ui.separator();

                ui.label(RichText::new("Quant:").small().color(TEXT_DIM));
                for q in LaunchQuant::ALL {
                    let active = state.quant == q;
                    let btn = egui::Button::new(
                        RichText::new(q.label())
                            .size(11.0)
                            .color(if active { Color32::WHITE } else { TEXT }),
                    )
                    .fill(if active { ACCENT_BLUE } else { PANEL_RAISED })
                    .corner_radius(CornerRadius::same(4));
                    if ui.add(btn).clicked() {
                        state.quant = q;
                    }
                }

                ui.separator();
                let bpb = state.beats_per_bar.max(1.0);
                let bar = (current_beat / bpb).floor() as i64 + 1;
                let beat_in_bar = (current_beat % bpb).floor() as i64 + 1;
                ui.label(
                    RichText::new(format!("Bar {bar}.{beat_in_bar}"))
                        .monospace()
                        .size(11.5)
                        .color(TEXT_DIM),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let stop_btn = egui::Button::new(
                        RichText::new("■ Stop All").size(11.0).color(Color32::WHITE),
                    )
                    .fill(Color32::from_rgb(0xa8, 0x2c, 0x2c))
                    .corner_radius(CornerRadius::same(4));
                    if ui.add(stop_btn).clicked() {
                        state.stop_all();
                    }

                    let add_scene_btn = egui::Button::new(
                        RichText::new("+ Scene").size(11.0).color(TEXT),
                    )
                    .fill(PANEL_RAISED)
                    .corner_radius(CornerRadius::same(4));
                    if ui.add(add_scene_btn).clicked() {
                        state.add_scene();
                    }
                });
            });

            ui.add_space(4.0);

            if p.tracks.is_empty() {
                ui.label(
                    RichText::new("No tracks in project. Add a track to launch clips.")
                        .color(TEXT_DIM),
                );
                return;
            }

            // --- Tracks × Scenes Grid ---
            let col_w = 116.0_f32;
            let scene_col_w = 112.0_f32;
            let cell_h = 34.0_f32;
            let num_tracks = p.tracks.len();
            let num_scenes = state.scenes.len();

            ScrollArea::both()
                .id_salt("session_launcher_grid")
                .auto_shrink([false, false])
                .max_height((ui.available_height() - 28.0).max(80.0))
                .show(ui, |ui| {
                    // Header row: track names + M / S / Stop
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for t in 0..num_tracks {
                            let tr = &mut p.tracks[t];
                            egui::Frame::new()
                                .fill(PANEL_RAISED)
                                .corner_radius(CornerRadius::same(4))
                                .stroke(Stroke::new(1.0, tr.color.linear_multiply(0.75)))
                                .inner_margin(egui::Margin::symmetric(6, 4))
                                .show(ui, |ui| {
                                    ui.set_min_width(col_w - 12.0);
                                    ui.set_max_width(col_w - 12.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(&tr.name)
                                                .size(11.0)
                                                .strong()
                                                .color(TEXT),
                                        );
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 3.0;
                                            let m_btn = egui::Button::new(
                                                RichText::new("M").size(9.5).color(if tr.mute {
                                                    Color32::WHITE
                                                } else {
                                                    TEXT_DIM
                                                }),
                                            )
                                            .min_size(Vec2::new(18.0, 16.0))
                                            .fill(if tr.mute {
                                                Color32::from_rgb(0x2d, 0x7a, 0xff)
                                            } else {
                                                GRID_BG
                                            });
                                            if ui.add(m_btn).clicked() {
                                                tr.mute = !tr.mute;
                                            }

                                            let s_btn = egui::Button::new(
                                                RichText::new("S").size(9.5).color(if tr.solo {
                                                    Color32::BLACK
                                                } else {
                                                    TEXT_DIM
                                                }),
                                            )
                                            .min_size(Vec2::new(18.0, 16.0))
                                            .fill(if tr.solo {
                                                Color32::from_rgb(0xf5, 0xc2, 0x11)
                                            } else {
                                                GRID_BG
                                            });
                                            if ui.add(s_btn).clicked() {
                                                tr.solo = !tr.solo;
                                            }

                                            let stop_t = egui::Button::new(
                                                RichText::new("■").size(9.5).color(TEXT_DIM),
                                            )
                                            .min_size(Vec2::new(18.0, 16.0))
                                            .fill(GRID_BG);
                                            if ui.add(stop_t).on_hover_text("Stop Track").clicked()
                                            {
                                                state.stop_track(t);
                                            }
                                        });
                                    });
                                });
                        }

                        // Rightmost Master Scene column header
                        egui::Frame::new()
                            .fill(PANEL_RAISED)
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(6, 4))
                            .show(ui, |ui| {
                                ui.set_min_width(scene_col_w - 12.0);
                                ui.set_max_width(scene_col_w - 12.0);
                                ui.set_min_height(34.0);
                                ui.centered_and_justified(|ui| {
                                    ui.label(
                                        RichText::new("SCENES")
                                            .size(10.5)
                                            .strong()
                                            .color(TEXT_DIM),
                                    );
                                });
                            });
                    });

                    ui.add_space(4.0);

                    // Scene rows
                    for s in 0..num_scenes {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for t in 0..num_tracks {
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(col_w, cell_h), Sense::click());
                                let selected = state.selected_slot == Some((t, s));
                                let progress = state.clip_progress(t, s, current_beat);
                                let painter = ui.painter();

                                if let Some(clip) = &state.clips[t][s] {
                                    let (bg, border, glyph) = match clip.state {
                                        ClipPlayState::Playing => (
                                            clip.color.linear_multiply(0.55),
                                            Color32::from_rgb(0x2e, 0xe5, 0x8b),
                                            "▶",
                                        ),
                                        ClipPlayState::Queued => (
                                            clip.color.linear_multiply(0.38),
                                            Color32::from_rgb(0xf5, 0xc2, 0x11),
                                            "…",
                                        ),
                                        ClipPlayState::Stopping => (
                                            clip.color.linear_multiply(0.30),
                                            Color32::from_rgb(0xe5, 0x48, 0x4d),
                                            "■",
                                        ),
                                        ClipPlayState::Stopped => (
                                            if resp.hovered() {
                                                clip.color.linear_multiply(0.36)
                                            } else {
                                                clip.color.linear_multiply(0.24)
                                            },
                                            if selected {
                                                Color32::WHITE
                                            } else {
                                                clip.color.linear_multiply(0.65)
                                            },
                                            "▸",
                                        ),
                                    };
                                    painter.rect_filled(rect, CornerRadius::same(4), bg);
                                    painter.rect_stroke(
                                        rect,
                                        CornerRadius::same(4),
                                        Stroke::new(if selected { 1.6 } else { 1.1 }, border),
                                        egui::StrokeKind::Inside,
                                    );

                                    // Progress bar along the bottom edge when playing
                                    if let Some(frac) = progress {
                                        let bar_h = 3.0;
                                        let fill_w = (rect.width() - 4.0) * frac.clamp(0.0, 1.0);
                                        let bar_rect = egui::Rect::from_min_size(
                                            egui::pos2(rect.left() + 2.0, rect.bottom() - bar_h - 1.0),
                                            Vec2::new(fill_w, bar_h),
                                        );
                                        painter.rect_filled(
                                            bar_rect,
                                            CornerRadius::same(1),
                                            Color32::from_rgb(0x2e, 0xe5, 0x8b),
                                        );
                                    }

                                    let label = format!("{glyph} {}", clip.name);
                                    painter.text(
                                        egui::pos2(rect.left() + 6.0, rect.center().y - 1.0),
                                        Align2::LEFT_CENTER,
                                        label,
                                        FontId::proportional(11.0),
                                        Color32::WHITE,
                                    );
                                    painter.text(
                                        egui::pos2(rect.right() - 5.0, rect.center().y - 1.0),
                                        Align2::RIGHT_CENTER,
                                        format!("{}b", clip.length_bars),
                                        FontId::monospace(9.5),
                                        TEXT_DIM,
                                    );

                                    if resp.clicked() {
                                        state.selected_slot = Some((t, s));
                                        state.launch_clip(t, s);
                                    } else if resp.secondary_clicked() {
                                        state.selected_slot = Some((t, s));
                                    }
                                } else {
                                    // Empty slot: left click stops track, double-click/right-click creates clip
                                    let bg = if resp.hovered() {
                                        Color32::from_rgb(0x22, 0x22, 0x28)
                                    } else {
                                        GRID_BG
                                    };
                                    painter.rect_filled(rect, CornerRadius::same(4), bg);
                                    painter.rect_stroke(
                                        rect,
                                        CornerRadius::same(4),
                                        Stroke::new(
                                            1.0,
                                            if selected {
                                                ACCENT_BLUE
                                            } else {
                                                Color32::from_rgb(0x2a, 0x2a, 0x30)
                                            },
                                        ),
                                        egui::StrokeKind::Inside,
                                    );
                                    let hint = if resp.hovered() { "■ / + (R-click)" } else { "·" };
                                    painter.text(
                                        rect.center(),
                                        Align2::CENTER_CENTER,
                                        hint,
                                        FontId::proportional(9.5),
                                        TEXT_DIM,
                                    );
                                    if resp.clicked() {
                                        state.selected_slot = Some((t, s));
                                        state.stop_track(t);
                                    } else if resp.secondary_clicked() {
                                        let color = p.tracks[t].color;
                                        let clip = SessionClip::new(
                                            format!("Clip {}.{}", t + 1, s + 1),
                                            2,
                                            color,
                                        );
                                        state.set_clip(t, s, clip);
                                        state.selected_slot = Some((t, s));
                                    }
                                }
                            }

                            // Scene Launch button on the right
                            let scene_label = match state.scenes[s].tempo_bpm {
                                Some(bpm) => format!("▶ {} ({:.0})", state.scenes[s].name, bpm),
                                None => format!("▶ {}", state.scenes[s].name),
                            };
                            let scene_btn = egui::Button::new(
                                RichText::new(scene_label).size(11.0).color(TEXT),
                            )
                            .min_size(Vec2::new(scene_col_w, cell_h))
                            .fill(PANEL_RAISED)
                            .stroke(Stroke::new(1.0, ACCENT_SESSION.linear_multiply(0.5)))
                            .corner_radius(CornerRadius::same(4));
                            if ui.add(scene_btn).clicked() {
                                state.launch_scene(s);
                            }
                        });
                        ui.add_space(3.0);
                    }
                });

            // --- Compact Bottom Inspector for Selected Clip ---
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if let Some((t, s)) = state.selected_slot {
                    if let Some(clip) = state
                        .clips
                        .get_mut(t)
                        .and_then(|r| r.get_mut(s))
                        .and_then(|c| c.as_mut())
                    {
                        ui.label(
                            RichText::new(format!("Clip: {}", clip.name))
                                .strong()
                                .size(11.0)
                                .color(TEXT),
                        );
                        ui.separator();
                        ui.label(RichText::new("Follow:").small().color(TEXT_DIM));
                        for fa in FollowAction::ALL {
                            let on = clip.follow_action == fa;
                            let b = egui::Button::new(
                                RichText::new(fa.label())
                                    .size(10.5)
                                    .color(if on { Color32::WHITE } else { TEXT }),
                            )
                            .fill(if on { ACCENT_SESSION } else { PANEL_RAISED })
                            .corner_radius(CornerRadius::same(3));
                            if ui.add(b).clicked() {
                                clip.follow_action = fa;
                            }
                        }
                        ui.separator();
                        ui.label(RichText::new("Bars:").small().color(TEXT_DIM));
                        for bars in [1u32, 2, 4, 8] {
                            let on = clip.follow_after_bars == bars;
                            let b = egui::Button::new(
                                RichText::new(format!("{bars}"))
                                    .size(10.5)
                                    .color(if on { Color32::WHITE } else { TEXT }),
                            )
                            .fill(if on { ACCENT_BLUE } else { PANEL_RAISED })
                            .corner_radius(CornerRadius::same(3));
                            if ui.add(b).clicked() {
                                clip.length_bars = bars;
                                clip.follow_after_bars = bars;
                            }
                        }
                        if ui
                            .button(RichText::new("Clear").size(10.5).color(Color32::LIGHT_RED))
                            .clicked()
                        {
                            state.clear_clip(t, s);
                        }
                    } else {
                        ui.label(
                            RichText::new("Right-click any empty slot to create a clip. Click a clip to launch.")
                                .small()
                                .color(TEXT_DIM),
                        );
                    }
                } else {
                    ui.label(
                        RichText::new(
                            "Click any clip to launch • Click empty slot to stop track • Right-click empty slot to add clip",
                        )
                        .small()
                        .color(TEXT_DIM),
                    );
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantized_clip_launch_one_bar() {
        let mut st = SessionState::new(2, 4);
        st.quant = LaunchQuant::Bar1;
        st.beats_per_bar = 4.0;
        st.set_clip(0, 0, SessionClip::new("Kick Loop", 2, Color32::LIGHT_BLUE));

        // Advance partway into bar 1 (beat 1.5)
        st.advance_beat(1.5);
        st.launch_clip(0, 0);
        assert_eq!(st.clip_state(0, 0), Some(ClipPlayState::Queued));
        assert_eq!(st.playing_scene(0), None);

        // Still before bar 2 boundary (beat 3.9) -> remains queued
        st.advance_beat(3.9);
        assert_eq!(st.clip_state(0, 0), Some(ClipPlayState::Queued));
        assert_eq!(st.playing_scene(0), None);

        // Cross bar 2 boundary (beat 4.0) -> launches cleanly
        st.advance_beat(4.0);
        assert_eq!(st.clip_state(0, 0), Some(ClipPlayState::Playing));
        assert_eq!(st.playing_scene(0), Some(0));
    }

    #[test]
    fn scene_launch_across_multiple_tracks() {
        let mut st = SessionState::new(3, 2);
        st.quant = LaunchQuant::Immediate;

        st.set_clip(0, 0, SessionClip::new("Drums A", 1, Color32::RED));
        st.set_clip(1, 0, SessionClip::new("Bass A", 1, Color32::BLUE));
        st.set_clip(2, 0, SessionClip::new("Pad A", 2, Color32::GREEN));

        // Scene 1 populates tracks 0 and 2, leaves track 1 empty (should stop track 1)
        st.set_clip(0, 1, SessionClip::new("Drums B", 1, Color32::RED));
        st.set_clip(2, 1, SessionClip::new("Pad B", 2, Color32::GREEN));
        st.scenes[1] = SessionScene::new("Chorus").with_tempo(128.0);

        st.launch_scene(0);
        assert_eq!(st.playing_scene(0), Some(0));
        assert_eq!(st.playing_scene(1), Some(0));
        assert_eq!(st.playing_scene(2), Some(0));
        assert_eq!(st.clip_state(0, 0), Some(ClipPlayState::Playing));
        assert_eq!(st.clip_state(1, 0), Some(ClipPlayState::Playing));
        assert_eq!(st.clip_state(2, 0), Some(ClipPlayState::Playing));

        st.launch_scene(1);
        assert_eq!(st.playing_scene(0), Some(1));
        assert_eq!(st.playing_scene(1), None);
        assert_eq!(st.playing_scene(2), Some(1));
        assert_eq!(st.clip_state(0, 0), Some(ClipPlayState::Stopped));
        assert_eq!(st.clip_state(0, 1), Some(ClipPlayState::Playing));
        assert_eq!(st.clip_state(1, 0), Some(ClipPlayState::Stopped));
        assert_eq!(st.clip_state(2, 1), Some(ClipPlayState::Playing));
        assert_eq!(st.pending_tempo_bpm, Some(128.0));
    }

    #[test]
    fn follow_action_next_cycles_through_clips() {
        let mut st = SessionState::new(1, 3);
        st.quant = LaunchQuant::Immediate;
        st.beats_per_bar = 4.0;

        st.set_clip(
            0,
            0,
            SessionClip::new("A", 1, Color32::RED).with_follow_action(FollowAction::Next, 1),
        );
        st.set_clip(
            0,
            1,
            SessionClip::new("B", 1, Color32::GREEN).with_follow_action(FollowAction::Next, 1),
        );
        st.set_clip(
            0,
            2,
            SessionClip::new("C", 1, Color32::BLUE).with_follow_action(FollowAction::Next, 1),
        );

        st.launch_clip(0, 0);
        assert_eq!(st.playing_scene(0), Some(0));

        // After 1 bar (4 beats) -> advances to scene 1
        st.advance_beat(4.0);
        assert_eq!(st.playing_scene(0), Some(1));
        assert_eq!(st.clip_state(0, 0), Some(ClipPlayState::Stopped));
        assert_eq!(st.clip_state(0, 1), Some(ClipPlayState::Playing));

        // After 2 bars (8 beats) -> advances to scene 2
        st.advance_beat(8.0);
        assert_eq!(st.playing_scene(0), Some(2));
        assert_eq!(st.clip_state(0, 2), Some(ClipPlayState::Playing));

        // After 3 bars (12 beats) -> wraps back to scene 0
        st.advance_beat(12.0);
        assert_eq!(st.playing_scene(0), Some(0));
        assert_eq!(st.clip_state(0, 0), Some(ClipPlayState::Playing));
    }

    #[test]
    fn stop_all_stops_playing_and_clears_queued() {
        let mut st = SessionState::new(2, 2);
        st.quant = LaunchQuant::Immediate;
        st.set_clip(0, 0, SessionClip::new("Drums", 1, Color32::RED));
        st.set_clip(1, 0, SessionClip::new("Bass", 1, Color32::BLUE));
        st.set_clip(1, 1, SessionClip::new("Bass 2", 1, Color32::BLUE));

        st.launch_scene(0);
        assert_eq!(st.playing_scene(0), Some(0));
        assert_eq!(st.playing_scene(1), Some(0));

        // Queue a quantized clip on track 1 as well
        st.quant = LaunchQuant::Bar1;
        st.launch_clip(1, 1);
        assert_eq!(st.clip_state(1, 1), Some(ClipPlayState::Queued));

        // stop_all immediately stops every playing & queued clip
        st.stop_all();
        assert_eq!(st.playing_scene(0), None);
        assert_eq!(st.playing_scene(1), None);
        assert_eq!(st.clip_state(0, 0), Some(ClipPlayState::Stopped));
        assert_eq!(st.clip_state(1, 0), Some(ClipPlayState::Stopped));
        assert_eq!(st.clip_state(1, 1), Some(ClipPlayState::Stopped));

        // Advancing past bar boundary must not resurrect the cancelled queued clip
        st.advance_beat(8.0);
        assert_eq!(st.playing_scene(1), None);
        assert_eq!(st.clip_state(1, 1), Some(ClipPlayState::Stopped));
    }

    #[test]
    fn clip_launch_emits_exact_track_scene_event() {
        let mut st = SessionState::new(2, 3);
        st.quant = LaunchQuant::Bar1;
        st.beats_per_bar = 4.0;
        st.set_clip(0, 1, SessionClip::new("Lead Hook", 2, Color32::LIGHT_BLUE));
        st.set_clip(1, 2, SessionClip::new("Sub Bass", 1, Color32::LIGHT_GREEN));
        st.scenes[2] = SessionScene::new("Drop").with_tempo(132.0);

        // Queue track 0, scene 1 at beat 1.25 -> no event until bar boundary (beat 4.0)
        assert!(st.advance_beat(1.25).is_empty());
        st.launch_clip(0, 1);
        assert!(st.advance_beat(3.75).is_empty());

        let ev = st.advance_beat(4.0);
        assert_eq!(ev.launched, vec![(0, 1)]);
        assert!(ev.stopped_tracks.is_empty());
        assert_eq!(ev.tempo_override, None);

        // Subsequent advance with no transitions yields empty events
        assert!(st.advance_beat(5.0).is_empty());

        // Launch scene 2 (track 0 empty -> stops track 0; track 1 has clip -> launches (1, 2); tempo -> 132)
        st.launch_scene(2);
        let ev2 = st.advance_beat(8.0);
        assert_eq!(ev2.launched, vec![(1, 2)]);
        assert_eq!(ev2.stopped_tracks, vec![0]);
        assert_eq!(ev2.tempo_override, Some(132.0));

        // stop_all emits stopped_tracks for active track 1
        st.stop_all();
        let ev3 = st.drain_events();
        assert!(ev3.launched.is_empty());
        assert_eq!(ev3.stopped_tracks, vec![1]);
    }

    #[test]
    fn apply_session_events_unmutes_launched_region_and_mutes_stopped_track() {
        let mut p = Project::empty();
        // Ensure track 0 has two regions and starts muted
        p.tracks[0].mute = true;
        p.tracks[0].regions.push(crate::model::Region {
            name: "Intro".into(),
            start_bar: 1.0,
            len_bars: 2.0,
            notes: Vec::new(),
            controls: Vec::new(),
            folder: None,
            audio: None,
            params: crate::model::RegionParams::default(),
            generated: None,
        });
        p.tracks[0].regions.push(crate::model::Region {
            name: "Verse".into(),
            start_bar: 3.0,
            len_bars: 2.0,
            notes: Vec::new(),
            controls: Vec::new(),
            folder: None,
            audio: None,
            params: crate::model::RegionParams::default(),
            generated: None,
        });

        let mut st = SessionState::new(1, 2);
        st.quant = LaunchQuant::Immediate;
        let mut clip0 = SessionClip::new("Intro", 2, Color32::RED);
        clip0.region_idx = Some(0);
        let mut clip1 = SessionClip::new("Verse", 2, Color32::BLUE);
        clip1.region_idx = Some(1);
        st.set_clip(0, 0, clip0);
        st.set_clip(0, 1, clip1);

        let rev_before = p.song_rev;
        st.launch_clip(0, 1);
        let ev = st.drain_events();
        assert_eq!(ev.launched, vec![(0, 1)]);
        apply_session_events(&mut p, &st, &ev);

        assert!(!p.tracks[0].mute);
        assert!(p.tracks[0].regions[0].params.mute);
        assert!(!p.tracks[0].regions[1].params.mute);
        assert!(p.song_rev > rev_before);

        st.stop_track(0);
        let stop_ev = st.drain_events();
        assert_eq!(stop_ev.stopped_tracks, vec![0]);
        apply_session_events(&mut p, &st, &stop_ev);
        assert!(p.tracks[0].mute);
    }
}
