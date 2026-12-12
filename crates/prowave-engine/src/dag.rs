//! Multi-core, lock-free, zero-allocation DAG audio scheduler with silence gating.
//!
//! # Architecture
//!
//! 1. **Offline Graph Compilation ([`DagPlan::build`])**:
//!    All topological level tables, canonical gather (pull) lists, and 64-byte cache-line aligned
//!    [`StereoBlock`] scratch buffers are allocated off the audio thread. Cycles and out-of-range
//!    bus targets are rejected deterministically with [`DagError`].
//!
//! 2. **Deterministic Topological Waves**:
//!    - **Wave 0**: All independent source tracks (synthesizer / hosted [`BlockInstrument`] +
//!      optional L1-resident insert chain) execute in parallel across worker cores.
//!    - **Waves 1..K**: Bus / Aux / Summing Stack nodes execute in strict topological dependency
//!      order; buses within the same wave execute in parallel.
//!    - **Final Wave**: Master bus summing and master insert chain execute on the audio thread.
//!
//! 3. **Bit-Identical Serial / Parallel Parity**:
//!    Each bus and the master bus pull from a pre-sorted canonical list of upstream buffers,
//!    guaranteeing identical IEEE-754 floating-point summation order in [`DagScheduler::render_serial`]
//!    and [`DagScheduler::render_parallel`] (`max_abs_diff == 0.0`).
//!
//! 4. **Lock-Free Hybrid Spin-Wait Worker Pool**:
//!    Pre-spawned workers synchronize via cache-line-padded atomic generation counters and
//!    `std::hint::spin_loop()`, eliminating mutexes, condition variables, and heap allocations
//!    on the audio thread.
//!
//! 5. **Zero-CPU Silence Gating ([`SilenceTracker`])**:
//!    Tracks per-node peak/RMS envelope and sleeps nodes whose output stays below `-110 dBFS`
//!    (`3.16e-6`) for a configurable hold window (default `2048` frames), waking instantaneously
//!    on any MIDI event or input transient.

use crate::plugin::BlockInstrument;
use crate::TrackMix;
use std::cell::UnsafeCell;
use std::f32::consts::{FRAC_PI_4, SQRT_2};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

/// Maximum frames processed per internal DAG block (matches [`crate::PLUGIN_BLOCK`]).
pub const MAX_BLOCK: usize = 128;

/// Default silence-gating threshold: `-110 dBFS` (`10^(-110 / 20) ≈ 3.16e-6`).
pub const SILENCE_THRESHOLD: f32 = 3.16e-6;

/// Default hold window (in frames) below [`SILENCE_THRESHOLD`] before a node sleeps.
pub const DEFAULT_SILENCE_HOLD_FRAMES: u32 = 2048;

/// Maximum number of nodes supported in a single DAG.
pub const MAX_DAG_NODES: usize = 2048;

/// Spin iterations a worker performs before yielding to the OS scheduler when idle.
const WORKER_SPIN_LIMIT: u32 = 2048;

/// Unique identifier for a track or bus node within a DAG.
pub type NodeId = usize;

/// 64-byte cache-line aligned stereo scratch block (`MAX_BLOCK` frames per channel).
///
/// Alignment prevents false sharing when worker cores write to adjacent track or bus buffers.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub struct StereoBlock {
    pub left: [f32; MAX_BLOCK],
    pub right: [f32; MAX_BLOCK],
}

impl Default for StereoBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl StereoBlock {
    /// Creates a zeroed stereo block.
    pub const fn new() -> Self {
        Self {
            left: [0.0; MAX_BLOCK],
            right: [0.0; MAX_BLOCK],
        }
    }

    /// Zeroes the first `frames` samples of both channels.
    #[inline]
    pub fn zero(&mut self, frames: usize) {
        let n = frames.min(MAX_BLOCK);
        self.left[..n].fill(0.0);
        self.right[..n].fill(0.0);
    }

    /// Copies the first `frames` samples from `src`.
    #[inline]
    pub fn copy_from(&mut self, src: &StereoBlock, frames: usize) {
        let n = frames.min(MAX_BLOCK);
        self.left[..n].copy_from_slice(&src.left[..n]);
        self.right[..n].copy_from_slice(&src.right[..n]);
    }

    /// Accumulates `src * (gain_l, gain_r)` into `self` for `0..frames`.
    #[inline]
    pub fn add_scaled(&mut self, src: &StereoBlock, gain_l: f32, gain_r: f32, frames: usize) {
        let n = frames.min(MAX_BLOCK);
        for i in 0..n {
            self.left[i] += src.left[i] * gain_l;
            self.right[i] += src.right[i] * gain_r;
        }
    }

    /// Scales `self` in place by `(gain_l, gain_r)` for `0..frames`.
    #[inline]
    pub fn apply_gain(&mut self, gain_l: f32, gain_r: f32, frames: usize) {
        let n = frames.min(MAX_BLOCK);
        for i in 0..n {
            self.left[i] *= gain_l;
            self.right[i] *= gain_r;
        }
    }
}

/// Cache-line padded wrapper to prevent false sharing between hot atomics.
#[repr(C, align(64))]
struct CachePadded<T>(T);

/// Per-node silence detector for zero-CPU silence gating.
///
/// Tracks block peak and RMS envelopes. Once the peak stays strictly below `threshold`
/// (default `-110 dBFS` = `3.16e-6`) for at least `hold_frames` consecutive frames, the node
/// transitions to sleep (`is_asleep() == true`) and its DSP callback is skipped until woken
/// by a MIDI event or input transient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SilenceTracker {
    threshold: f32,
    hold_frames: u32,
    silent_frames: u32,
    asleep: bool,
    last_peak: f32,
    last_rms: f32,
}

impl Default for SilenceTracker {
    fn default() -> Self {
        Self::new(SILENCE_THRESHOLD, DEFAULT_SILENCE_HOLD_FRAMES)
    }
}

impl SilenceTracker {
    /// Creates a new tracker with the given linear amplitude threshold and hold window in frames.
    pub fn new(threshold: f32, hold_frames: u32) -> Self {
        let clean_threshold = if threshold.is_finite() && threshold >= 0.0 {
            threshold
        } else {
            SILENCE_THRESHOLD
        };
        Self {
            threshold: clean_threshold,
            hold_frames,
            silent_frames: 0,
            asleep: false,
            last_peak: 0.0,
            last_rms: 0.0,
        }
    }

    /// Linear peak threshold below which audio is considered silent.
    #[inline]
    pub fn threshold(&self) -> f32 {
        self.threshold
    }

    /// Hold window in frames before transitioning to sleep.
    #[inline]
    pub fn hold_frames(&self) -> u32 {
        self.hold_frames
    }

    /// Consecutive silent frames accumulated so far.
    #[inline]
    pub fn silent_frames(&self) -> u32 {
        self.silent_frames
    }

    /// Whether the node is currently asleep (DSP bypassed).
    #[inline]
    pub fn is_asleep(&self) -> bool {
        self.asleep
    }

    /// Peak amplitude observed in the most recent block.
    #[inline]
    pub fn last_peak(&self) -> f32 {
        self.last_peak
    }

    /// Stereo RMS amplitude observed in the most recent block.
    #[inline]
    pub fn last_rms(&self) -> f32 {
        self.last_rms
    }

    /// Instantaneously wakes the node (e.g. on MIDI NoteOn, CC, or input transient).
    #[inline]
    pub fn wake(&mut self) {
        self.asleep = false;
        self.silent_frames = 0;
    }

    /// Resets all envelope and sleep state to initial awake defaults.
    #[inline]
    pub fn reset(&mut self) {
        self.silent_frames = 0;
        self.asleep = false;
        self.last_peak = 0.0;
        self.last_rms = 0.0;
    }

    /// Inspects an input stereo block and instantaneously wakes the tracker if any sample
    /// meets or exceeds the threshold. Returns `true` if the node is awake after inspection.
    #[inline]
    pub fn wake_on_input(&mut self, left: &[f32], right: &[f32]) -> bool {
        if !self.asleep {
            return true;
        }
        let n = left.len().min(right.len());
        for i in 0..n {
            let l = left[i].abs();
            let r = right[i].abs();
            if l >= self.threshold || r >= self.threshold || !l.is_finite() || !r.is_finite() {
                self.wake();
                return true;
            }
        }
        false
    }

    /// Analyzes a rendered stereo block, updates peak/RMS envelopes, and updates sleep state.
    /// Returns `true` if the node is now asleep.
    #[inline]
    pub fn observe_block(&mut self, left: &[f32], right: &[f32]) -> bool {
        let n = left.len().min(right.len());
        if n == 0 {
            return self.asleep;
        }
        let mut peak = 0.0f32;
        let mut sum_sq = 0.0f64;
        let mut non_finite = false;
        for i in 0..n {
            let l = left[i];
            let r = right[i];
            let al = l.abs();
            let ar = r.abs();
            if !al.is_finite() || !ar.is_finite() {
                non_finite = true;
            }
            if al > peak {
                peak = al;
            }
            if ar > peak {
                peak = ar;
            }
            sum_sq += (l as f64) * (l as f64) + (r as f64) * (r as f64);
        }

        self.last_peak = peak;
        self.last_rms = (sum_sq / (2.0 * n as f64)).sqrt() as f32;

        if non_finite || peak >= self.threshold {
            self.silent_frames = 0;
            self.asleep = false;
        } else {
            self.silent_frames = self.silent_frames.saturating_add(n as u32);
            if self.silent_frames >= self.hold_frames {
                self.asleep = true;
            }
        }
        self.asleep
    }
}

