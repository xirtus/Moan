// SPDX-License-Identifier: GPL-3.0-only
//! Native stdio JSON-RPC 2.0 MCP server, atomic DAW transaction safety layer,
//! natural-language musical DSL tools, and audio-aware Mix Doctor for Moan Studio.

#![deny(clippy::unwrap_used, clippy::expect_used)]

pub mod chord_theory;
pub mod dsl_tools;
pub mod mix_doctor;
pub mod server;
pub mod transaction;

pub use chord_theory::{
    guitar_fretboard_voicing, note_name, parse_note_name, reharmonize_melody, suggest_progression,
    voice_lead_progression, Chord, ChordQuality, GuitarVoicing, ProgressionStyle,
    ReharmonizedStep, VoicedChord, STANDARD_GUITAR_TUNING,
};

pub use dsl_tools::{bjorklund, DawToolProvider, ScaleKind};
pub use mix_doctor::{
    analyze_audio, compare_pre_post_fx, parse_wav_bytes, read_wav_file, MixDoctorError,
    MixDoctorReport, PrePostDeltaReport, SpectralBands, TransientMetrics,
};
pub use server::{
    McpError, McpServer, ResourceDefinition, ResourceProvider, ToolDefinition, ToolProvider,
    PROTOCOL_VERSION,
};
pub use transaction::{
    verify_session_invariants, DawSessionSnapshot, McpDawSession, RenderedAudio, SessionTransaction,
    SympFxState, SympInstrumentState, TransactionError, DEFAULT_SAMPLE_RATE, MAX_BPM, MAX_GAIN_DB,
    MIN_BPM, MIN_GAIN_DB,
};
