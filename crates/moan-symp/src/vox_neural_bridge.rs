//! Clean-room human neural singing instrument (`org.symp.vox_neural`) powered by
//! `symp_chimera::neural` (`CausalWavehaxV15` + `LiveVoiceMapperV15`).
//!
//! Strictly separated from the physical-tract / FDTD vocal model (`org.symp.chimera`):
//! - Accepts caller-supplied FP16 `.mvx1` models via [`SympVoxNeuralEngine::from_mvx1_bytes`]
//!   (or pre-parsed models via [`SympVoxNeuralEngine::from_models`]); no binary weights are bundled
//! - 4-voice polyphonic human singing pool (`NEURAL_POLY_VOICES = 4`) pre-allocated once on load
//! - Zero heap allocations during `note_on`, `note_off`, `set_param`, `load_preset`, `reset`, and
//!   `process()`
//! - Native `48 kHz` neural vocoder core with a zero-allocation linear resampler when host DAW
//!   `sample_rate != 48000` Hz.

use symp_chimera::neural::{CausalWavehaxV15, LiveMidiVoiceV15, LiveVoiceMapperV15, Mvx1Error};
use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument};

/// Number of pre-allocated independent neural vocal voices in the polyphonic pool.
pub const NEURAL_POLY_VOICES: usize = 4;

/// Number of live DAW automation parameters on `org.symp.vox_neural`.
pub const VOX_NEURAL_PARAM_COUNT: usize = 10;

/// Native sample rate of `CausalWavehaxV15`.
const NATIVE_SR: f32 = 48_000.0;

/// Pre-allocated chunk length for zero-alloc per-voice rendering.
const CHUNK_LEN: usize = 256;

/// Subtle stereo seating across the 4 voices (scaled by `Stereo Spread`).
const VOICE_PAN: [f32; NEURAL_POLY_VOICES] = [-0.35, -0.12, 0.12, 0.35];

/// All 10 live DAW controls for `Moan-VOX Human Neural`.
pub const VOX_NEURAL_PARAM_SPECS: [ParamSpec; VOX_NEURAL_PARAM_COUNT] = [
    ParamSpec::new(0, "Singer", "Voice", 0.0, 7.0, 0.0, "", true),
    ParamSpec::new(1, "Vowel X", "Formant", -1.0, 1.0, 0.05, "", false),
    ParamSpec::new(2, "Vowel Y", "Formant", -1.0, 1.0, 0.72, "", false),
    ParamSpec::new(3, "Effort", "Expression", 0.0, 1.0, 0.84, "", false),
    ParamSpec::new(4, "Breathiness", "Expression", 0.0, 1.0, 0.10, "", false),
    ParamSpec::new(5, "Tension", "Expression", -1.0, 1.0, 0.10, "", false),
    ParamSpec::new(6, "Vibrato Depth", "Vibrato", 0.0, 100.0, 26.0, "ct", false),
    ParamSpec::new(7, "Vibrato Rate", "Vibrato", 2.0, 10.0, 5.5, "Hz", false),
    ParamSpec::new(8, "Stereo Spread", "Output", 0.0, 1.0, 0.75, "", false),
    ParamSpec::new(9, "Output Gain", "Output", 0.0, 1.5, 0.85, "", false),
];

struct VoxNeuralPreset {
    name: &'static str,
    category: &'static str,
    params: [f32; VOX_NEURAL_PARAM_COUNT],
}