/// Routing destination for a track or bus output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputTarget {
    /// Route directly to the Stereo Out master bus.
    #[default]
    Master,
    /// Route to the 0-based bus index in the DAG's bus array.
    Bus(usize),
}

/// Auxiliary send from a track or bus to a target bus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SendRoute {
    /// 0-based target bus index.
    pub bus_index: usize,
    /// Linear send gain.
    pub gain: f32,
    /// `true` for pre-fader send, `false` for post-fader send.
    pub pre_fader: bool,
}

impl SendRoute {
    /// Creates a post-fader send to `bus_index` with linear `gain`.
    pub fn post_fader(bus_index: usize, gain: f32) -> Self {
        Self {
            bus_index,
            gain: sanitize_gain(gain),
            pre_fader: false,
        }
    }

    /// Creates a pre-fader send to `bus_index` with linear `gain`.
    pub fn pre_fader(bus_index: usize, gain: f32) -> Self {
        Self {
            bus_index,
            gain: sanitize_gain(gain),
            pre_fader: true,
        }
    }
}

/// Errors returned during offline [`DagPlan::build`] or [`DagScheduler::new`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DagError {
    /// The bus routing graph contains a directed cycle.
    CycleDetected,
    /// A track or bus routes/sends to a bus index outside `0..bus_count`.
    InvalidDestination { source: usize, destination: usize },
    /// Total node count exceeds [`MAX_DAG_NODES`].
    TooManyNodes,
    /// Worker thread spawn failed.
    ThreadSpawnFailed,
}

/// Audio-thread source processor for a [`TrackNode`] (synthesizer, sampler, SYMP instrument, etc.).
pub trait TrackProcessor: Send {
    /// Renders `out_l.len()` frames (`<= MAX_BLOCK`, `out_l.len() == out_r.len()`) into the
    /// pre-zeroed stereo buffers. Must never allocate or block.
    fn process(&mut self, out_l: &mut [f32], out_r: &mut [f32], frame_offset: u64);

    /// Returns `true` if a MIDI note/control transient is pending and must wake a sleeping track.
    fn has_pending_midi(&self) -> bool {
        false
    }

    /// Resets internal DSP state deterministically.
    fn reset(&mut self) {}
}

/// Audio-thread in-place stereo effect or insert chain for a track, bus, or master strip.
pub trait BusProcessor: Send {
    /// Processes `left` and `right` (`<= MAX_BLOCK`, equal lengths) in place.
    /// Must never allocate or block.
    fn process_in_place(&mut self, left: &mut [f32], right: &mut [f32], frame_offset: u64);

    /// Resets internal DSP state deterministically.
    fn reset(&mut self) {}
}

/// Adapter that hosts any [`BlockInstrument`] (e.g. Project SYMP instruments) as a [`TrackProcessor`].
pub struct InstrumentTrackProcessor {
    instrument: Box<dyn BlockInstrument>,
    pending_midi: bool,
}

impl InstrumentTrackProcessor {
    /// Wraps a hosted [`BlockInstrument`].
    pub fn new(instrument: Box<dyn BlockInstrument>) -> Self {
        Self {
            instrument,
            pending_midi: false,
        }
    }

    /// Sends a MIDI NoteOn and marks the track for instantaneous wake.
    pub fn note_on(&mut self, pitch: u8, vel: u8) {
        self.instrument.note_on(pitch, vel);
        self.pending_midi = true;
    }

    /// Sends a MIDI NoteOff and marks the track for wake.
    pub fn note_off(&mut self, pitch: u8) {
        self.instrument.note_off(pitch);
        self.pending_midi = true;
    }

    /// Accesses the underlying hosted instrument.
    pub fn instrument_mut(&mut self) -> &mut dyn BlockInstrument {
        self.instrument.as_mut()
    }
}

impl TrackProcessor for InstrumentTrackProcessor {
    fn process(&mut self, out_l: &mut [f32], out_r: &mut [f32], _frame_offset: u64) {
        self.pending_midi = false;
        self.instrument.render_block(out_l, out_r);
    }

    fn has_pending_midi(&self) -> bool {
        self.pending_midi
    }

    fn reset(&mut self) {
        self.pending_midi = false;
        self.instrument.reset();
    }
}

/// Converts [`TrackMix`] (`gain_db`, `pan`, `mute`) into stereo linear gains `(gain_l, gain_r)`
/// matching equal-power unity-at-centre panning.
#[inline]
pub fn mix_to_gains(mix: TrackMix) -> (f32, f32) {
    let gain = if mix.gain_db.is_finite() {
        let db = mix.gain_db.clamp(-96.0, 6.0);
        if db <= -96.0 {
            0.0
        } else {
            10.0f32.powf(db / 20.0)
        }
    } else {
        1.0
    };
    let pan = if mix.pan.is_finite() {
        mix.pan.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let angle = (pan + 1.0) * FRAC_PI_4;
    let pan_l = angle.cos() * SQRT_2;
    let pan_r = angle.sin() * SQRT_2;
    (gain * pan_l, gain * pan_r)
}

#[inline]
fn sanitize_gain(gain: f32) -> f32 {
    if gain.is_finite() {
        gain.max(0.0)
    } else {
        0.0
    }
}

/// Source track node executed in Wave 0 (independent parallel wave).
pub struct TrackNode {
    pub id: NodeId,
    pub output: OutputTarget,
    pub sends: Vec<SendRoute>,
    pub gain_l: f32,
    pub gain_r: f32,
    pub mute: bool,
    pub silence: SilenceTracker,
    processor: Box<dyn TrackProcessor>,
    insert: Option<Box<dyn BusProcessor>>,
}

impl TrackNode {
    /// Creates a new track node routed to [`OutputTarget::Master`] at unity gain.
    pub fn new(id: NodeId, processor: Box<dyn TrackProcessor>) -> Self {
        Self {
            id,
            output: OutputTarget::Master,
            sends: Vec::new(),
            gain_l: 1.0,
            gain_r: 1.0,
            mute: false,
            silence: SilenceTracker::default(),
            processor,
            insert: None,
        }
    }

    /// Sets the primary output destination (Master or a Bus).
    pub fn with_output(mut self, output: OutputTarget) -> Self {
        self.output = output;
        self
    }

    /// Appends a pre- or post-fader send to a bus.
    pub fn with_send(mut self, send: SendRoute) -> Self {
        self.sends.push(send);
        self
    }

    /// Applies [`TrackMix`] gain, pan, and mute settings.
    pub fn with_mix(mut self, mix: TrackMix) -> Self {
        let (gl, gr) = mix_to_gains(mix);
        self.gain_l = gl;
        self.gain_r = gr;
        self.mute = mix.mute;
        self
    }

    /// Attaches an L1-resident insert chain executed immediately after source generation.
    pub fn with_insert(mut self, insert: Box<dyn BusProcessor>) -> Self {
        self.insert = Some(insert);
        self
    }

    /// Configures a custom [`SilenceTracker`].
    pub fn with_silence_tracker(mut self, tracker: SilenceTracker) -> Self {
        self.silence = tracker;
        self
    }

    /// Wakes the track immediately from silence sleep.
    #[inline]
    pub fn wake(&mut self) {
        self.silence.wake();
    }

    /// Returns whether the track is currently silence-gated asleep.
    #[inline]
    pub fn is_asleep(&self) -> bool {
        self.silence.is_asleep()
    }

    /// Mutable access to the track's source processor.
    #[inline]
    pub fn processor_mut(&mut self) -> &mut dyn TrackProcessor {
        self.processor.as_mut()
    }
}

/// Bus / Aux / Summing Stack node executed in topological Waves 1..K.
pub struct BusNode {
    pub id: NodeId,
    pub output: OutputTarget,
    pub sends: Vec<SendRoute>,
    pub gain_l: f32,
    pub gain_r: f32,
    pub mute: bool,
    pub silence: SilenceTracker,
    processor: Option<Box<dyn BusProcessor>>,
}

impl BusNode {
    /// Creates a new bus node routed to [`OutputTarget::Master`] at unity gain.
    pub fn new(id: NodeId) -> Self {
        Self {
            id,
            output: OutputTarget::Master,
            sends: Vec::new(),
            gain_l: 1.0,
            gain_r: 1.0,
            mute: false,
            silence: SilenceTracker::default(),
            processor: None,
        }
    }

    /// Sets the primary output destination (Master or a downstream Bus).
    pub fn with_output(mut self, output: OutputTarget) -> Self {
        self.output = output;
        self
    }

    /// Appends a pre- or post-fader send to a downstream bus.
    pub fn with_send(mut self, send: SendRoute) -> Self {
        self.sends.push(send);
        self
    }

    /// Applies [`TrackMix`] gain, pan, and mute settings.
    pub fn with_mix(mut self, mix: TrackMix) -> Self {
        let (gl, gr) = mix_to_gains(mix);
        self.gain_l = gl;
        self.gain_r = gr;
        self.mute = mix.mute;
        self
    }

    /// Attaches an in-place insert chain for this bus.
    pub fn with_processor(mut self, processor: Box<dyn BusProcessor>) -> Self {
        self.processor = Some(processor);
        self
    }

    /// Configures a custom [`SilenceTracker`].
    pub fn with_silence_tracker(mut self, tracker: SilenceTracker) -> Self {
        self.silence = tracker;
        self
    }

    /// Wakes the bus immediately from silence sleep.
    #[inline]
    pub fn wake(&mut self) {
        self.silence.wake();
    }

    /// Returns whether the bus is currently silence-gated asleep.
    #[inline]
    pub fn is_asleep(&self) -> bool {
        self.silence.is_asleep()
    }
}

/// Master bus (Stereo Out) executed in the final wave.
pub struct MasterNode {
    pub gain_l: f32,
    pub gain_r: f32,
    processor: Option<Box<dyn BusProcessor>>,
}

impl Default for MasterNode {
    fn default() -> Self {
        Self::new()
    }
}

impl MasterNode {
    /// Creates a unity-gain master node with no insert processor.
    pub fn new() -> Self {
        Self {
            gain_l: 1.0,
            gain_r: 1.0,
            processor: None,
        }
    }

    /// Attaches a master bus insert chain.
    pub fn with_processor(mut self, processor: Box<dyn BusProcessor>) -> Self {
        self.processor = Some(processor);
        self
    }

    /// Sets uniform stereo master gain.
    pub fn with_gain(mut self, linear: f32) -> Self {
        let g = sanitize_gain(linear);
        self.gain_l = g;
        self.gain_r = g;
        self
    }
}

/// Source kind feeding a bus or the master bus in a canonical gather list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GatherSource {
    Track(usize),
    Bus(usize),
}

