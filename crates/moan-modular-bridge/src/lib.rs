// SPDX-License-Identifier: GPL-3.0-only
//! Hardware, MIDI/MPE/MIDI 2.0, OSC 1.0/1.1, and Modular MCP Bridge (`moan-modular-bridge`).
//!
//! Connects EuropaRack (`moan-modular`) to:
//! - MIDI 1.0, MPE, and MIDI 2.0 UMP 16-channel polyphonic CV with 1-click MIDI Learn
//! - Bidirectional UDP OSC 1.0/1.1 over bounded lock-free SPSC `rtrb` rings
//! - 9 specialized Modular MCP tool schemas and deterministic handlers

#![deny(clippy::unwrap_used, clippy::expect_used)]

pub mod mcp_tools;
pub mod midi_cv;
pub mod osc;

pub use mcp_tools::{
    ModularToolRegistry, ModularToolRequest, ModularToolSchema,
};
pub use midi_cv::{
    MidiCvBridge, MidiLearnBinding, MidiLearnRouter, MidiLearnSource, MidiLearnTarget,
    MidiProtocol, MpeConfig, PolyCvFrame, MAX_MIDI_LEARN_MAPPINGS,
};
pub use osc::{
    decode_packet, encode_packet, AudioToOscEvent, OscArg, OscBridge, OscBridgeConfig, OscError,
    OscMessage, OscPacket, OscToAudioEvent, MAX_OSC_BUNDLE_DEPTH, MAX_OSC_PACKET_BYTES,
    OSC_RING_CAPACITY,
};