/// 8 clean-room human singer presets mapped 1:1 to `LiveVoiceMapperV15` singer embeddings `0..8`.
const VOX_NEURAL_PRESETS: [VoxNeuralPreset; 8] = [
    VoxNeuralPreset {
        name: "Soprano Bright",
        category: "Human Neural",
        params: [0.0, 0.05, 0.76, 0.86, 0.09, 0.12, 26.0, 5.5, 0.75, 0.85],
    },
    VoxNeuralPreset {
        name: "Opera Diva",
        category: "Human Neural",
        params: [1.0, 0.12, 0.84, 0.92, 0.08, 0.25, 32.0, 5.8, 0.80, 0.85],
    },
    VoxNeuralPreset {
        name: "Tenor Rock",
        category: "Human Neural",
        params: [2.0, 0.20, 0.65, 0.90, 0.10, 0.24, 24.0, 5.6, 0.70, 0.85],
    },
    VoxNeuralPreset {
        name: "Baritone Warm",
        category: "Human Neural",
        params: [3.0, -0.35, 0.45, 0.84, 0.10, -0.12, 22.0, 5.0, 0.75, 0.85],
    },
    VoxNeuralPreset {
        name: "Alto Soul",
        category: "Human Neural",
        params: [4.0, -0.10, 0.62, 0.85, 0.13, 0.04, 24.0, 5.2, 0.75, 0.85],
    },
    VoxNeuralPreset {
        name: "Soprano Light",
        category: "Human Neural",
        params: [5.0, 0.10, 0.70, 0.78, 0.16, 0.02, 20.0, 5.4, 0.75, 0.85],
    },
    VoxNeuralPreset {
        name: "Bass Deep",
        category: "Human Neural",
        params: [6.0, -0.48, 0.30, 0.82, 0.11, -0.22, 18.0, 4.8, 0.70, 0.88],
    },
    VoxNeuralPreset {
        name: "Tenor Clear",
        category: "Human Neural",
        params: [7.0, 0.05, 0.68, 0.84, 0.10, 0.08, 22.0, 5.4, 0.75, 0.85],
    },
];

#[inline]
fn sanitize(val: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if val.is_finite() { val.clamp(min, max) } else { fallback }
}

/// Transparent soft knee limiter above 0.90 so single voices stay untouched while 4-voice chords
/// never clip past `[-0.99, +0.99]`.
#[inline]
fn soft_limit(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1e-30 {
        return 0.0;
    }
    let ax = x.abs();
    if ax <= 0.90 {
        x
    } else {
        let excess = (ax - 0.90) / 0.09;
        let limited = 0.90 + 0.09 * excess.tanh();
        if x.is_sign_negative() { -limited } else { limited }
    }
}

/// 4-voice polyphonic pure-Rust human neural vocal instrument (`org.symp.vox_neural`).
pub struct SympVoxNeuralEngine {
    host_sr: f32,
    params: [f32; VOX_NEURAL_PARAM_COUNT],

    /// 4 pre-allocated independent neural voices (zero heap allocations after `new()`).
    voices: [Box<LiveMidiVoiceV15>; NEURAL_POLY_VOICES],
    voice_note: [Option<u8>; NEURAL_POLY_VOICES],
    voice_age: [u64; NEURAL_POLY_VOICES],
    voice_sustained: [bool; NEURAL_POLY_VOICES],
    age_counter: u64,

    // MIDI expression state
    sustain_pedal: bool,
    pitch_bend_semi: f32,
    mod_wheel: f32,
    cc_expression: f32,

    // Pre-allocated RT scratch buffers (zero heap allocations during `process()`).
    voice_scratch: [f32; CHUNK_LEN],
    native_l: [f32; CHUNK_LEN],
    native_r: [f32; CHUNK_LEN],
    native_len: usize,
    native_pos: usize,

    // Lightweight zero-alloc linear resampler state (active only when `host_sr != 48000`).
    rs_phase: f64,
    rs_prev_l: f32,
    rs_prev_r: f32,
    rs_curr_l: f32,
    rs_curr_r: f32,
    rs_primed: bool,
}

impl SympVoxNeuralEngine {
    /// Construct a new 4-voice `SympVoxNeuralEngine` from caller-supplied FP16 `.mvx1` buffers.
    ///
    /// Parses the `.mvx1` weights once and clones 3 sibling voices so all 4 polyphonic
    /// slots are pre-allocated up front — zero heap allocations occur on the real-time audio path.
    pub fn from_mvx1_bytes(
        sample_rate: f32,
        mapper_bytes: &[u8],
        vocoder_bytes: &[u8],
    ) -> Result<Self, Mvx1Error> {
        let mapper0 = LiveVoiceMapperV15::from_mvx1_bytes(mapper_bytes)?;
        let vocoder0 = CausalWavehaxV15::from_mvx1_bytes(vocoder_bytes)?;
        Ok(Self::from_models(sample_rate, mapper0, vocoder0))
    }