/// One precomputed input edge in a bus or master gather list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GatherInput {
    pub source: GatherSource,
    pub gain: f32,
    pub pre_fader: bool,
}

/// Precomputed, immutable topological execution plan built off the audio thread.
#[derive(Clone, Debug)]
pub struct DagPlan {
    track_count: usize,
    bus_count: usize,
    /// Bus waves (Waves 1..K). Each wave contains sorted bus indices independent of each other.
    bus_waves: Vec<Vec<usize>>,
    /// Canonical pull-based input lists for each bus (`bus_inputs[b]`).
    bus_inputs: Vec<Vec<GatherInput>>,
    /// Canonical pull-based input list for the Master bus.
    master_inputs: Vec<GatherInput>,
    /// Whether track `t` has at least one pre-fader send.
    track_has_pre_send: Vec<bool>,
    /// Whether bus `b` has at least one pre-fader send.
    bus_has_pre_send: Vec<bool>,
}

impl DagPlan {
    /// Compiles a topological wave plan and canonical gather lists off the audio thread.
    ///
    /// Returns [`Err(DagError::CycleDetected)`] if any bus dependency cycle exists, or
    /// [`Err(DagError::InvalidDestination)`] if a track or bus references an out-of-range bus.
    pub fn build(tracks: &[TrackNode], buses: &[BusNode]) -> Result<Self, DagError> {
        let track_count = tracks.len();
        let bus_count = buses.len();
        if track_count.saturating_add(bus_count) > MAX_DAG_NODES {
            return Err(DagError::TooManyNodes);
        }

        let mut bus_inputs: Vec<Vec<GatherInput>> = vec![Vec::new(); bus_count];
        let mut master_inputs: Vec<GatherInput> = Vec::new();
        let mut track_has_pre_send = vec![false; track_count];
        let mut bus_has_pre_send = vec![false; bus_count];

        // 1. Validate & register track -> bus/master edges.
        for (t_idx, track) in tracks.iter().enumerate() {
            match track.output {
                OutputTarget::Master => {
                    master_inputs.push(GatherInput {
                        source: GatherSource::Track(t_idx),
                        gain: 1.0,
                        pre_fader: false,
                    });
                }
                OutputTarget::Bus(b_idx) => {
                    if b_idx >= bus_count {
                        return Err(DagError::InvalidDestination {
                            source: track.id,
                            destination: b_idx,
                        });
                    }
                    bus_inputs[b_idx].push(GatherInput {
                        source: GatherSource::Track(t_idx),
                        gain: 1.0,
                        pre_fader: false,
                    });
                }
            }
            for send in &track.sends {
                if send.bus_index >= bus_count {
                    return Err(DagError::InvalidDestination {
                        source: track.id,
                        destination: send.bus_index,
                    });
                }
                let g = sanitize_gain(send.gain);
                if g > 0.0 {
                    if send.pre_fader {
                        track_has_pre_send[t_idx] = true;
                    }
                    bus_inputs[send.bus_index].push(GatherInput {
                        source: GatherSource::Track(t_idx),
                        gain: g,
                        pre_fader: send.pre_fader,
                    });
                }
            }
        }

        // 2. Validate & register bus -> bus/master edges + build adjacency for topological sort.
        let mut bus_adj: Vec<Vec<usize>> = vec![Vec::new(); bus_count];
        let mut in_degree: Vec<usize> = vec![0; bus_count];

        for (b_idx, bus) in buses.iter().enumerate() {
            match bus.output {
                OutputTarget::Master => {
                    master_inputs.push(GatherInput {
                        source: GatherSource::Bus(b_idx),
                        gain: 1.0,
                        pre_fader: false,
                    });
                }
                OutputTarget::Bus(dst) => {
                    if dst >= bus_count {
                        return Err(DagError::InvalidDestination {
                            source: bus.id,
                            destination: dst,
                        });
                    }
                    if dst == b_idx {
                        return Err(DagError::CycleDetected);
                    }
                    bus_inputs[dst].push(GatherInput {
                        source: GatherSource::Bus(b_idx),
                        gain: 1.0,
                        pre_fader: false,
                    });
                    if !bus_adj[b_idx].contains(&dst) {
                        bus_adj[b_idx].push(dst);
                        in_degree[dst] += 1;
                    }
                }
            }
            for send in &bus.sends {
                let dst = send.bus_index;
                if dst >= bus_count {
                    return Err(DagError::InvalidDestination {
                        source: bus.id,
                        destination: dst,
                    });
                }
                if dst == b_idx {
                    return Err(DagError::CycleDetected);
                }
                let g = sanitize_gain(send.gain);
                if g > 0.0 {
                    if send.pre_fader {
                        bus_has_pre_send[b_idx] = true;
                    }
                    bus_inputs[dst].push(GatherInput {
                        source: GatherSource::Bus(b_idx),
                        gain: g,
                        pre_fader: send.pre_fader,
                    });
                    if !bus_adj[b_idx].contains(&dst) {
                        bus_adj[b_idx].push(dst);
                        in_degree[dst] += 1;
                    }
                }
            }
        }

        // 3. Kahn's level-by-level topological sort over buses.
        let mut bus_waves: Vec<Vec<usize>> = Vec::new();
        let mut current_wave: Vec<usize> = (0..bus_count).filter(|&b| in_degree[b] == 0).collect();
        let mut visited = 0usize;

        while !current_wave.is_empty() {
            current_wave.sort_unstable();
            visited += current_wave.len();
            let mut next_wave = Vec::new();
            for &b in &current_wave {
                for &dst in &bus_adj[b] {
                    in_degree[dst] -= 1;
                    if in_degree[dst] == 0 {
                        next_wave.push(dst);
                    }
                }
            }
            bus_waves.push(current_wave);
            current_wave = next_wave;
        }

        if visited != bus_count {
            return Err(DagError::CycleDetected);
        }

        // 4. Canonical deterministic ordering of all gather lists for bit-identical summing.
        let cmp_input = |a: &GatherInput, b: &GatherInput| {
            a.source
                .cmp(&b.source)
                .then_with(|| a.pre_fader.cmp(&b.pre_fader))
        };
        for inputs in &mut bus_inputs {
            inputs.sort_by(cmp_input);
        }
        master_inputs.sort_by(cmp_input);

        Ok(Self {
            track_count,
            bus_count,
            bus_waves,
            bus_inputs,
            master_inputs,
            track_has_pre_send,
            bus_has_pre_send,
        })
    }

    /// Number of source tracks (Wave 0).
    #[inline]
    pub fn track_count(&self) -> usize {
        self.track_count
    }

    /// Number of bus nodes across Waves 1..K.
    #[inline]
    pub fn bus_count(&self) -> usize {
        self.bus_count
    }

    /// Topological bus waves (Waves 1..K).
    #[inline]
    pub fn bus_waves(&self) -> &[Vec<usize>] {
        &self.bus_waves
    }

    /// Total wave count: Wave 0 (tracks) + bus waves + Final Wave (master).
    #[inline]
    pub fn total_waves(&self) -> usize {
        2 + self.bus_waves.len()
    }

    /// Canonical gather inputs for `bus`.
    #[inline]
    pub fn bus_inputs(&self, bus: usize) -> &[GatherInput] {
        self.bus_inputs.get(bus).map_or(&[], Vec::as_slice)
    }

    /// Canonical gather inputs for the Master bus.
    #[inline]
    pub fn master_inputs(&self) -> &[GatherInput] {
        &self.master_inputs
    }
}

/// Pre-allocated per-node state and 64-byte aligned scratch buffers owned by [`DagScheduler`].
///
/// Uses `UnsafeCell` per slot so worker threads can mutably access strictly disjoint indices
/// in the same wave without violating Rust's aliasing rules.
struct RenderStorage {
    plan: DagPlan,
    tracks: Box<[UnsafeCell<TrackNode>]>,
    buses: Box<[UnsafeCell<BusNode>]>,
    track_post_bufs: Box<[UnsafeCell<StereoBlock>]>,
    track_pre_bufs: Box<[UnsafeCell<StereoBlock>]>,
    track_active: Box<[UnsafeCell<bool>]>,
    bus_post_bufs: Box<[UnsafeCell<StereoBlock>]>,
    bus_pre_bufs: Box<[UnsafeCell<StereoBlock>]>,
    bus_active: Box<[UnsafeCell<bool>]>,
}