    /// Construct a new 4-voice `SympVoxNeuralEngine` from pre-loaded neural models.
    pub fn from_models(
        sample_rate: f32,
        mapper0: LiveVoiceMapperV15,
        vocoder0: CausalWavehaxV15,
    ) -> Self {
        let host_sr = if sample_rate.is_finite() {
            sample_rate.clamp(16_000.0, 192_000.0)
        } else {
            NATIVE_SR
        };

        let v0 = Box::new(LiveMidiVoiceV15::new(mapper0, vocoder0));
        let v1 = v0.clone();
        let v2 = v0.clone();
        let v3 = v0.clone();

        let mut engine = Self {
            host_sr,
            params: VOX_NEURAL_PRESETS[0].params,
            voices: [v0, v1, v2, v3],
            voice_note: [None; NEURAL_POLY_VOICES],
            voice_age: [0; NEURAL_POLY_VOICES],
            voice_sustained: [false; NEURAL_POLY_VOICES],
            age_counter: 0,
            sustain_pedal: false,
            pitch_bend_semi: 0.0,
            mod_wheel: 0.0,
            cc_expression: 1.0,
            voice_scratch: [0.0; CHUNK_LEN],
            native_l: [0.0; CHUNK_LEN],
            native_r: [0.0; CHUNK_LEN],
            native_len: 0,
            native_pos: 0,
            rs_phase: 0.0,
            rs_prev_l: 0.0,
            rs_prev_r: 0.0,
            rs_curr_l: 0.0,
            rs_curr_r: 0.0,
            rs_primed: false,
        };
        engine.sync_all_voice_params();
        engine
    }

    #[inline]
    fn sync_all_voice_params(&mut self) {
        let singer = self.params[0].round().clamp(0.0, 7.0) as usize;
        let vx = self.params[1];
        let vy = self.params[2];
        let effort = (self.params[3] * self.cc_expression).clamp(0.0, 1.2);
        let breath = self.params[4];
        let tension = self.params[5];
        let vib_depth = (self.params[6] + self.mod_wheel * 35.0).clamp(0.0, 120.0);
        let vib_rate = self.params[7];
        let bend = self.pitch_bend_semi;

        for v in &mut self.voices {
            v.set_singer(singer);
            v.set_vowel(vx, vy);
            v.set_expression(effort, breath, tension);
            v.set_vibrato(vib_depth, vib_rate);
            v.set_pitch_bend_semitones(bend);
        }
    }

    #[inline]
    fn allocate_voice_slot(&self, note: u8) -> usize {
        // 1. Reuse existing slot playing the exact same note (retrigger cleanly).
        for i in 0..NEURAL_POLY_VOICES {
            if self.voice_note[i] == Some(note) {
                return i;
            }
        }
        // 2. Prefer a completely idle (silent) voice slot.
        for i in 0..NEURAL_POLY_VOICES {
            if !self.voices[i].is_active() {
                return i;
            }
        }
        // 3. Prefer a released (non-gated) voice with the lowest envelope gain.
        let mut best_rel: Option<(usize, f32)> = None;
        for i in 0..NEURAL_POLY_VOICES {
            if !self.voices[i].is_gated() {
                let g = self.voices[i].env_gain();
                if best_rel.map_or(true, |(_, bg)| g < bg) {
                    best_rel = Some((i, g));
                }
            }
        }
        if let Some((idx, _)) = best_rel {
            return idx;
        }
        // 4. Steal the oldest active voice.
        let mut oldest_idx = 0usize;
        let mut oldest_age = self.voice_age[0];
        for i in 1..NEURAL_POLY_VOICES {
            if self.voice_age[i] < oldest_age {
                oldest_age = self.voice_age[i];
                oldest_idx = i;
            }
        }
        oldest_idx
    }

    #[inline]
    fn handle_event(&mut self, kind: SympEventKind) {
        match kind {
            SympEventKind::NoteOn { note, velocity } => {
                if velocity <= 1e-4 {
                    self.handle_note_off(note);
                    return;
                }
                let slot = self.allocate_voice_slot(note);
                self.age_counter = self.age_counter.wrapping_add(1);
                self.voice_note[slot] = Some(note);
                self.voice_age[slot] = self.age_counter;
                self.voice_sustained[slot] = false;
                self.voices[slot].note_on(note, velocity);
            }
            SympEventKind::NoteOff { note } => {
                self.handle_note_off(note);
            }
            SympEventKind::PitchBend { semitones } => {
                if semitones.is_finite() {
                    self.pitch_bend_semi = semitones.clamp(-24.0, 24.0);
                    for v in &mut self.voices {
                        v.set_pitch_bend_semitones(self.pitch_bend_semi);
                    }
                }
            }
            SympEventKind::ControlChange { cc, value } => {
                let val = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
                match cc {
                    1 => {
                        self.mod_wheel = val;
                        self.sync_all_voice_params();
                    }
                    11 => {
                        self.cc_expression = val.max(0.05);
                        self.sync_all_voice_params();
                    }
                    64 => {
                        let down = val >= 0.5;
                        if self.sustain_pedal && !down {
                            // Release all sustained voices cleanly.
                            for i in 0..NEURAL_POLY_VOICES {
                                if self.voice_sustained[i] {
                                    self.voice_sustained[i] = false;
                                    self.voice_note[i] = None;
                                    self.voices[i].force_release();
                                }
                            }
                        }
                        self.sustain_pedal = down;
                    }
                    120 | 123 => {
                        self.sustain_pedal = false;
                        for i in 0..NEURAL_POLY_VOICES {
                            self.voice_sustained[i] = false;
                            self.voice_note[i] = None;
                            self.voices[i].force_release();
                        }
                    }
                    _ => {}
                }
            }
            SympEventKind::ChannelPressure { pressure } => {
                if pressure.is_finite() {
                    self.mod_wheel = pressure.clamp(0.0, 1.0);
                    self.sync_all_voice_params();
                }
            }
            _ => {}
        }
    }

    #[inline]
    fn handle_note_off(&mut self, note: u8) {
        for i in 0..NEURAL_POLY_VOICES {
            if self.voice_note[i] == Some(note) {
                if self.sustain_pedal {
                    self.voice_sustained[i] = true;
                } else {
                    self.voice_note[i] = None;
                    self.voice_sustained[i] = false;
                    self.voices[i].note_off(note);
                }
            }
        }
    }

    /// Render `n <= CHUNK_LEN` stereo samples at native `48 kHz` into `(dst_l, dst_r)`.
    #[inline]
    fn render_native_48k(&mut self, dst_l: &mut [f32], dst_r: &mut [f32]) {
        let n = dst_l.len().min(dst_r.len()).min(CHUNK_LEN);
        dst_l[..n].fill(0.0);
        dst_r[..n].fill(0.0);

        let spread = self.params[8].clamp(0.0, 1.0);
        // Reserve clean polyphony headroom so 4-voice SATB chords stay punchy and unclipped.
        let master = self.params[9].clamp(0.0, 1.5) * 0.68;

        for slot in 0..NEURAL_POLY_VOICES {
            if !self.voices[slot].is_active() {
                continue;
            }
            self.voices[slot].process_block(&mut self.voice_scratch[..n]);
            let pan = (VOICE_PAN[slot] * spread).clamp(-0.95, 0.95);
            // Constant-power stereo pan law (`l^2 + r^2 == 1`).
            let g_l = (0.5 * (1.0 - pan)).sqrt() * master;
            let g_r = (0.5 * (1.0 + pan)).sqrt() * master;
            for i in 0..n {
                let s = self.voice_scratch[i];
                dst_l[i] += s * g_l;
                dst_r[i] += s * g_r;
            }
        }

        for i in 0..n {
            dst_l[i] = soft_limit(dst_l[i]);
            dst_r[i] = soft_limit(dst_r[i]);
        }
    }

    /// Pull one native `48 kHz` stereo sample from the internal zero-alloc chunk cache.
    #[inline]
    fn next_native_stereo(&mut self) -> (f32, f32) {
        if self.native_pos >= self.native_len {
            let mut tmp_l = [0.0f32; CHUNK_LEN];
            let mut tmp_r = [0.0f32; CHUNK_LEN];
            self.render_native_48k(&mut tmp_l, &mut tmp_r);
            self.native_l = tmp_l;
            self.native_r = tmp_r;
            self.native_len = CHUNK_LEN;
            self.native_pos = 0;
        }
        let idx = self.native_pos;
        self.native_pos += 1;
        (self.native_l[idx], self.native_r[idx])
    }