// SAFETY: `RenderStorage` is only accessed concurrently during `DagScheduler::render_parallel`,
// where each wave assigns disjoint track/bus indices via atomic `fetch_add(1)` and upstream
// buffers from prior waves are read-only behind a Release/Acquire barrier.
unsafe impl Sync for RenderStorage {}
unsafe impl Send for RenderStorage {}

impl RenderStorage {
    fn new(plan: DagPlan, tracks: Vec<TrackNode>, buses: Vec<BusNode>) -> Self {
        let track_count = tracks.len();
        let bus_count = buses.len();

        let make_blocks = |n: usize| -> Box<[UnsafeCell<StereoBlock>]> {
            (0..n)
                .map(|_| UnsafeCell::new(StereoBlock::new()))
                .collect::<Vec<_>>()
                .into_boxed_slice()
        };
        let make_flags = |n: usize| -> Box<[UnsafeCell<bool>]> {
            (0..n)
                .map(|_| UnsafeCell::new(false))
                .collect::<Vec<_>>()
                .into_boxed_slice()
        };

        Self {
            plan,
            tracks: tracks
                .into_iter()
                .map(UnsafeCell::new)
                .collect::<Vec<_>>()
                .into_boxed_slice(),
            buses: buses
                .into_iter()
                .map(UnsafeCell::new)
                .collect::<Vec<_>>()
                .into_boxed_slice(),
            track_post_bufs: make_blocks(track_count),
            track_pre_bufs: make_blocks(track_count),
            track_active: make_flags(track_count),
            bus_post_bufs: make_blocks(bus_count),
            bus_pre_bufs: make_blocks(bus_count),
            bus_active: make_flags(bus_count),
        }
    }

    /// Executes a single track node `t` in Wave 0.
    ///
    /// # Safety
    /// Caller must guarantee exclusive access to track `t` and its scratch buffers for this wave.
    #[inline]
    unsafe fn execute_track(&self, t: usize, frames: usize, frame_offset: u64) {
        let track = &mut *self.tracks[t].get();
        let post_buf = &mut *self.track_post_bufs[t].get();
        let active_slot = &mut *self.track_active[t].get();

        // Zero-CPU silence gating: wake instantaneously if MIDI/input transient is pending.
        if track.silence.is_asleep() {
            if track.processor.has_pending_midi() {
                track.silence.wake();
            } else {
                *active_slot = false;
                return;
            }
        }

        post_buf.zero(frames);
        track
            .processor
            .process(&mut post_buf.left[..frames], &mut post_buf.right[..frames], frame_offset);

        if let Some(insert) = track.insert.as_mut() {
            insert.process_in_place(
                &mut post_buf.left[..frames],
                &mut post_buf.right[..frames],
                frame_offset,
            );
        }

        track
            .silence
            .observe_block(&post_buf.left[..frames], &post_buf.right[..frames]);

        if self.plan.track_has_pre_send[t] {
            let pre_buf = &mut *self.track_pre_bufs[t].get();
            pre_buf.copy_from(post_buf, frames);
        }

        if track.mute {
            post_buf.zero(frames);
        } else if track.gain_l != 1.0 || track.gain_r != 1.0 {
            post_buf.apply_gain(track.gain_l, track.gain_r, frames);
        }

        *active_slot = true;
    }

    /// Executes a single bus node `b` in topological Wave `w >= 1`.
    ///
    /// # Safety
    /// Caller must guarantee exclusive access to bus `b` and its scratch buffers, and that all
    /// upstream nodes referenced by `plan.bus_inputs[b]` finished in earlier waves.
    #[inline]
    unsafe fn execute_bus(&self, b: usize, frames: usize, frame_offset: u64) {
        let bus = &mut *self.buses[b].get();
        let post_buf = &mut *self.bus_post_bufs[b].get();
        let active_slot = &mut *self.bus_active[b].get();
        let inputs = &self.plan.bus_inputs[b];

        let mut any_input_active = false;
        post_buf.zero(frames);

        for input in inputs {
            match input.source {
                GatherSource::Track(t) => {
                    if !*self.track_active[t].get() {
                        continue;
                    }
                    any_input_active = true;
                    let src = if input.pre_fader {
                        &*self.track_pre_bufs[t].get()
                    } else {
                        &*self.track_post_bufs[t].get()
                    };
                    post_buf.add_scaled(src, input.gain, input.gain, frames);
                }
                GatherSource::Bus(src_b) => {
                    if !*self.bus_active[src_b].get() {
                        continue;
                    }
                    any_input_active = true;
                    let src = if input.pre_fader {
                        &*self.bus_pre_bufs[src_b].get()
                    } else {
                        &*self.bus_post_bufs[src_b].get()
                    };
                    post_buf.add_scaled(src, input.gain, input.gain, frames);
                }
            }
        }

        if bus.silence.is_asleep() {
            if !any_input_active
                || !bus
                    .silence
                    .wake_on_input(&post_buf.left[..frames], &post_buf.right[..frames])
            {
                *active_slot = false;
                return;
            }
        }

        if let Some(proc) = bus.processor.as_mut() {
            proc.process_in_place(
                &mut post_buf.left[..frames],
                &mut post_buf.right[..frames],
                frame_offset,
            );
        }

        bus.silence
            .observe_block(&post_buf.left[..frames], &post_buf.right[..frames]);

        if self.plan.bus_has_pre_send[b] {
            let pre_buf = &mut *self.bus_pre_bufs[b].get();
            pre_buf.copy_from(post_buf, frames);
        }

        if bus.mute {
            post_buf.zero(frames);
        } else if bus.gain_l != 1.0 || bus.gain_r != 1.0 {
            post_buf.apply_gain(bus.gain_l, bus.gain_r, frames);
        }

        *active_slot = true;
    }

    /// Executes the Final Wave (Master bus summing and master insert chain).
    ///
    /// # Safety
    /// Caller must guarantee all track and bus waves have completed.
    #[inline]
    unsafe fn execute_master(
        &self,
        master: &mut MasterNode,
        master_buf: &mut StereoBlock,
        frames: usize,
        frame_offset: u64,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        master_buf.zero(frames);

        for input in &self.plan.master_inputs {
            match input.source {
                GatherSource::Track(t) => {
                    if !*self.track_active[t].get() {
                        continue;
                    }
                    let src = &*self.track_post_bufs[t].get();
                    master_buf.add_scaled(src, input.gain, input.gain, frames);
                }
                GatherSource::Bus(b) => {
                    if !*self.bus_active[b].get() {
                        continue;
                    }
                    let src = &*self.bus_post_bufs[b].get();
                    master_buf.add_scaled(src, input.gain, input.gain, frames);
                }
            }
        }

        if let Some(proc) = master.processor.as_mut() {
            proc.process_in_place(
                &mut master_buf.left[..frames],
                &mut master_buf.right[..frames],
                frame_offset,
            );
        }

        if master.gain_l != 1.0 || master.gain_r != 1.0 {
            master_buf.apply_gain(master.gain_l, master.gain_r, frames);
        }

        out_l[..frames].copy_from_slice(&master_buf.left[..frames]);
        out_r[..frames].copy_from_slice(&master_buf.right[..frames]);
    }
}

const WAVE_KIND_TRACKS: u8 = 0;
const WAVE_KIND_BUSES: u8 = 1;

/// Lock-free atomic dispatch block shared between the audio thread and pre-spawned workers.
struct DispatchState {
    generation: CachePadded<AtomicU64>,
    shutdown: CachePadded<AtomicBool>,
    next_task: CachePadded<AtomicUsize>,
    completed_workers: CachePadded<AtomicUsize>,
    wave_kind: AtomicU8,
    wave_index: AtomicUsize,
    task_count: AtomicUsize,
    frames: AtomicUsize,
    frame_offset: AtomicU64,
    storage_ptr: AtomicPtr<RenderStorage>,
}

impl DispatchState {
    fn new() -> Self {
        Self {
            generation: CachePadded(AtomicU64::new(0)),
            shutdown: CachePadded(AtomicBool::new(false)),
            next_task: CachePadded(AtomicUsize::new(0)),
            completed_workers: CachePadded(AtomicUsize::new(0)),
            wave_kind: AtomicU8::new(WAVE_KIND_TRACKS),
            wave_index: AtomicUsize::new(0),
            task_count: AtomicUsize::new(0),
            frames: AtomicUsize::new(0),
            frame_offset: AtomicU64::new(0),
            storage_ptr: AtomicPtr::new(std::ptr::null_mut()),
        }
    }
}

/// Runs a claimed task index `idx` within the active wave.
///
/// # Safety
/// `storage` must point to a valid [`RenderStorage`] for the duration of the wave, and `idx`
/// must be uniquely claimed within `0..task_count`.
#[inline]
unsafe fn execute_wave_task(
    storage: &RenderStorage,
    wave_kind: u8,
    wave_index: usize,
    idx: usize,
    frames: usize,
    frame_offset: u64,
) {
    if wave_kind == WAVE_KIND_TRACKS {
        storage.execute_track(idx, frames, frame_offset);
    } else {
        let bus_idx = storage.plan.bus_waves[wave_index][idx];
        storage.execute_bus(bus_idx, frames, frame_offset);
    }
}