    /// Render a contiguous stereo segment at `self.host_sr` (native fast-path at 48 kHz,
    /// zero-alloc linear interpolation resampler otherwise).
    fn render_segment(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        if n == 0 {
            return;
        }

        if (self.host_sr - NATIVE_SR).abs() < 1.0 {
            let mut off = 0usize;
            while off < n {
                let take = (n - off).min(CHUNK_LEN);
                self.render_native_48k(&mut out_l[off..off + take], &mut out_r[off..off + take]);
                off += take;
            }
            return;
        }

        if !self.rs_primed {
            let (l0, r0) = self.next_native_stereo();
            let (l1, r1) = self.next_native_stereo();
            self.rs_prev_l = l0;
            self.rs_prev_r = r0;
            self.rs_curr_l = l1;
            self.rs_curr_r = r1;
            self.rs_phase = 0.0;
            self.rs_primed = true;
        }

        let step = (NATIVE_SR as f64) / (self.host_sr as f64);
        for i in 0..n {
            while self.rs_phase >= 1.0 {
                self.rs_prev_l = self.rs_curr_l;
                self.rs_prev_r = self.rs_curr_r;
                let (nl, nr) = self.next_native_stereo();
                self.rs_curr_l = nl;
                self.rs_curr_r = nr;
                self.rs_phase -= 1.0;
            }
            let frac = self.rs_phase as f32;
            out_l[i] = self.rs_prev_l + (self.rs_curr_l - self.rs_prev_l) * frac;
            out_r[i] = self.rs_prev_r + (self.rs_curr_r - self.rs_prev_r) * frac;
            self.rs_phase += step;
        }
    }
}