fn worker_loop(dispatch: Arc<DispatchState>) {
    let mut seen_gen = 0u64;
    loop {
        let mut spins = 0u32;
        let cur_gen = loop {
            let g = dispatch.generation.0.load(Ordering::Acquire);
            if g != seen_gen {
                break g;
            }
            if dispatch.shutdown.0.load(Ordering::Acquire) {
                return;
            }
            if spins < WORKER_SPIN_LIMIT {
                spins += 1;
                std::hint::spin_loop();
            } else {
                thread::yield_now();
            }
        };
        seen_gen = cur_gen;

        let storage_ptr = dispatch.storage_ptr.load(Ordering::Relaxed);
        let task_count = dispatch.task_count.load(Ordering::Relaxed);
        let wave_kind = dispatch.wave_kind.load(Ordering::Relaxed);
        let wave_index = dispatch.wave_index.load(Ordering::Relaxed);
        let frames = dispatch.frames.load(Ordering::Relaxed);
        let frame_offset = dispatch.frame_offset.load(Ordering::Relaxed);

        if !storage_ptr.is_null() {
            // SAFETY: Audio thread holds `&mut DagScheduler` and blocks on
            // `completed_workers == num_workers` before returning or mutating `storage`.
            let storage = unsafe { &*storage_ptr };
            loop {
                let idx = dispatch.next_task.0.fetch_add(1, Ordering::Relaxed);
                if idx >= task_count {
                    break;
                }
                // SAFETY: `idx` is uniquely claimed by this worker for this wave.
                unsafe {
                    execute_wave_task(storage, wave_kind, wave_index, idx, frames, frame_offset);
                }
            }
        }

        // Release fence publishes all DSP buffer writes before signaling completion.
        dispatch.completed_workers.0.fetch_add(1, Ordering::Release);
    }
}

/// Multi-core, lock-free, zero-allocation DAG audio scheduler.
///
/// Pre-allocates all worker threads, scratch stereo buffers (`MAX_BLOCK = 128`, 64-byte aligned),
/// and topological wave tables off the audio thread.
pub struct DagScheduler {
    storage: Box<RenderStorage>,
    master: MasterNode,
    master_buf: Box<StereoBlock>,
    dispatch: Arc<DispatchState>,
    workers: Vec<JoinHandle<()>>,
    local_gen: u64,
    frame_offset: u64,
}

impl DagScheduler {
    /// Builds the topological [`DagPlan`], pre-allocates all scratch buffers, and pre-spawns
    /// `worker_threads` background threads off the audio thread.
    ///
    /// Pass `worker_threads = 0` for a pure single-threaded scheduler (the audio thread executes
    /// all waves directly).
    pub fn new(
        tracks: Vec<TrackNode>,
        buses: Vec<BusNode>,
        master: MasterNode,
        worker_threads: usize,
    ) -> Result<Self, DagError> {
        let plan = DagPlan::build(&tracks, &buses)?;
        let storage = Box::new(RenderStorage::new(plan, tracks, buses));
        let dispatch = Arc::new(DispatchState::new());

        let mut workers = Vec::with_capacity(worker_threads);
        for idx in 0..worker_threads {
            let d = Arc::clone(&dispatch);
            let handle = thread::Builder::new()
                .name(format!("prowave-dag-{idx}"))
                .spawn(move || worker_loop(d))
                .map_err(|_| {
                    dispatch.shutdown.0.store(true, Ordering::Release);
                    DagError::ThreadSpawnFailed
                })?;
            workers.push(handle);
        }

        Ok(Self {
            storage,
            master,
            master_buf: Box::new(StereoBlock::new()),
            dispatch,
            workers,
            local_gen: 0,
            frame_offset: 0,
        })
    }

    /// The compiled topological plan.
    #[inline]
    pub fn plan(&self) -> &DagPlan {
        &self.storage.plan
    }

    /// Number of pre-spawned worker threads (excluding the audio thread).
    #[inline]
    pub fn worker_count(&self) -> usize {
        self.workers.len()
    }

    /// Total frames rendered since creation or last [`DagScheduler::reset`].
    #[inline]
    pub fn frame_offset(&self) -> u64 {
        self.frame_offset
    }

    /// Immutable access to track `index`.
    #[inline]
    pub fn track(&self, index: usize) -> Option<&TrackNode> {
        self.storage
            .tracks
            .get(index)
            .map(|c| unsafe { &*c.get() })
    }

    /// Mutable access to track `index` (between audio render calls).
    #[inline]
    pub fn track_mut(&mut self, index: usize) -> Option<&mut TrackNode> {
        self.storage
            .tracks
            .get(index)
            .map(|c| unsafe { &mut *c.get() })
    }

    /// Immutable access to bus `index`.
    #[inline]
    pub fn bus(&self, index: usize) -> Option<&BusNode> {
        self.storage
            .buses
            .get(index)
            .map(|c| unsafe { &*c.get() })
    }

    /// Mutable access to bus `index` (between audio render calls).
    #[inline]
    pub fn bus_mut(&mut self, index: usize) -> Option<&mut BusNode> {
        self.storage
            .buses
            .get(index)
            .map(|c| unsafe { &mut *c.get() })
    }

    /// Immutable access to the master node.
    #[inline]
    pub fn master(&self) -> &MasterNode {
        &self.master
    }

    /// Mutable access to the master node.
    #[inline]
    pub fn master_mut(&mut self) -> &mut MasterNode {
        &mut self.master
    }

    /// Instantaneously wakes track `index` from silence-gated sleep.
    #[inline]
    pub fn wake_track(&mut self, index: usize) {
        if let Some(t) = self.track_mut(index) {
            t.wake();
        }
    }

    /// Instantaneously wakes bus `index` from silence-gated sleep.
    #[inline]
    pub fn wake_bus(&mut self, index: usize) {
        if let Some(b) = self.bus_mut(index) {
            b.wake();
        }
    }

    /// Resets all track, bus, master processors, silence trackers, and frame counter.
    pub fn reset(&mut self) {
        for cell in self.storage.tracks.iter() {
            // SAFETY: `&mut self` guarantees no worker is active.
            let t = unsafe { &mut *cell.get() };
            t.processor.reset();
            if let Some(ins) = t.insert.as_mut() {
                ins.reset();
            }
            t.silence.reset();
        }
        for cell in self.storage.buses.iter() {
            // SAFETY: `&mut self` guarantees no worker is active.
            let b = unsafe { &mut *cell.get() };
            if let Some(proc) = b.processor.as_mut() {
                proc.reset();
            }
            b.silence.reset();
        }
        if let Some(proc) = self.master.processor.as_mut() {
            proc.reset();
        }
        self.frame_offset = 0;
    }

    /// Renders `out_l.len().min(out_r.len())` frames deterministically on the calling thread.
    ///
    /// Produces bit-identical output (`max_abs_diff == 0.0`) to [`DagScheduler::render_parallel`].
    /// Zero allocations, zero locks.
    pub fn render_serial(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let total = out_l.len().min(out_r.len());
        let mut pos = 0usize;
        while pos < total {
            let chunk = (total - pos).min(MAX_BLOCK);
            self.render_chunk_serial(
                &mut out_l[pos..pos + chunk],
                &mut out_r[pos..pos + chunk],
                chunk,
            );
            self.frame_offset = self.frame_offset.wrapping_add(chunk as u64);
            pos += chunk;
        }
    }

    /// Renders `out_l.len().min(out_r.len())` frames across the pre-spawned worker pool and
    /// calling audio thread in deterministic topological waves.
    ///
    /// Produces bit-identical output (`max_abs_diff == 0.0`) to [`DagScheduler::render_serial`].
    /// Zero allocations, zero mutexes.
    pub fn render_parallel(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        if self.workers.is_empty() {
            self.render_serial(out_l, out_r);
            return;
        }
        let total = out_l.len().min(out_r.len());
        let mut pos = 0usize;
        while pos < total {
            let chunk = (total - pos).min(MAX_BLOCK);
            self.render_chunk_parallel(
                &mut out_l[pos..pos + chunk],
                &mut out_r[pos..pos + chunk],
                chunk,
            );
            self.frame_offset = self.frame_offset.wrapping_add(chunk as u64);
            pos += chunk;
        }
    }

    fn render_chunk_serial(&mut self, out_l: &mut [f32], out_r: &mut [f32], frames: usize) {
        let offset = self.frame_offset;
        let storage = self.storage.as_ref();

        // Wave 0: all source tracks.
        for t in 0..storage.plan.track_count {
            // SAFETY: Single-threaded execution; no other thread accesses `storage`.
            unsafe {
                storage.execute_track(t, frames, offset);
            }
        }

        // Waves 1..K: buses in topological order.
        for wave in &storage.plan.bus_waves {
            for &b in wave {
                // SAFETY: Single-threaded execution; all upstream waves completed.
                unsafe {
                    storage.execute_bus(b, frames, offset);
                }
            }
        }

        // Final Wave: Master bus summing & inserts.
        // SAFETY: All track and bus waves have completed.
        unsafe {
            storage.execute_master(
                &mut self.master,
                &mut self.master_buf,
                frames,
                offset,
                out_l,
                out_r,
            );
        }
    }