impl SympInstrument for SympVoxNeuralEngine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.vox_neural"
    }

    fn display_name(&self) -> &'static str {
        "Moan-VOX Human Neural"
    }

    fn category(&self) -> &'static str {
        "Vocals"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &VOX_NEURAL_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        self.params.get(id as usize).copied().unwrap_or(0.0)
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if let Some(spec) = VOX_NEURAL_PARAM_SPECS.get(idx) {
            let v = sanitize(value, spec.min, spec.max, self.params[idx]);
            self.params[idx] = if spec.is_stepped { v.round() } else { v };
            self.sync_all_voice_params();
        }
    }

    fn preset_count(&self) -> usize {
        VOX_NEURAL_PRESETS.len()
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(VOX_NEURAL_PRESETS.len() - 1);
        PresetMeta {
            index: i,
            name: VOX_NEURAL_PRESETS[i].name,
            category: VOX_NEURAL_PRESETS[i].category,
            author: "Moan-VOX V15 Neural",
        }
    }

    fn load_preset(&mut self, index: usize) {
        let i = index.min(VOX_NEURAL_PRESETS.len() - 1);
        self.params = VOX_NEURAL_PRESETS[i].params;
        self.sync_all_voice_params();
    }

    fn set_sample_rate(&mut self, sr: f32) {
        if sr.is_finite() {
            let clamped = sr.clamp(16_000.0, 192_000.0);
            if (clamped - self.host_sr).abs() > 1.0 {
                self.host_sr = clamped;
                self.native_len = 0;
                self.native_pos = 0;
                self.rs_phase = 0.0;
                self.rs_primed = false;
            }
        }
    }

    fn reset(&mut self) {
        for i in 0..NEURAL_POLY_VOICES {
            self.voices[i].reset();
            self.voice_note[i] = None;
            self.voice_age[i] = 0;
            self.voice_sustained[i] = false;
        }
        self.sustain_pedal = false;
        self.pitch_bend_semi = 0.0;
        self.mod_wheel = 0.0;
        self.cc_expression = 1.0;
        self.native_len = 0;
        self.native_pos = 0;
        self.rs_phase = 0.0;
        self.rs_prev_l = 0.0;
        self.rs_prev_r = 0.0;
        self.rs_curr_l = 0.0;
        self.rs_curr_r = 0.0;
        self.rs_primed = false;
        self.sync_all_voice_params();
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let total = out_l.len().min(out_r.len());
        if total == 0 {
            for ev in events {
                self.handle_event(ev.kind);
            }
            return;
        }

        let mut cursor = 0usize;
        for ev in events {
            let target = (ev.sample_offset as usize).min(total);
            if target > cursor {
                self.render_segment(&mut out_l[cursor..target], &mut out_r[cursor..target]);
                cursor = target;
            }
            self.handle_event(ev.kind);
        }
        if cursor < total {
            self.render_segment(&mut out_l[cursor..total], &mut out_r[cursor..total]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::sync::Mutex;

    static WATCH_LOCK: Mutex<()> = Mutex::new(());
    static WATCHED_TID: AtomicU64 = AtomicU64::new(0);
    static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
    static DEALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
    static NEXT_TID: AtomicU64 = AtomicU64::new(1);

    thread_local! {
        static MY_TID: u64 = NEXT_TID.fetch_add(1, Ordering::Relaxed);
    }

    struct ThreadCountingAlloc;

    #[global_allocator]
    static GLOBAL_ALLOC: ThreadCountingAlloc = ThreadCountingAlloc;

    #[inline]
    fn current_tid_no_alloc() -> u64 {
        MY_TID.try_with(|&id| id).unwrap_or(0)
    }

    unsafe impl GlobalAlloc for ThreadCountingAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let watched = WATCHED_TID.load(Ordering::Relaxed);
            if watched != 0 && current_tid_no_alloc() == watched {
                ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            }
            // SAFETY: delegates directly to System allocator.
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            let watched = WATCHED_TID.load(Ordering::Relaxed);
            if watched != 0 && current_tid_no_alloc() == watched {
                DEALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            }
            // SAFETY: delegates directly to System allocator.
            unsafe { System.dealloc(ptr, layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            let watched = WATCHED_TID.load(Ordering::Relaxed);
            if watched != 0 && current_tid_no_alloc() == watched {
                ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            }
            // SAFETY: delegates directly to System allocator.
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }

    fn count_thread_allocs<F: FnOnce()>(f: F) -> (usize, usize) {
        let _guard = WATCH_LOCK.lock().unwrap();
        let tid = MY_TID.with(|&id| id);
        ALLOC_COUNT.store(0, Ordering::SeqCst);
        DEALLOC_COUNT.store(0, Ordering::SeqCst);
        WATCHED_TID.store(tid, Ordering::SeqCst);
        f();
        WATCHED_TID.store(0, Ordering::SeqCst);
        (
            ALLOC_COUNT.load(Ordering::SeqCst),
            DEALLOC_COUNT.load(Ordering::SeqCst),
        )
    }

    fn synthetic_engine(sample_rate: f32) -> SympVoxNeuralEngine {
        let mapper_bytes = LiveVoiceMapperV15::synthetic_v15_mvx1(202).unwrap();
        let vocoder_bytes = CausalWavehaxV15::synthetic_v15_mvx1(101).unwrap();
        SympVoxNeuralEngine::from_mvx1_bytes(sample_rate, &mapper_bytes, &vocoder_bytes).unwrap()
    }

    #[test]
    fn from_mvx1_bytes_rejects_invalid_payload() {
        assert!(SympVoxNeuralEngine::from_mvx1_bytes(48_000.0, b"bad", b"bad").is_err());
    }

    #[test]
    fn v15_neural_engine_loads_synthetic_mvx1_and_renders_all_8_human_presets() {
        let mut engine = synthetic_engine(48_000.0);
        assert_eq!(engine.instrument_id(), "org.symp.vox_neural");
        assert_eq!(engine.display_name(), "Moan-VOX Human Neural");
        assert_eq!(engine.param_specs().len(), VOX_NEURAL_PARAM_COUNT);
        assert_eq!(engine.preset_count(), 8);

        let expected_names = [
            "Soprano Bright",
            "Opera Diva",
            "Tenor Rock",
            "Baritone Warm",
            "Alto Soul",
            "Soprano Light",
            "Bass Deep",
            "Tenor Clear",
        ];
        // Comfortable MIDI note per singer archetype
        let test_notes: [u8; 8] = [64, 69, 60, 48, 57, 67, 43, 62];

        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];

        for preset in 0..8 {
            let meta = engine.preset_meta(preset);
            assert_eq!(meta.name, expected_names[preset]);
            engine.reset();
            engine.load_preset(preset);
            assert_eq!(engine.get_param(0), preset as f32);

            let note = test_notes[preset];
            let on = [SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOn { note, velocity: 0.90 },
            }];
            let off = [SympEvent {
                sample_offset: 64,
                kind: SympEventKind::NoteOff { note },
            }];

            let mut peak = 0.0f32;
            let mut energy = 0.0f64;
            for blk in 0..40 {
                let evs: &[SympEvent] = match blk {
                    0 => &on,
                    30 => &off,
                    _ => &[],
                };
                engine.process(evs, &mut l, &mut r);
                for (&sl, &sr) in l.iter().zip(r.iter()) {
                    assert!(sl.is_finite() && sr.is_finite(), "NaN/Inf on preset {preset}");
                    assert!(sl.abs() <= 1.0 && sr.abs() <= 1.0, "clip on preset {preset}: {sl}/{sr}");
                    peak = peak.max(sl.abs()).max(sr.abs());
                    energy += (sl as f64) * (sl as f64) + (sr as f64) * (sr as f64);
                }
            }
            let rms = (energy / (2.0 * 40.0 * 256.0)).sqrt();
            assert!(
                peak > 1e-4 && peak <= 0.995 && rms > 1e-5,
                "preset {preset} ({}) silent or hot: peak={peak:.4}, rms={rms:.4}",
                meta.name
            );
        }
    }

    #[test]
    fn v15_neural_engine_4voice_satb_chord_zero_rt_allocs() {
        let mut engine = synthetic_engine(48_000.0);
        engine.load_preset(0);

        // Pre-allocate all test buffers outside the zero-alloc region.
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];

        // SATB C-major chord: Bass C3 (48), Tenor G3 (55), Alto C4 (60), Soprano E4 (64).
        let chord_on = [
            SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: 48, velocity: 0.85 } },
            SympEvent { sample_offset: 8, kind: SympEventKind::NoteOn { note: 55, velocity: 0.85 } },
            SympEvent { sample_offset: 16, kind: SympEventKind::NoteOn { note: 60, velocity: 0.88 } },
            SympEvent { sample_offset: 24, kind: SympEventKind::NoteOn { note: 64, velocity: 0.90 } },
        ];
        let sustain_on = [SympEvent {
            sample_offset: 0,
            kind: SympEventKind::ControlChange { cc: 64, value: 1.0 },
        }];
        let chord_off = [
            SympEvent { sample_offset: 0, kind: SympEventKind::NoteOff { note: 48 } },
            SympEvent { sample_offset: 4, kind: SympEventKind::NoteOff { note: 55 } },
            SympEvent { sample_offset: 8, kind: SympEventKind::NoteOff { note: 60 } },
            SympEvent { sample_offset: 12, kind: SympEventKind::NoteOff { note: 64 } },
        ];
        let sustain_off = [SympEvent {
            sample_offset: 0,
            kind: SympEventKind::ControlChange { cc: 64, value: 0.0 },
        }];

        let mut max_lr_diff = 0.0f32;
        let mut peak = 0.0f32;
        let (allocs, frees) = count_thread_allocs(|| {
            for blk in 0..48 {
                match blk {
                    0 => engine.process(&chord_on, &mut l, &mut r),
                    6 => engine.process(&sustain_on, &mut l, &mut r),
                    10 => {
                        // Live DAW param automation sweep while 4 voices sing!
                        engine.set_param(1, 0.45);
                        engine.set_param(2, 0.40);
                        engine.set_param(3, 0.90);
                        engine.set_param(4, 0.14);
                        engine.set_param(5, 0.20);
                        engine.set_param(6, 30.0);
                        engine.set_param(7, 5.8);
                        engine.set_param(8, 0.85);
                        engine.process(&[], &mut l, &mut r);
                    }
                    18 => engine.process(&chord_off, &mut l, &mut r),
                    28 => engine.process(&sustain_off, &mut l, &mut r),
                    _ => engine.process(&[], &mut l, &mut r),
                }
                for (&sl, &sr) in l.iter().zip(r.iter()) {
                    assert!(sl.is_finite() && sr.is_finite());
                    assert!(sl.abs() <= 1.0 && sr.abs() <= 1.0);
                    peak = peak.max(sl.abs()).max(sr.abs());
                    max_lr_diff = max_lr_diff.max((sl - sr).abs());
                }
            }

            // Also verify zero-alloc resampler at non-native 44.1 kHz host rate!
            engine.set_sample_rate(44_100.0);
            engine.process(&chord_on[..2], &mut l, &mut r);
            for _ in 0..6 {
                engine.process(&[], &mut l, &mut r);
            }
        });

        assert_eq!(
            (allocs, frees),
            (0, 0),
            "RT path performed heap activity: allocs={allocs}, frees={frees}"
        );
        assert!(peak > 1e-4 && peak <= 0.995, "SATB chord peak={peak:.4}");
        assert!(
            max_lr_diff > 1e-5,
            "expected stereo separation across 4 SATB voices, got max|L-R|={max_lr_diff:.6}"
        );
    }
}