    fn render_chunk_parallel(&mut self, out_l: &mut [f32], out_r: &mut [f32], frames: usize) {
        let offset = self.frame_offset;

        // Wave 0: all independent source tracks in parallel.
        let track_count = self.storage.plan.track_count;
        if track_count == 1 {
            // SAFETY: Single track, no workers dispatched.
            unsafe {
                self.storage.execute_track(0, frames, offset);
            }
        } else if track_count > 1 {
            self.dispatch_wave(WAVE_KIND_TRACKS, 0, track_count, frames, offset);
        }

        // Waves 1..K: bus waves in topological order.
        let num_bus_waves = self.storage.plan.bus_waves.len();
        for wave_idx in 0..num_bus_waves {
            let wave_len = self.storage.plan.bus_waves[wave_idx].len();
            if wave_len == 1 {
                let b = self.storage.plan.bus_waves[wave_idx][0];
                // SAFETY: Single bus in wave, no workers dispatched.
                unsafe {
                    self.storage.execute_bus(b, frames, offset);
                }
            } else if wave_len > 1 {
                self.dispatch_wave(WAVE_KIND_BUSES, wave_idx, wave_len, frames, offset);
            }
        }

        // Final Wave: Master bus summing & master inserts on the audio thread.
        // SAFETY: All waves completed and synchronized via Acquire on `completed_workers`.
        unsafe {
            self.storage.execute_master(
                &mut self.master,
                &mut self.master_buf,
                frames,
                offset,
                out_l,
                out_r,
            );
        }
    }

    #[inline]
    fn dispatch_wave(
        &mut self,
        wave_kind: u8,
        wave_index: usize,
        task_count: usize,
        frames: usize,
        frame_offset: u64,
    ) {
        let num_workers = self.workers.len();
        let storage_ptr: *mut RenderStorage = self.storage.as_mut();

        // Publish wave parameters before bumping `generation` with Release ordering.
        self.dispatch
            .storage_ptr
            .store(storage_ptr, Ordering::Relaxed);
        self.dispatch
            .wave_kind
            .store(wave_kind, Ordering::Relaxed);
        self.dispatch
            .wave_index
            .store(wave_index, Ordering::Relaxed);
        self.dispatch
            .task_count
            .store(task_count, Ordering::Relaxed);
        self.dispatch.frames.store(frames, Ordering::Relaxed);
        self.dispatch
            .frame_offset
            .store(frame_offset, Ordering::Relaxed);
        self.dispatch.next_task.0.store(0, Ordering::Relaxed);
        self.dispatch
            .completed_workers
            .0
            .store(0, Ordering::Relaxed);

        let next_gen = self.local_gen.wrapping_add(1);
        self.local_gen = next_gen;
        self.dispatch
            .generation
            .0
            .store(next_gen, Ordering::Release);

        // Audio thread participates in work-stealing alongside worker threads.
        let storage = self.storage.as_ref();
        loop {
            let idx = self.dispatch.next_task.0.fetch_add(1, Ordering::Relaxed);
            if idx >= task_count {
                break;
            }
            // SAFETY: `idx` is uniquely claimed by the audio thread for this wave.
            unsafe {
                execute_wave_task(storage, wave_kind, wave_index, idx, frames, frame_offset);
            }
        }

        // Spin-wait until every worker has published its results via Release.
        while self.dispatch.completed_workers.0.load(Ordering::Acquire) < num_workers {
            std::hint::spin_loop();
        }

        self.dispatch
            .storage_ptr
            .store(std::ptr::null_mut(), Ordering::Relaxed);
    }
}

impl Drop for DagScheduler {
    fn drop(&mut self) {
        self.dispatch.shutdown.0.store(true, Ordering::Release);
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

/// Lock-free atomic dispatch block for [`DagWavePool`].
struct WavePoolDispatch {
    generation: CachePadded<AtomicU64>,
    shutdown: CachePadded<AtomicBool>,
    next_task: CachePadded<AtomicUsize>,
    completed_workers: CachePadded<AtomicUsize>,
    task_count: AtomicUsize,
    ctx_ptr: AtomicPtr<()>,
    fn_ptr: AtomicPtr<()>,
}

impl WavePoolDispatch {
    fn new() -> Self {
        Self {
            generation: CachePadded(AtomicU64::new(0)),
            shutdown: CachePadded(AtomicBool::new(false)),
            next_task: CachePadded(AtomicUsize::new(0)),
            completed_workers: CachePadded(AtomicUsize::new(0)),
            task_count: AtomicUsize::new(0),
            ctx_ptr: AtomicPtr::new(std::ptr::null_mut()),
            fn_ptr: AtomicPtr::new(std::ptr::null_mut()),
        }
    }
}

#[inline]
fn flush_denormals_worker() {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: only sets FTZ/DAZ bits in this worker thread's MXCSR to match the audio thread.
    #[allow(deprecated)]
    unsafe {
        use std::arch::x86_64::{_mm_getcsr, _mm_setcsr};
        _mm_setcsr(_mm_getcsr() | 0x8040);
    }
}

fn wave_pool_worker_loop(dispatch: Arc<WavePoolDispatch>) {
    flush_denormals_worker();
    let mut seen_gen = 0u64;
    loop {
        let mut spins = 0u32;
        let cur_gen = loop {
            let g = dispatch.generation.0.load(Ordering::Acquire);
            if g != seen_gen {
                break g;
            }
            if dispatch.shutdown.0.load(Ordering::Acquire) {
                return;
            }
            if spins < WORKER_SPIN_LIMIT {
                spins += 1;
                std::hint::spin_loop();
            } else {
                thread::yield_now();
            }
        };
        seen_gen = cur_gen;

        let ctx = dispatch.ctx_ptr.load(Ordering::Relaxed).cast_const();
        let fn_raw = dispatch.fn_ptr.load(Ordering::Relaxed);
        let task_count = dispatch.task_count.load(Ordering::Relaxed);

        if !ctx.is_null() && !fn_raw.is_null() {
            // SAFETY: `fn_raw` was stored from an `unsafe fn(*const (), usize)` in `dispatch`.
            let task_fn: unsafe fn(*const (), usize) = unsafe { std::mem::transmute(fn_raw) };
            loop {
                let idx = dispatch.next_task.0.fetch_add(1, Ordering::Relaxed);
                if idx >= task_count {
                    break;
                }
                // SAFETY: `idx` is uniquely claimed for this wave; caller guarantees `ctx` is
                // valid until all workers increment `completed_workers`.
                unsafe {
                    task_fn(ctx, idx);
                }
            }
        }

        // Release fence publishes all DSP writes before signaling wave completion.
        dispatch.completed_workers.0.fetch_add(1, Ordering::Release);
    }
}

/// Reusable lock-free, zero-allocation parallel wave worker pool.
///
/// Shares the cache-line-padded atomic generation + hybrid spin-wait dispatch architecture of
/// [`DagScheduler`], allowing [`crate::EngineCore`] to parallelize independent channel strip
/// DSP waves without allocating or locking on the audio thread.
pub struct DagWavePool {
    dispatch: Arc<WavePoolDispatch>,
    workers: Vec<JoinHandle<()>>,
    local_gen: u64,
}

impl DagWavePool {
    /// Pre-spawns `worker_threads` background workers off the audio thread.
    pub fn new(worker_threads: usize) -> Result<Self, DagError> {
        let dispatch = Arc::new(WavePoolDispatch::new());
        let mut workers = Vec::with_capacity(worker_threads);
        for idx in 0..worker_threads {
            let d = Arc::clone(&dispatch);
            let handle = thread::Builder::new()
                .name(format!("prowave-strip-{idx}"))
                .spawn(move || wave_pool_worker_loop(d))
                .map_err(|_| {
                    dispatch.shutdown.0.store(true, Ordering::Release);
                    DagError::ThreadSpawnFailed
                })?;
            workers.push(handle);
        }
        Ok(Self {
            dispatch,
            workers,
            local_gen: 0,
        })
    }

    /// Number of pre-spawned worker threads (excluding the audio thread).
    #[inline]
    pub fn worker_count(&self) -> usize {
        self.workers.len()
    }

    /// Executes `task_fn(ctx, idx)` for every `idx in 0..task_count` in parallel across the
    /// worker pool and calling audio thread, blocking until every task has finished.
    ///
    /// Zero heap allocations, zero mutexes.
    ///
    /// # Safety
    /// - `ctx` must remain valid and safe to share across threads for the duration of this call.
    /// - `task_fn(ctx, idx)` must only mutate disjoint state per `idx`.
    #[inline]
    pub unsafe fn dispatch(
        &mut self,
        task_count: usize,
        ctx: *const (),
        task_fn: unsafe fn(*const (), usize),
    ) {
        if task_count == 0 {
            return;
        }
        let num_workers = self.workers.len();
        if num_workers == 0 || task_count <= 1 {
            for idx in 0..task_count {
                task_fn(ctx, idx);
            }
            return;
        }

        self.dispatch
            .ctx_ptr
            .store(ctx.cast_mut(), Ordering::Relaxed);
        self.dispatch
            .fn_ptr
            .store(task_fn as *mut (), Ordering::Relaxed);
        self.dispatch
            .task_count
            .store(task_count, Ordering::Relaxed);
        self.dispatch.next_task.0.store(0, Ordering::Relaxed);
        self.dispatch
            .completed_workers
            .0
            .store(0, Ordering::Relaxed);

        let next_gen = self.local_gen.wrapping_add(1);
        self.local_gen = next_gen;
        self.dispatch
            .generation
            .0
            .store(next_gen, Ordering::Release);

        // Audio thread participates in work-stealing alongside workers.
        loop {
            let idx = self.dispatch.next_task.0.fetch_add(1, Ordering::Relaxed);
            if idx >= task_count {
                break;
            }
            task_fn(ctx, idx);
        }

        // Spin-wait until every worker has published its DSP writes via Release.
        while self.dispatch.completed_workers.0.load(Ordering::Acquire) < num_workers {
            std::hint::spin_loop();
        }

        self.dispatch
            .ctx_ptr
            .store(std::ptr::null_mut(), Ordering::Relaxed);
    }
}

impl Drop for DagWavePool {
    fn drop(&mut self) {
        self.dispatch.shutdown.0.store(true, Ordering::Release);
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    /// Deterministic stereo sine + harmonic oscillator for parity and routing tests.
    struct SineTrack {
        freq_hz: f32,
        sample_rate: f32,
        amp: f32,
        phase: f32,
    }

    impl SineTrack {
        fn new(freq_hz: f32, amp: f32) -> Self {
            Self {
                freq_hz,
                sample_rate: 48_000.0,
                amp,
                phase: 0.0,
            }
        }
    }

    impl TrackProcessor for SineTrack {
        fn process(&mut self, out_l: &mut [f32], out_r: &mut [f32], _frame_offset: u64) {
            let step = TAU * self.freq_hz / self.sample_rate;
            for i in 0..out_l.len() {
                let s = self.phase.sin() * self.amp;
                let c = (self.phase * 1.5).cos() * self.amp * 0.5;
                out_l[i] = s + c * 0.25;
                out_r[i] = s * 0.85 - c * 0.25;
                self.phase += step;
                if self.phase >= TAU {
                    self.phase -= TAU;
                }
            }
        }

        fn reset(&mut self) {
            self.phase = 0.0;
        }
    }

    /// Stateful one-pole stereo low-pass + soft-clipper insert processor.
    struct OnePoleInsert {
        coeff: f32,
        drive: f32,
        z_l: f32,
        z_r: f32,
    }

    impl OnePoleInsert {
        fn new(coeff: f32, drive: f32) -> Self {
            Self {
                coeff,
                drive,
                z_l: 0.0,
                z_r: 0.0,
            }
        }
    }

    impl BusProcessor for OnePoleInsert {
        fn process_in_place(&mut self, left: &mut [f32], right: &mut [f32], _frame_offset: u64) {
            let a = self.coeff;
            let b = 1.0 - a;
            for i in 0..left.len() {
                self.z_l = a * left[i] + b * self.z_l;
                self.z_r = a * right[i] + b * self.z_r;
                left[i] = (self.z_l * self.drive).tanh();
                right[i] = (self.z_r * self.drive).tanh();
            }
        }

        fn reset(&mut self) {
            self.z_l = 0.0;
            self.z_r = 0.0;
        }
    }

    /// Controllable track for silence-gating sleep & instant wake verification.
    struct GatedTrack {
        level: Arc<AtomicU32Bits>,
        calls: Arc<AtomicUsize>,
        pending_midi: Arc<AtomicBool>,
    }

    struct AtomicU32Bits(std::sync::atomic::AtomicU32);

    impl AtomicU32Bits {
        fn new(v: f32) -> Self {
            Self(std::sync::atomic::AtomicU32::new(v.to_bits()))
        }
        fn load(&self) -> f32 {
            f32::from_bits(self.0.load(Ordering::Relaxed))
        }
        fn store(&self, v: f32) {
            self.0.store(v.to_bits(), Ordering::Relaxed);
        }
    }

    impl TrackProcessor for GatedTrack {
        fn process(&mut self, out_l: &mut [f32], out_r: &mut [f32], _frame_offset: u64) {
            self.calls.fetch_add(1, Ordering::Relaxed);
            self.pending_midi.store(false, Ordering::Relaxed);
            let lvl = self.level.load();
            out_l.fill(lvl);
            out_r.fill(lvl);
        }

        fn has_pending_midi(&self) -> bool {
            self.pending_midi.load(Ordering::Relaxed)
        }
    }

    /// Heavy deterministic DSP track for multi-core speedup benchmarking.
    struct HeavyDspTrack {
        initial_phase: f32,
        phase: f32,
        step: f32,
        z1: f32,
        z2: f32,
        harmonics: usize,
    }

    impl HeavyDspTrack {
        fn new(seed: usize, harmonics: usize) -> Self {
            let initial_phase = (seed as f32) * 0.13;
            Self {
                initial_phase,
                phase: initial_phase,
                step: TAU * (110.0 + (seed as f32) * 7.5) / 48_000.0,
                z1: 0.0,
                z2: 0.0,
                harmonics,
            }
        }
    }

    impl TrackProcessor for HeavyDspTrack {
        fn process(&mut self, out_l: &mut [f32], out_r: &mut [f32], _frame_offset: u64) {
            for i in 0..out_l.len() {
                let mut acc_l = 0.0f32;
                let mut acc_r = 0.0f32;
                let p = self.phase;
                for h in 1..=self.harmonics {
                    let hf = h as f32;
                    let s = (p * hf + self.z1 * 0.15).sin() / hf;
                    let c = (p * hf * 1.01 + self.z2 * 0.15).cos() / hf;
                    acc_l += s;
                    acc_r += c;
                }
                self.z1 = 0.2 * acc_l + 0.8 * self.z1;
                self.z2 = 0.2 * acc_r + 0.8 * self.z2;
                out_l[i] = (self.z1 * 0.25).tanh();
                out_r[i] = (self.z2 * 0.25).tanh();
                self.phase += self.step;
                if self.phase >= TAU {
                    self.phase -= TAU;
                }
            }
        }

        fn reset(&mut self) {
            self.phase = self.initial_phase;
            self.z1 = 0.0;
            self.z2 = 0.0;
        }
    }

    fn build_64_track_4_bus_graph(worker_threads: usize) -> DagScheduler {
        let mut tracks = Vec::with_capacity(64);
        for t in 0..64usize {
            let output = match t % 5 {
                0 => OutputTarget::Bus(0),
                1 => OutputTarget::Bus(1),
                2 => OutputTarget::Bus(2),
                3 => OutputTarget::Bus(3),
                _ => OutputTarget::Master,
            };
            let mix = TrackMix {
                gain_db: -6.0 + (t % 7) as f32 * 0.5,
                mute: t == 63,
                solo: false,
                pan: ((t % 9) as f32 - 4.0) * 0.2,
            };
            let mut node = TrackNode::new(t, Box::new(SineTrack::new(80.0 + t as f32 * 13.0, 0.05)))
                .with_output(output)
                .with_mix(mix)
                .with_insert(Box::new(OnePoleInsert::new(0.25 + (t % 4) as f32 * 0.1, 1.1)));
            if t % 3 == 0 {
                node = node.with_send(SendRoute::pre_fader(0, 0.2));
            }
            if t % 4 == 0 {
                node = node.with_send(SendRoute::post_fader(1, 0.3));
            }
            tracks.push(node);
        }

        // Multi-level bus hierarchy:
        // Wave 1: Bus 0 (feeds Bus 2 + sends pre-fader to Bus 3), Bus 1 (feeds Bus 2)
        // Wave 2: Bus 2 (feeds Bus 3)
        // Wave 3: Bus 3 (feeds Master)
        let buses = vec![
            BusNode::new(0)
                .with_output(OutputTarget::Bus(2))
                .with_send(SendRoute::pre_fader(3, 0.15))
                .with_processor(Box::new(OnePoleInsert::new(0.35, 1.05))),
            BusNode::new(1)
                .with_output(OutputTarget::Bus(2))
                .with_processor(Box::new(OnePoleInsert::new(0.4, 1.02))),
            BusNode::new(2)
                .with_output(OutputTarget::Bus(3))
                .with_processor(Box::new(OnePoleInsert::new(0.5, 1.0))),
            BusNode::new(3)
                .with_output(OutputTarget::Master)
                .with_processor(Box::new(OnePoleInsert::new(0.6, 0.95))),
        ];

        let master = MasterNode::new()
            .with_gain(0.85)
            .with_processor(Box::new(OnePoleInsert::new(0.7, 1.0)));

        match DagScheduler::new(tracks, buses, master, worker_threads) {
            Ok(s) => s,
            Err(e) => panic!("failed to build 64-track 4-bus scheduler: {e:?}"),
        }
    }

    #[test]
    fn topological_ordering_and_cycle_rejection() {
        let tracks = vec![
            TrackNode::new(0, Box::new(SineTrack::new(220.0, 0.1)))
                .with_output(OutputTarget::Bus(0)),
            TrackNode::new(1, Box::new(SineTrack::new(330.0, 0.1)))
                .with_output(OutputTarget::Bus(1)),
        ];

        // Valid 3-wave bus DAG: [0, 1] -> [2] -> [3] -> Master.
        let buses = vec![
            BusNode::new(0)
                .with_output(OutputTarget::Bus(2))
                .with_send(SendRoute::post_fader(3, 0.25)),
            BusNode::new(1).with_output(OutputTarget::Bus(2)),
            BusNode::new(2).with_output(OutputTarget::Bus(3)),
            BusNode::new(3).with_output(OutputTarget::Master),
        ];

        let plan = match DagPlan::build(&tracks, &buses) {
            Ok(p) => p,
            Err(e) => panic!("expected valid plan, got {e:?}"),
        };
        assert_eq!(plan.track_count(), 2);
        assert_eq!(plan.bus_count(), 4);
        assert_eq!(plan.bus_waves(), &[vec![0, 1], vec![2], vec![3]]);
        assert_eq!(plan.total_waves(), 5);

        // Self-loop rejection: Bus 0 -> Bus 0.
        let self_loop = vec![BusNode::new(0).with_output(OutputTarget::Bus(0))];
        assert_eq!(
            DagPlan::build(&[], &self_loop).err(),
            Some(DagError::CycleDetected)
        );

        // Two-node cycle: Bus 0 -> Bus 1 -> Bus 0.
        let two_cycle = vec![
            BusNode::new(0).with_output(OutputTarget::Bus(1)),
            BusNode::new(1).with_output(OutputTarget::Bus(0)),
        ];
        assert_eq!(
            DagPlan::build(&[], &two_cycle).err(),
            Some(DagError::CycleDetected)
        );

        // Three-node send cycle: Bus 0 -> Bus 1 -> Bus 2 --send--> Bus 0.
        let send_cycle = vec![
            BusNode::new(0).with_output(OutputTarget::Bus(1)),
            BusNode::new(1).with_output(OutputTarget::Bus(2)),
            BusNode::new(2)
                .with_output(OutputTarget::Master)
                .with_send(SendRoute::post_fader(0, 0.5)),
        ];
        assert_eq!(
            DagPlan::build(&[], &send_cycle).err(),
            Some(DagError::CycleDetected)
        );

        // Out-of-bounds bus target rejection.
        let bad_dst = vec![
            TrackNode::new(7, Box::new(SineTrack::new(440.0, 0.1)))
                .with_output(OutputTarget::Bus(9)),
        ];
        assert_eq!(
            DagPlan::build(&bad_dst, &[]).err(),
            Some(DagError::InvalidDestination {
                source: 7,
                destination: 9
            })
        );
    }

    #[test]
    fn bit_identical_parity_serial_vs_parallel_64_tracks_4_buses() {
        let mut serial_sched = build_64_track_4_bus_graph(0);
        let mut parallel_sched = build_64_track_4_bus_graph(4);

        let total_frames = MAX_BLOCK * 8; // 1024 frames across 8 blocks
        let mut ser_l = vec![0.0f32; total_frames];
        let mut ser_r = vec![0.0f32; total_frames];
        let mut par_l = vec![0.0f32; total_frames];
        let mut par_r = vec![0.0f32; total_frames];

        serial_sched.render_serial(&mut ser_l, &mut ser_r);
        parallel_sched.render_parallel(&mut par_l, &mut par_r);

        let mut max_abs_diff = 0.0f32;
        let mut energy = 0.0f32;
        for i in 0..total_frames {
            let dl = (ser_l[i] - par_l[i]).abs();
            let dr = (ser_r[i] - par_r[i]).abs();
            if dl > max_abs_diff {
                max_abs_diff = dl;
            }
            if dr > max_abs_diff {
                max_abs_diff = dr;
            }
            assert_eq!(
                ser_l[i].to_bits(),
                par_l[i].to_bits(),
                "left bit mismatch at frame {i}: serial={} parallel={}",
                ser_l[i],
                par_l[i]
            );
            assert_eq!(
                ser_r[i].to_bits(),
                par_r[i].to_bits(),
                "right bit mismatch at frame {i}: serial={} parallel={}",
                ser_r[i],
                par_r[i]
            );
            energy += ser_l[i].abs() + ser_r[i].abs();
        }

        assert_eq!(max_abs_diff, 0.0, "expected bit-identical output");
        assert!(energy > 1.0, "rendered audio should be non-silent");
    }

    #[test]
    fn zero_heap_allocations_during_render_parallel_and_silence_tracker() {
        let mut sched = build_64_track_4_bus_graph(4);
        let mut out_l = [0.0f32; MAX_BLOCK];
        let mut out_r = [0.0f32; MAX_BLOCK];
        let mut tracker = SilenceTracker::default();

        // Warm up one block before entering assert_no_alloc.
        sched.render_parallel(&mut out_l, &mut out_r);

        assert_no_alloc::assert_no_alloc(|| {
            for _ in 0..16 {
                sched.render_parallel(&mut out_l, &mut out_r);
                let _ = tracker.observe_block(&out_l, &out_r);
                let _ = tracker.wake_on_input(&out_l, &out_r);
            }
            tracker.wake();
        });

        assert!(out_l.iter().any(|&v| v.abs() > 1e-4));
    }

    #[test]
    fn silence_gating_sleep_and_instant_wake() {
        let level = Arc::new(AtomicU32Bits::new(0.0));
        let calls = Arc::new(AtomicUsize::new(0));
        let pending_midi = Arc::new(AtomicBool::new(false));

        let track = TrackNode::new(
            0,
            Box::new(GatedTrack {
                level: Arc::clone(&level),
                calls: Arc::clone(&calls),
                pending_midi: Arc::clone(&pending_midi),
            }),
        )
        .with_silence_tracker(SilenceTracker::new(SILENCE_THRESHOLD, 2048));

        let mut sched = match DagScheduler::new(vec![track], vec![], MasterNode::new(), 2) {
            Ok(s) => s,
            Err(e) => panic!("failed to create scheduler: {e:?}"),
        };

        let mut out_l = [0.0f32; MAX_BLOCK];
        let mut out_r = [0.0f32; MAX_BLOCK];

        // 15 blocks = 1920 frames (< 2048 hold window): track must still be awake.
        for _ in 0..15 {
            sched.render_parallel(&mut out_l, &mut out_r);
        }
        assert_eq!(calls.load(Ordering::Relaxed), 15);
        assert!(sched.track(0).is_some_and(|t| !t.is_asleep()));

        // 16th block reaches 2048 silent frames -> track goes to sleep.
        sched.render_parallel(&mut out_l, &mut out_r);
        assert_eq!(calls.load(Ordering::Relaxed), 16);
        assert!(sched.track(0).is_some_and(|t| t.is_asleep()));

        // Render 20 more blocks while asleep -> ZERO DSP invocations!
        for _ in 0..20 {
            sched.render_parallel(&mut out_l, &mut out_r);
        }
        assert_eq!(
            calls.load(Ordering::Relaxed),
            16,
            "sleeping track must consume zero DSP calls"
        );
        assert!(out_l.iter().all(|&v| v == 0.0));

        // Simulate instant MIDI NoteOn transient -> wakes immediately on next block!
        level.store(0.25);
        pending_midi.store(true, Ordering::Relaxed);
        sched.render_parallel(&mut out_l, &mut out_r);
        assert_eq!(calls.load(Ordering::Relaxed), 17);
        assert!(sched.track(0).is_some_and(|t| !t.is_asleep()));
        assert!((out_l[0] - 0.25).abs() < 1e-6);

        // Verify sub-threshold signal (-120 dBFS = 1e-6 < 3.16e-6) still sleeps after hold window.
        level.store(1.0e-6);
        for _ in 0..16 {
            sched.render_parallel(&mut out_l, &mut out_r);
        }
        assert!(sched.track(0).is_some_and(|t| t.is_asleep()));

        // Explicit wake_track also wakes instantaneously.
        level.store(0.5);
        sched.wake_track(0);
        assert!(sched.track(0).is_some_and(|t| !t.is_asleep()));
        sched.render_parallel(&mut out_l, &mut out_r);
        assert!((out_l[0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn multicore_speedup_sanity_64_heavy_dsp_tracks() {
        let cores = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        let workers = cores.saturating_sub(1).clamp(1, 7);

        let make_heavy = |w: usize| -> DagScheduler {
            let tracks: Vec<TrackNode> = (0..64)
                .map(|t| {
                    TrackNode::new(t, Box::new(HeavyDspTrack::new(t, 48)))
                        .with_output(OutputTarget::Bus(t % 4))
                })
                .collect();
            let buses = vec![
                BusNode::new(0).with_output(OutputTarget::Master),
                BusNode::new(1).with_output(OutputTarget::Master),
                BusNode::new(2).with_output(OutputTarget::Master),
                BusNode::new(3).with_output(OutputTarget::Master),
            ];
            match DagScheduler::new(tracks, buses, MasterNode::new(), w) {
                Ok(s) => s,
                Err(e) => panic!("failed to create heavy scheduler: {e:?}"),
            }
        };

        let mut serial_sched = make_heavy(0);
        let mut parallel_sched = make_heavy(workers);

        let blocks = 16usize;
        let mut ser_l = [0.0f32; MAX_BLOCK];
        let mut ser_r = [0.0f32; MAX_BLOCK];
        let mut par_l = [0.0f32; MAX_BLOCK];
        let mut par_r = [0.0f32; MAX_BLOCK];

        // Warm up workers.
        parallel_sched.render_parallel(&mut par_l, &mut par_r);
        parallel_sched.reset();

        let t0 = Instant::now();
        for _ in 0..blocks {
            serial_sched.render_serial(&mut ser_l, &mut ser_r);
        }
        let serial_dur = t0.elapsed();

        let t1 = Instant::now();
        for _ in 0..blocks {
            parallel_sched.render_parallel(&mut par_l, &mut par_r);
        }
        let parallel_dur = t1.elapsed();

        // Verify bit-identical final block even under heavy parallel load.
        for i in 0..MAX_BLOCK {
            assert_eq!(ser_l[i].to_bits(), par_l[i].to_bits());
            assert_eq!(ser_r[i].to_bits(), par_r[i].to_bits());
        }

        let speedup = serial_dur.as_secs_f64() / parallel_dur.as_secs_f64().max(1e-9);
        eprintln!(
            "DAG 64 heavy tracks ({blocks}x{MAX_BLOCK} frames, {cores} cores / {} total threads): serial={:.3}ms, parallel={:.3}ms, speedup={:.2}x",
            workers + 1,
            serial_dur.as_secs_f64() * 1000.0,
            parallel_dur.as_secs_f64() * 1000.0,
            speedup,
        );

        if cores >= 2 {
            assert!(
                speedup > 1.2,
                "expected multi-core speedup > 1.2x on {cores} cores, got {speedup:.2}x (serial={serial_dur:?}, parallel={parallel_dur:?})"
            );
        }
    }
}
