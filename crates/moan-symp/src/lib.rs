//! Project SYMP → Moan Studio & `prowave-engine` bridge.
//!
//! Exposes the complete zero-dependency, zero-allocation Project SYMP synthesis & studio FX
//! catalog of instruments, studio FX processors and faceplate skins through `prowave_engine::BlockInstrument` and `prowave_engine::BlockEffect`.

pub mod chimera_bridge;
mod instrument_references;
mod monolith;
pub mod vox_neural_bridge;
pub use instrument_references::{instrument_reference, InstrumentReference};
pub use symp_fablesynth::{
    params as fablesynth_params, wavetables as fablesynth_wavetables, FableSynth,
};
pub use symp_model::ui_skin::{
    self, lookup_faceplate, ChassisMaterial, DisplayWidget, FaceplateTheme, KnobStyle,
    LiquidGlassStyle, SYMP_FACEPLATE_CATALOG,
};
pub use symp_model::{
    ParamSpec, PresetMeta, SympEffect, SympEvent, SympEventKind, SympInstrument,
};
pub use symp_freyja::{symp as freyja_controls, tables as freyja_tables, wt_maps as freyja_wavetables, SympFreyjaEngine};
pub use symp_halcyon::SympHalcyonEngine;
pub use symp_riptide::instrument as riptide_controls;
pub use symp_model::TuningTable;

use prowave_engine::{BlockEffect, BlockInstrument, PITCH_BEND_CONTROL};
use symp_dsp::*;

/// Whether a catalog entry is a playable software instrument or a stereo audio effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SympKind {
    Instrument,
    Effect,
}

/// Static catalog entry describing one Project SYMP instrument or effect.
#[derive(Clone, Copy, Debug)]
pub struct SympPluginEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub tagline: &'static str,
    pub kind: SympKind,
}

/// Complete catalog of all Project SYMP instruments and studio effects wired into Moan.
pub const CATALOG: &[SympPluginEntry] = &[
    // ── Acoustic & Physical Modeling (V2 Calibrated + V1) ──
    SympPluginEntry {
        id: "org.symp.violin_v2",
        name: "SYMP Violin V2",
        category: "Acoustic",
        tagline: "Closed-loop bowed violin physical model with rosin & Cremona body IR",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.cello_v2",
        name: "SYMP Cello V2",
        category: "Acoustic",
        tagline: "Closed-loop bowed cello physical model with deep modal body",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.trumpet_v2",
        name: "SYMP Trumpet V2",
        category: "Acoustic",
        tagline: "Brass lip-reed waveguide trumpet with mute & growl expression",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.trombone_v2",
        name: "SYMP Trombone V2",
        category: "Acoustic",
        tagline: "Continuous-slide brass waveguide trombone with bell formants",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.sax_v2",
        name: "SYMP Tenor Sax V2",
        category: "Acoustic",
        tagline: "Conical-bore single-reed saxophone with embouchure bite & sub-tone",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.strings",
        name: "SYMP Strings",
        category: "Acoustic",
        tagline: "Solo violin & cello expressive bowed waveguide synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.trombone",
        name: "SYMP Trombone",
        category: "Acoustic",
        tagline: "Expressive slide trombone with harmonic lip-valve physics",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.trumpet",
        name: "SYMP Trumpet",
        category: "Acoustic",
        tagline: "Concert & muted jazz trumpet physical model",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.sax",
        name: "SYMP Sax",
        category: "Acoustic",
        tagline: "Single-reed saxophone with register venting & breath turbulence",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.bass",
        name: "SYMP Bass",
        category: "Bass",
        tagline: "Fretless, split-coil, slap & upright double bass physical model",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.world",
        name: "SYMP World",
        category: "World",
        tagline: "Shakuhachi, duduk, erhu, oud, koto/sitar & cimbalom cinema suite",
        kind: SympKind::Instrument,
    },
    // ── Modal, Particle & Coupled-Body Physics ──
    SympPluginEntry {
        id: "org.symp.resonator",
        name: "SYMP Resonator",
        category: "Physical",
        tagline: "Dual serial/parallel 64-mode physical resonator (9 acoustic bodies)",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.collide",
        name: "SYMP Collide",
        category: "Physical",
        tagline: "2D Newtonian elastic particle collision synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.coupled4",
        name: "SYMP Coupled-4",
        category: "Physical",
        tagline: "4-body energy-stable relational physics synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.elements",
        name: "SYMP Elements",
        category: "Physical",
        tagline: "64-mode modal physical-modeling synthesizer with bow, blow & strike exciters",
        kind: SympKind::Instrument,
    },
    // ── Flagship Analog, Hybrid, Wavetable & FM ──
    SympPluginEntry {
        id: "org.symp.apex",
        name: "SYMP Apex",
        category: "Synth",
        tagline: "Flagship 8-voice hybrid synth: PolyBLEP + FM/Ring/Sync, Ladder/SVF, ADAA2, MSEG & 8-Macro matrix",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.freyja",
        name: "SYMP Freyja",
        category: "Synth",
        tagline: "Semi-modular 3-osc hybrid synth with 260 factory patches",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.wave",
        name: "SYMP Wave",
        category: "Synth",
        tagline: "Dual-wavetable spectral warp synthesizer with 44 presets",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.riptide",
        name: "SYMP Riptide",
        category: "Synth",
        tagline: "Two-scene hybrid synth: 12 oscillator types, deep modulation and a 16-slot FX rack",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.obx",
        name: "SYMP OB-X",
        category: "Analog",
        tagline: "Vintage discrete-voice polyphonic analog brass & pad synth",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.halcyon",
        name: "SYMP Halcyon",
        category: "Analog",
        tagline: "Six-voice two-DCO polysynth with sync, cross-mod and stereo chorus; loads tone SysEx banks",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.poly60",
        name: "SYMP Poly-60",
        category: "Analog",
        tagline: "Classic 6-voice DCO poly synth with BBD chorus",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.monod",
        name: "SYMP Mono-D",
        category: "Analog",
        tagline: "3-oscillator transistor ladder monosynth for deep bass & leads",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.poly5",
        name: "SYMP Poly-5",
        category: "Analog",
        tagline: "5-voice poly-mod analog polysynth, 512-program factory bank",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.hexafm",
        name: "SYMP HexaFM",
        category: "FM",
        tagline: "Bit-exact 6-operator FM (Dexed port), 3 engines, 1,056 factory voices, DX7 SysEx",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.fm6",
        name: "SYMP FM-6",
        category: "FM",
        tagline: "6-operator 32-algorithm digital FM synthesizer with 44 patches",
        kind: SympKind::Instrument,
    },
    // ── Keys, Guitars & Drums ──
    SympPluginEntry {
        id: "org.symp.tine",
        name: "SYMP Tine",
        category: "Keys",
        tagline: "Physical tine electric piano with bark, bell & stereo tremolo",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.grand",
        name: "SYMP Grand",
        category: "Keys",
        tagline: "Concert grand piano waveguide model with sympathetic strings",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.guitar",
        name: "SYMP Guitar",
        category: "Keys",
        tagline: "Electric & acoustic guitar physical model with pickup & amp chain",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.drums",
        name: "SYMP Drums",
        category: "Drums",
        tagline: "Zero-sample physical modeling acoustic & electronic drum kit",
        kind: SympKind::Instrument,
    },
    // ── Granular, Cinema & West Coast ──
    SympPluginEntry {
        id: "org.symp.cloud",
        name: "SYMP Cloud",
        category: "Granular",
        tagline: "36-grain cinematic granular cloud & shimmer synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.choir",
        name: "SYMP Choir",
        category: "Cinema",
        tagline: "Formant-morphing cinematic vocal ensemble synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.dread",
        name: "SYMP Dread",
        category: "Cinema",
        tagline: "Dark sub-harmonic cinematic drone & tension engine",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.impact",
        name: "SYMP Impact",
        category: "Cinema",
        tagline: "Trailer braams, sub-drops & physical metallic impacts",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.westcoast",
        name: "SYMP WestCoast",
        category: "Modular",
        tagline: "Complex wavefolder, vactrol low-pass gate & 12 microtonal tunings",
        kind: SympKind::Instrument,
    },
    // ── Retro Console & Chiptune ──
    SympPluginEntry {
        id: "org.symp.fami8",
        name: "SYMP Fami-8",
        category: "Retro",
        tagline: "Cycle-accurate 1.789 MHz 5-ch 2A03 APU with 32 musical & SFX presets",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.fm4",
        name: "SYMP FM-4",
        category: "Retro",
        tagline: "16-bit 4-op OPN2 console FM synth with SSG-EG & 9-bit ladder DAC",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.chipbox",
        name: "SYMP ChipBox",
        category: "Retro",
        tagline: "10-chip multi-console chiptune synthesizer with rapid arpeggiator",
        kind: SympKind::Instrument,
    },
    // ── Horizon / Boutique Analog, Spectral & Generative Collection ──
    SympPluginEntry {
        id: "org.symp.horizon",
        name: "SYMP Horizon",
        category: "Analog",
        tagline: "Dual-layer bi-timbral cinematic analog polysynth",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.dualis",
        name: "SYMP Dualis",
        category: "Analog",
        tagline: "8-voice dual-filter stereo analog polysynth",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.monolith",
        name: "SYMP Monolith",
        category: "Analog",
        tagline: "4-oscillator semi-modular ladder synth with patch cables and 8-step sequencer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.sub37",
        name: "SYMP Monolith 37",
        category: "Analog",
        tagline: "Paraphonic ladder sub-bass & acid lead powerhouse",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.swarmsaw",
        name: "SYMP SwarmSaw",
        category: "Synth",
        tagline: "7-oscillator detuned hypersaw & rave chord engine",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.binaura",
        name: "SYMP Binaura",
        category: "Synth",
        tagline: "Binaural dual-ear phase-offset analog polysynth",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.acidic",
        name: "SYMP Acidic",
        category: "Analog",
        tagline: "Squelchy 18dB diode-filter acid bassline synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.abyss",
        name: "SYMP Abyss",
        category: "Granular",
        tagline: "Spectral freeze & evolving dark ambient drone synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.shimmer_grand",
        name: "SYMP ShimmerGrand",
        category: "Granular",
        tagline: "Granular shimmer piano with octave pitch-cloud sustain",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.mist",
        name: "SYMP Mist",
        category: "Granular",
        tagline: "Real-time granular texture & atmospheric cloud processor",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.arpeggia",
        name: "SYMP Arpeggia",
        category: "Synth",
        tagline: "Polyphonic chord-run & generative arpeggio synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.crystal4",
        name: "SYMP Crystal-4",
        category: "Synth",
        tagline: "90s 4-tone digital linear-arithmetic & glass bell synth",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.piston",
        name: "SYMP Piston",
        category: "Drums",
        tagline: "Industrial pneumatic & metallic physical percussion synth",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.fractura",
        name: "SYMP Fractura",
        category: "Drums",
        tagline: "Physics-driven chaotic glitch & modal drum machine",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.quadra4",
        name: "SYMP Quadra-4",
        category: "Analog",
        tagline: "4-voice paraphonic brass & string divide-down synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.droplet",
        name: "SYMP Droplet",
        category: "Physical",
        tagline: "Liquid resonant water-drop & marimba modal synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.euclid",
        name: "SYMP Euclid",
        category: "Drums",
        tagline: "Euclidean polyrhythm & syncopated percussive synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.borealis",
        name: "SYMP Borealis",
        category: "Synth",
        tagline: "Nordic virtual-analog brass & sparkling lead synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.helios",
        name: "SYMP Helios",
        category: "Synth",
        tagline: "4-oscillator hybrid wavetable/vector solar polysynth",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.prism_k",
        name: "SYMP Prism-K",
        category: "Synth",
        tagline: "Hyper-unison supersaw trance & stadium lead synth",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.mirage16",
        name: "SYMP Mirage-16",
        category: "Synth",
        tagline: "16-voice lush ambient oasis & evolving pad synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.nova3",
        name: "SYMP Nova-3",
        category: "Synth",
        tagline: "3-oscillator liquid-glass virtual analog dance polysynth",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.spectra_xy",
        name: "SYMP SpectraXY",
        category: "Synth",
        tagline: "XY harmonic vector morphing additive synthesizer",
        kind: SympKind::Instrument,
    },
    // ── SWTD Waves 4–6 native interpretations ──
    SympPluginEntry {
        id: "org.symp.ba55",
        name: "SYMP Bassline-55",
        category: "Analog",
        tagline: "Mono bass with accent, glide and driven filter",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.matratze",
        name: "SYMP Matra-4",
        category: "Analog",
        tagline: "Four oscillators, stereo ladder filters and delay",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.holzweg",
        name: "SYMP Labyrinthine",
        category: "Analog",
        tagline: "Parallel filter and wavefolder with generative pitch",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.reeves",
        name: "SYMP Reeves-16",
        category: "Analog",
        tagline: "Dual-layer analog-style synthesis",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.f1ve",
        name: "SYMP Fivefold",
        category: "Analog",
        tagline: "Polyphonic oscillator FM and drive",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.pipapo",
        name: "SYMP Pinnacle-3",
        category: "Synth",
        tagline: "Three-oscillator hybrid poly with stereo effects",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.holymoly",
        name: "SYMP Evolve-4",
        category: "Synth",
        tagline: "Four-oscillator hybrid with feedback and delay",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.treegone",
        name: "SYMP Tritone-6",
        category: "Analog",
        tagline: "Three-oscillator poly with modulation and drive",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.hartermist",
        name: "SYMP Artemis Mist",
        category: "Analog",
        tagline: "Dual-oscillator poly with modulation and stereo effects",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.herrin",
        name: "SYMP Domino",
        category: "Synth",
        tagline: "Stereo hybrid poly with two oscillator groups",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.fr4nky",
        name: "SYMP Franky Lab",
        category: "Modular",
        tagline: "Multiple oscillator and filter models with stereo effects",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.fikhst",
        name: "SYMP Vhik-X",
        category: "Synth",
        tagline: "Nine experimental drone and texture algorithms",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.dr34mless",
        name: "SYMP Night City-8",
        category: "Synth",
        tagline: "Eight-voice dual-layer poly with stereo ambience",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.schultz",
        name: "SYMP Pulse-98",
        category: "Analog",
        tagline: "Three-oscillator mono with sync and low-end EQ",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.problem12",
        name: "SYMP Parable-12",
        category: "Synth",
        tagline: "Four digital oscillators, character shaping and tuned feedback",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.unfassbar",
        name: "SYMP Wave-M",
        category: "Synth",
        tagline: "Dual-wavetable poly with bit reduction and stereo effects",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.kirre",
        name: "SYMP Kira-2",
        category: "Synth",
        tagline: "Dual oscillator groups and stereo effects",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.franzbaer",
        name: "SYMP Franz-14",
        category: "Drums",
        tagline: "Fourteen analog-style percussion voices",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.drumfruit",
        name: "SYMP Fruit Impact-10",
        category: "Drums",
        tagline: "Ten percussion voices with drive and reverb",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.hexenkessel",
        name: "SYMP Kessel-10",
        category: "Drums",
        tagline: "Ten percussion voices with bus processing",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.hd0815",
        name: "SYMP Thunder-4",
        category: "Drums",
        tagline: "Four percussion voices and a shared FX bus",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.dampf",
        name: "SYMP Steam Edge",
        category: "Drums",
        tagline: "Two-oscillator percussion voice",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.pilsner23",
        name: "SYMP Chaos Coil-4",
        category: "Drums",
        tagline: "Four percussion channels with a chaos source",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.t000r",
        name: "SYMP Rhythm-1000",
        category: "Drums",
        tagline: "Multi-voice rhythm synth with bus filtering",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.herzrasen",
        name: "SYMP Heartbeat-12",
        category: "Drums",
        tagline: "Twelve percussion voices with dynamics and stereo FX",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.flywheel",
        name: "SYMP Flywheel",
        category: "Keys",
        tagline: "Nine drawbars, key percussion and a rotary speaker",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.boardwalk",
        name: "SYMP Boardwalk",
        category: "Keys",
        tagline: "Transistor organ with reed and flute buses",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.arcade",
        name: "SYMP Arcade",
        category: "Keys",
        tagline: "Nine stop switches with shaped reeds and stereo vibrato",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.gossamer",
        name: "SYMP Gossamer",
        category: "Keys",
        tagline: "Six octave-locked string and brass ranks with three ensemble taps",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.kink",
        name: "SYMP Kink",
        category: "Synth",
        tagline: "Dual-line phase distortion with velocity-sensitive contour",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.sparrow",
        name: "SYMP Sparrow",
        category: "Keys",
        tagline: "Hammered steel reeds with asymmetrical pickup and stereo tremolo",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.tangent",
        name: "SYMP Tangent",
        category: "Keys",
        tagline: "Plucked keyboard with two pickups, coil reversal and adjustable damping",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.spool",
        name: "SYMP Spool",
        category: "Keys",
        tagline: "Tape Strip Keyboard",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.mosaic",
        name: "SYMP Mosaic",
        category: "Keys",
        tagline: "Companding Sampler",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.folio",
        name: "SYMP Folio",
        category: "Keys",
        tagline: "Spectral Workstation",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.pinfield",
        name: "SYMP Pinfield",
        category: "Synth",
        tagline: "Patch Matrix and Spring",
        kind: SympKind::Instrument,
    },
    // ── Studio FX Suite (13 Stereo Audio Effects) ──
    SympPluginEntry {
        id: "org.symp.fx.relay",
        name: "SYMP Relay",
        category: "Filter",
        tagline: "20-band live vocoder with internal chord carrier and split input",
        kind: SympKind::Effect,
    },
    SympPluginEntry {
        id: "org.symp.fx.bubblegum",
        name: "SYMP Bubblegum",
        category: "Modulation",
        tagline: "Parallel BBD Chorus+Flange hybrid with ±105% liquid steel-drum swirl",
        kind: SympKind::Effect,
    },
    SympPluginEntry {
        id: "org.symp.fx.gateverb",
        name: "SYMP GateVerb",
        category: "Reverb",
        tagline: "80s gated drum reverb + reverse lookahead swell + modulated hall",
        kind: SympKind::Effect,
    },
    SympPluginEntry {
        id: "org.symp.fx.swirl",
        name: "SYMP Swirl",
        category: "Modulation",
        tagline: "Through-zero tape flanger, servo bounce, 24-stage phaser & BBD chorus",
        kind: SympKind::Effect,
    },
    SympPluginEntry {
        id: "org.symp.fx.swarm",
        name: "SYMP Swarm",
        category: "Imaging",
        tagline: "8-voice 3D Doppler spatializer, binaural ITD & 12-pole Hilbert shifter",
        kind: SympKind::Effect,
    },
    SympPluginEntry {
        id: "org.symp.fx.dynamics",
        name: "SYMP Dynamics",
        category: "Dynamics",
        tagline: "FET All-Buttons, T4B Opto, Serial FET→Opto, Bus Glue & Reverse Expander",
        kind: SympKind::Effect,
    },
    SympPluginEntry {
        id: "org.symp.fx.filterlab",
        name: "SYMP FilterLab",
        category: "Filter",
        tagline: "4-slot stereo/M-S ZDF filter, diode scream, vowel morph & 16-step seq",
        kind: SympKind::Effect,
    },
    SympPluginEntry {
        id: "org.symp.fx.reel3",
        name: "SYMP Reel-3",
        category: "Delay",
        tagline: "3-head analog tape echo with wow, flutter & saturation",
        kind: SympKind::Effect,
    },
    SympPluginEntry {
        id: "org.symp.fx.sidepulse",
        name: "SYMP SidePulse",
        category: "Dynamics",
        tagline: "Tempo-synced rhythmic ducking & sidechain pump shaper",
        kind: SympKind::Effect,
    },
    SympPluginEntry {
        id: "org.symp.fx.chronoverb",
        name: "SYMP ChronoVerb",
        category: "Reverb",
        tagline: "Time-warped shimmer & pitch-drifting algorithmic reverb",
        kind: SympKind::Effect,
    },
    SympPluginEntry {
        id: "org.symp.fx.tapebrake",
        name: "SYMP TapeBrake",
        category: "Modulation",
        tagline: "Turntable / tape-stop vinyl brake & reverse stutter FX",
        kind: SympKind::Effect,
    },
    SympPluginEntry {
        id: "org.symp.bowed_v3",
        name: "SYMP Bowed Strings V3",
        category: "Acoustic",
        tagline: "Hysteretic stick-slip Violin, Viola, Cello & Contrabass with 16-mode body IRs",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.winds_v3",
        name: "SYMP Winds & Brass V3",
        category: "Acoustic",
        tagline: "Conical/cylindrical Sax, Clarinet, Flute & 2-DOF lip-valve shockwave Brass",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.unsampled_grand",
        name: "SYMP Unsampled Grand",
        category: "Keys",
        tagline: "Zero-sample 3-string trichord grand piano with Stulov felt hammer & sympathetic strings",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.pipa_pluck",
        name: "SYMP Pipa & World Pluck",
        category: "World",
        tagline: "Dual-course physical plucked Pipa, Harp, Koto, Sitar jawari & Acoustic Guitar",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.vocal_tract",
        name: "SYMP Vocal Tract",
        category: "Cinema",
        tagline: "24-section Kelly-Lochbaum physical vocal-tract waveguide with nasal branch",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.gutter_chaos",
        name: "SYMP Gutter Chaos",
        category: "Physical",
        tagline: "Duffing chaotic nonlinear oscillator coupled into a 16-band resonant filterbank",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.ddsp_neural",
        name: "SYMP Neural-Physical DDSP",
        category: "Acoustic",
        tagline: "64-harmonic additive + filtered-noise residual driven by a #![no_std] control MLP",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.fdtd_plate",
        name: "SYMP FDTD Nonlinear Plate",
        category: "Drums",
        tagline: "L1d-resident 16x16 SIMD 2D Kirchhoff/Berger nonlinear gong, cymbal & timpani plate",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.sms_v5",
        name: "SYMP Acoustic V5 (Hybrid SMS)",
        category: "Acoustic",
        tagline: "Multi-pitch x multi-dynamic 48-harmonic Hybrid Sample-Modeling from CC0 anechoic recordings",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.bowed_v6",
        name: "SYMP Bowed Strings V6 (Helmholtz + Body IR)",
        category: "Strings",
        tagline: "Bow-driven Helmholtz stick-slip exciter coupled into real 1024-tap deconvolved wood body IRs",
        kind: SympKind::Instrument,
    },
    // ── Vintage Analog & Hybrid Classics (Clean-Room Schematics) ──
    SympPluginEntry {
        id: "org.symp.drums808",
        name: "SYMP Rhythm 808",
        category: "Drums",
        tagline: "Bridged-T analog drum synthesizer with 6-oscillator metallic bank & handclap",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.drums909",
        name: "SYMP Rhythm 909",
        category: "Drums",
        tagline: "Hybrid tri-core kick/snare/toms with 6-bit procedural metallic hats & cymbals",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.drums606",
        name: "SYMP Rhythm 606",
        category: "Drums",
        tagline: "Analog Drumatix rhythm synthesizer with 6-oscillator metallic cymbals",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.korg20",
        name: "SYMP K-20 Dual-Filter",
        category: "Synth",
        tagline: "Dual VCO + ring mod through screaming Sallen-Key resonant HPF & LPF",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.sh101",
        name: "SYMP Mono-101",
        category: "Synth",
        tagline: "Single-VCO + sub-oscillator + 4-pole OTA resonant lowpass monosynth",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.proone",
        name: "SYMP Mono-P1",
        category: "Synth",
        tagline: "Dual-VCO hard-sync & poly-mod monosynth with 4-pole resonant filter",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.matrix15",
        name: "SYMP Matrix-15",
        category: "Synth",
        tagline: "6-voice polyphonic dual-VCO analog synth with 15-mode pole-mixing filter",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.chimera",
        name: "MoanVox",
        category: "Vocals",
        tagline: "FDTD physical-modeling vocal tract, glottis & articulator voice synthesizer",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.bsrack",
        name: "SYMP Bass Station",
        category: "Synth",
        tagline: "Dual-DCO + sub-oscillator monosynth with 12/24 dB switchable acid filter",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.sp12",
        name: "SYMP SP-1200",
        category: "Drums",
        tagline: "12-bit 26.04 kHz companding drum machine with SSM2044 analog lowpass filter",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.virusv",
        name: "SYMP Virus-V",
        category: "Synth",
        tagline: "6-voice HyperSaw + FM + dual 15-mode multimode filter virtual-analog synth",
        kind: SympKind::Instrument,
    },
    SympPluginEntry {
        id: "org.symp.fx.touchpad",
        name: "SYMP TouchPad",
        category: "Multi Effects",
        tagline: "XY tactile performance filter, repeater & glitch processor",
        kind: SympKind::Effect,
    },
    SympPluginEntry {
        id: "org.symp.fx.iron_inductor",
        name: "SYMP Iron Inductor",
        category: "Distortion",
        tagline: "Jiles-Atherton ferromagnetic transformer hysteresis & passive RLC console EQ",
        kind: SympKind::Effect,
    },
];

/// Returns all instrument entries in [`CATALOG`].
pub fn instruments() -> impl Iterator<Item = &'static SympPluginEntry> {
    CATALOG.iter().filter(|e| e.kind == SympKind::Instrument)
}

/// Returns all stereo effect entries in [`CATALOG`].
pub fn effects() -> impl Iterator<Item = &'static SympPluginEntry> {
    CATALOG.iter().filter(|e| e.kind == SympKind::Effect)
}

/// Looks up a catalog entry by its stable reverse-DNS `id`.
pub fn find_entry(id: &str) -> Option<&'static SympPluginEntry> {
    CATALOG.iter().find(|e| e.id == id)
}

#[inline(never)]
fn box_inst<T: SympInstrument + Send + 'static>(
    f: impl FnOnce() -> T,
) -> Box<dyn SympInstrument + Send> {
    Box::new(f())
}

/// Instantiates any Project SYMP instrument by its catalog `id` at `sample_rate` (Hz).
pub fn instantiate_instrument(id: &str, sample_rate: f32) -> Option<Box<dyn SympInstrument + Send>> {
    let sr = sample_rate.clamp(16_000.0, 192_000.0);
    let inst: Box<dyn SympInstrument + Send> = match id {
        "org.symp.violin_v2" => box_inst(|| SympAcousticV2Engine::new(sr, AcousticV2Model::ViolinV2)),
        "org.symp.cello_v2" => box_inst(|| SympAcousticV2Engine::new(sr, AcousticV2Model::CelloV2)),
        "org.symp.trumpet_v2" => box_inst(|| SympAcousticV2Engine::new(sr, AcousticV2Model::TrumpetV2)),
        "org.symp.trombone_v2" => box_inst(|| SympAcousticV2Engine::new(sr, AcousticV2Model::TromboneV2)),
        "org.symp.sax_v2" => box_inst(|| SympAcousticV2Engine::new(sr, AcousticV2Model::TenorSaxV2)),
        "org.symp.strings" => box_inst(|| SympStringsEngine::new(sr, StringsPreset::solo_violin())),
        "org.symp.trombone" => box_inst(|| SympTromboneEngine::new(sr, TrombonePreset::orchestral_tenor())),
        "org.symp.trumpet" => box_inst(|| SympTrumpetEngine::new(sr, TrumpetPreset::concert_bb())),
        "org.symp.sax" => box_inst(|| SympSaxEngine::new(sr, SaxPreset::tenor_jazz())),
        "org.symp.bass" => box_inst(|| SympBassEngine::new(sr, BassPreset::split_coil_70s())),
        "org.symp.world" => box_inst(|| SympWorldEngine::new(sr, WorldPreset::samurai_shakuhachi())),
        "org.symp.resonator" => box_inst(|| SympResonatorEngine::new(sr)),
        "org.symp.collide" => box_inst(|| SympCollideEngine::new(sr)),
        "org.symp.coupled4" => box_inst(|| SympCoupled4Engine::new(sr)),
        "org.symp.elements" => box_inst(|| symp_mutable::SympElementsEngine::new(sr)),
        "org.symp.apex" => box_inst(|| SympApexEngine::new(sr)),
        "org.symp.freyja" => box_inst(|| symp_freyja::SympFreyjaEngine::new(sr)),
        "org.symp.wave" => box_inst(|| SympWaveEngine::new(sr, WavePreset::cyber_lead())),
        "org.symp.riptide" => box_inst(|| symp_riptide::Riptide::with_library(sr)),
        "org.symp.obx" => box_inst(|| SympObxEngine::new(sr)),
        "org.symp.halcyon" => box_inst(|| symp_halcyon::SympHalcyonEngine::new(sr)),
        "org.symp.poly60" => box_inst(|| SympPoly60Engine::new(sr, Poly60Preset::synthwave_pluck())),
        "org.symp.monod" => box_inst(|| SympMonoDEngine::new(sr, MonoDPreset::sub_bass_1971())),
        "org.symp.poly5" => box_inst(|| symp_dsp::poly5_pro::SympPoly5ProEngine::new(sr)),
        "org.symp.hexafm" => box_inst(|| symp_hexafm::HexaFm::new(sr)),
        "org.symp.fm6" => box_inst(|| SympFm6Engine::new(sr, Fm6Preset::epiano_1())),
        "org.symp.flywheel" => box_inst(|| registers::Registers::new(sr, registers::Model::Wheel)),
        "org.symp.boardwalk" => box_inst(|| registers::Registers::new(sr, registers::Model::Bars)),
        "org.symp.arcade" => box_inst(|| registers::Registers::new(sr, registers::Model::Tabs)),
        "org.symp.gossamer" => box_inst(|| registers::Registers::new(sr, registers::Model::Strings)),
        "org.symp.kink" => box_inst(|| registers::Registers::new(sr, registers::Model::Phase)),
        "org.symp.sparrow" => box_inst(|| registers::Registers::new(sr, registers::Model::Reed)),
        "org.symp.tangent" => box_inst(|| registers::Registers::new(sr, registers::Model::Clav)),
        "org.symp.spool" => box_inst(|| archive::Archive::new(sr, archive::Model::Spool)),
        "org.symp.mosaic" => box_inst(|| archive::Archive::new(sr, archive::Model::Mosaic)),
        "org.symp.folio" => box_inst(|| archive::Archive::new(sr, archive::Model::Folio)),
        "org.symp.pinfield" => box_inst(|| archive::Archive::new(sr, archive::Model::Pinfield)),
        "org.symp.tine" => box_inst(|| SympTineEngine::new(sr, TinePreset::neo_soul_butter())),
        "org.symp.grand" => box_inst(|| SympGrandEngine::new(sr, GrandPreset::concert_grand())),
        "org.symp.guitar" => box_inst(|| SympGuitarEngine::new(sr, GuitarPreset::humbucker_vintage())),
        "org.symp.drums" => box_inst(|| SympDrumsEngine::new(sr, DrumKitPreset::studio_maple())),
        "org.symp.cloud" => box_inst(|| SympCloudEngine::new(sr, CloudPreset::glass_cathedral())),
        "org.symp.choir" => box_inst(|| SympChoirEngine::new(sr)),
        "org.symp.dread" => box_inst(|| SympDreadEngine::new(sr)),
        "org.symp.impact" => box_inst(|| SympImpactEngine::new(sr)),
        "org.symp.westcoast" => box_inst(|| SympWestCoastEngine::new(sr)),
        "org.symp.fami8" => box_inst(|| SympFami8Engine::new(sr)),
        "org.symp.fm4" => box_inst(|| SympFm4Engine::new(sr)),
        "org.symp.chipbox" => box_inst(|| SympChipBoxEngine::new(sr)),
        "org.symp.horizon" => box_inst(|| SympOffworldEngine::new(sr)),
        "org.symp.dualis" => box_inst(|| SympMuse8Engine::new(sr)),
        "org.symp.monolith" => box_inst(|| monolith::Studio(symp_dsp::semimod::SympMonolithEngine::new(sr))),
        "org.symp.sub37" => box_inst(|| SympSub37Engine::new(sr)),
        "org.symp.swarmsaw" => box_inst(|| SympSupersaw98Engine::new(sr)),
        "org.symp.binaura" => box_inst(|| SympBinauralGEngine::new(sr)),
        "org.symp.acidic" => box_inst(|| SympAcid101Engine::new(sr)),
        "org.symp.abyss" => box_inst(|| SympVoidDroneEngine::new(sr)),
        "org.symp.shimmer_grand" => box_inst(|| SympGrainPianoEngine::new(sr)),
        "org.symp.mist" => box_inst(|| SympMonsoonEngine::new(sr)),
        "org.symp.arpeggia" => box_inst(|| SympChordRunEngine::new(sr)),
        "org.symp.crystal4" => box_inst(|| SympDigital990Engine::new(sr)),
        "org.symp.piston" => box_inst(|| SympSteamPercEngine::new(sr)),
        "org.symp.fractura" => box_inst(|| SympChaosDrumsEngine::new(sr)),
        "org.symp.quadra4" => box_inst(|| SympParaphonic4Engine::new(sr)),
        "org.symp.droplet" => box_inst(|| SympHydrateEngine::new(sr)),
        "org.symp.euclid" => box_inst(|| SympSyncopEngine::new(sr)),
        "org.symp.borealis" => box_inst(|| SympNordicA1Engine::new(sr)),
        "org.symp.helios" => box_inst(|| SympSolariumEngine::new(sr)),
        "org.symp.prism_k" => box_inst(|| SympHypersawEngine::new(sr)),
        "org.symp.mirage16" => box_inst(|| SympOaseEngine::new(sr)),
        "org.symp.nova3" => box_inst(|| SympSuperlovaEngine::new(sr)),
        "org.symp.spectra_xy" => box_inst(|| SympHarmonicXYEngine::new(sr)),
        "org.symp.ba55" => box_inst(|| symp_dsp::swtd_wave4_poly::SympBassline55Engine::new(sr)),
        "org.symp.matratze" => box_inst(|| symp_dsp::swtd_wave4_poly::SympMatriarch4Engine::new(sr)),
        "org.symp.holzweg" => box_inst(|| symp_dsp::swtd_wave4_poly::SympLabyrinthEngine::new(sr)),
        "org.symp.reeves" => box_inst(|| symp_dsp::swtd_wave4_poly::SympRev16Engine::new(sr)),
        "org.symp.f1ve" => box_inst(|| symp_dsp::swtd_wave4_poly::SympTake5Engine::new(sr)),
        "org.symp.pipapo" => box_inst(|| symp_dsp::swtd_wave4_poly::SympPeak3Engine::new(sr)),
        "org.symp.holymoly" => box_inst(|| symp_dsp::swtd_wave4_poly::SympEvolver4Engine::new(sr)),
        "org.symp.treegone" => box_inst(|| symp_dsp::swtd_wave4_poly::SympTrigon6Engine::new(sr)),
        "org.symp.hartermist" => box_inst(|| symp_dsp::swtd_wave4_poly::SympArtemisEngine::new(sr)),
        "org.symp.herrin" => box_inst(|| symp_dsp::swtd_wave4_poly::SympDominoEngine::new(sr)),
        "org.symp.fr4nky" => box_inst(|| symp_dsp::swtd_wave5_digital::SympFrankyLabEngine::new(sr)),
        "org.symp.fikhst" => box_inst(|| symp_dsp::swtd_wave5_digital::SympVhikXEngine::new(sr)),
        "org.symp.dr34mless" => box_inst(|| symp_dsp::swtd_wave5_digital::SympNightCity8Engine::new(sr)),
        "org.symp.schultz" => box_inst(|| symp_dsp::swtd_wave5_digital::SympPulse98Engine::new(sr)),
        "org.symp.problem12" => box_inst(|| symp_dsp::swtd_wave5_digital::SympProphet12Engine::new(sr)),
        "org.symp.unfassbar" => box_inst(|| symp_dsp::swtd_wave5_digital::SympWaveMEngine::new(sr)),
        "org.symp.kirre" => box_inst(|| symp_dsp::swtd_wave5_digital::SympKyra2Engine::new(sr)),
        "org.symp.franzbaer" => box_inst(|| symp_dsp::swtd_wave6_drums::SympTanzBear14Engine::new(sr)),
        "org.symp.drumfruit" => box_inst(|| symp_dsp::swtd_wave6_drums::SympBruteImpact10Engine::new(sr)),
        "org.symp.hexenkessel" => box_inst(|| symp_dsp::swtd_wave6_drums::SympHexDrums10Engine::new(sr)),
        "org.symp.hd0815" => box_inst(|| symp_dsp::swtd_wave6_drums::SympPerkons4Engine::new(sr)),
        "org.symp.dampf" => box_inst(|| symp_dsp::swtd_wave6_drums::SympEdgePerc2Engine::new(sr)),
        "org.symp.pilsner23" => box_inst(|| symp_dsp::swtd_wave6_drums::SympPulsar4Engine::new(sr)),
        "org.symp.t000r" => box_inst(|| symp_dsp::swtd_wave6_drums::SympRhythm1000Engine::new(sr)),
        "org.symp.herzrasen" => box_inst(|| symp_dsp::swtd_wave6_drums::SympRytm12Engine::new(sr)),
        "org.symp.bowed_v3" => box_inst(|| SympBowedV3Engine::new(sr, BowedInstrument::Violin)),
        "org.symp.winds_v3" => box_inst(|| SympWindsV3Engine::new(sr)),
        "org.symp.unsampled_grand" => box_inst(|| SympUnsampledGrandEngine::default_at(sr)),
        "org.symp.pipa_pluck" => box_inst(|| SympPipaPluckEngine::default_at(sr)),
        "org.symp.vocal_tract" => box_inst(|| SympVocalTractEngine::new(sr)),
        "org.symp.gutter_chaos" => box_inst(|| SympGutterChaosEngine::new(sr)),
        "org.symp.ddsp_neural" => box_inst(|| SympDdspEngine::new(sr, DdspPreset::SoloViolinNeural)),
        "org.symp.fdtd_plate" => box_inst(|| SympFdtdPlateEngine::default_engine(sr)),
        "org.symp.sms_v5" => box_inst(|| SympSmsV5Engine::default_engine(sr)),
        "org.symp.bowed_v6" => box_inst(|| SympBowedV6Engine::default_engine(sr)),
        "org.symp.drums808" => box_inst(|| SympDrums808Engine::new(sr)),
        "org.symp.drums909" => box_inst(|| SympDrums909Engine::new(sr)),
        "org.symp.drums606" => box_inst(|| SympDrums606Engine::new(sr)),
        "org.symp.korg20" => box_inst(|| SympKorg20Engine::new(sr)),
        "org.symp.sh101" => box_inst(|| SympSh101Engine::new(sr)),
        "org.symp.proone" => box_inst(|| SympProOneEngine::new(sr)),
        "org.symp.matrix15" => box_inst(|| SympMatrix15Engine::new(sr)),
        "org.symp.chimera" => box_inst(|| chimera_bridge::SympChimeraEngine::new(sr)),
        "org.symp.bsrack" => box_inst(|| SympBassStationEngine::new(sr)),
        "org.symp.sp12" => box_inst(|| SympSp12Engine::new(sr)),
        "org.symp.virusv" => box_inst(|| SympVirusVEngine::new(sr)),
        _ => return None,
    };
    Some(inst)
}

/// Instantiates any Project SYMP stereo audio effect by its catalog `id` at `sample_rate` (Hz).
pub fn instantiate_effect(id: &str, sample_rate: f32) -> Option<Box<dyn SympEffect + Send>> {
    let sr = sample_rate.clamp(16_000.0, 192_000.0);
    let fx: Box<dyn SympEffect + Send> = match id {
        "org.symp.fx.relay" => Box::new(vocoder::Vocoder::new(sr)),
        "org.symp.fx.bubblegum" => Box::new(SympBubblegum::new(sr)),
        "org.symp.fx.gateverb" => Box::new(SympGateVerb::new(sr)),
        "org.symp.fx.swirl" => Box::new(SympSwirl::new(sr)),
        "org.symp.fx.swarm" => Box::new(SympSwarm::new(sr)),
        "org.symp.fx.dynamics" => Box::new(SympDynamics::new(sr)),
        "org.symp.fx.filterlab" => Box::new(SympFilterLab::new(sr)),
        "org.symp.fx.reel3" => Box::new(SympTapeCat::new(sr)),
        "org.symp.fx.sidepulse" => Box::new(SympPump::new(sr)),
        "org.symp.fx.chronoverb" => Box::new(SympTimeZone::new(sr)),
        "org.symp.fx.tapebrake" => Box::new(SympRewind::new(sr)),
        "org.symp.fx.touchpad" => Box::new(SympSlideXY::new(sr)),
        "org.symp.fx.iron_inductor" => Box::new(SympIronInductor::new(sr)),
        _ => return None,
    };
    Some(fx)
}

/// Zero-allocation adapter bridging any [`SympInstrument`] into `prowave_engine::BlockInstrument`.
pub struct SympBlockInstrument {
    inner: Box<dyn SympInstrument + Send>,
    pending: [SympEvent; 128],
    pending_len: usize,
}

impl SympBlockInstrument {
    pub fn new(inner: Box<dyn SympInstrument + Send>) -> Self {
        let empty = SympEvent {
            sample_offset: 0,
            kind: SympEventKind::ControlChange { cc: 123, value: 0.0 },
        };
        Self {
            inner,
            pending: [empty; 128],
            pending_len: 0,
        }
    }

    #[inline]
    fn push_event(&mut self, kind: SympEventKind) {
        use SympEventKind::*;
        if self.pending_len == self.pending.len() {
            // A dense automation burst must not strand voices or the sustain
            // pedal. Evict a continuous gesture first and keep MIDI ordering.
            let release = matches!(kind, NoteOff { .. } | ControlChange { cc: 120 | 123, .. })
                || matches!(kind, ControlChange { cc: 64 | 66, value } if value < 0.5);
            let replace = self.pending.iter().position(|event| match event.kind {
                ChannelPressure { .. } | PitchBend { .. } => true,
                ControlChange { cc: 1 | 11 | 74, .. } => true,
                _ => false,
            });
            if let Some(index) = replace {
                self.pending.copy_within(index + 1.., index);
                self.pending_len -= 1;
            } else if release {
                // With no disposable gestures, prefer a clean stop to stuck notes.
                self.all_notes_off();
            } else {
                return;
            }
        }
        self.pending[self.pending_len] = SympEvent {
            sample_offset: 0,
            kind,
        };
        self.pending_len += 1;
    }
}

impl BlockInstrument for SympBlockInstrument {
    fn note_on(&mut self, pitch: u8, vel: u8) {
        self.push_event(SympEventKind::NoteOn {
            note: pitch.min(127),
            velocity: (vel.clamp(1, 127) as f32) / 127.0,
        });
    }

    fn note_off(&mut self, pitch: u8) {
        self.push_event(SympEventKind::NoteOff {
            note: pitch.min(127),
        });
    }

    fn control(&mut self, number: u8, value: u16) {
        if number == PITCH_BEND_CONTROL {
            let semi = ((value.min(16383) as f32) - 8192.0) / 8192.0 * 2.0;
            self.push_event(SympEventKind::PitchBend { semitones: semi });
        } else if number == prowave_engine::CHANNEL_PRESSURE_CONTROL {
            self.push_event(SympEventKind::ChannelPressure {
                pressure: f32::from(value.min(127)) / 127.0,
            });
        } else if number < 128 {
            self.push_event(SympEventKind::ControlChange {
                cc: number,
                value: (value.min(127) as f32) / 127.0,
            });
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let specs = self.inner.param_specs();
        if let Some(spec) = specs.get(index) {
            self.inner.set_param(spec.id, value);
        }
    }

    fn load_preset(&mut self, preset: usize) {
        self.inner.load_preset(preset);
    }

    fn set_tempo(&mut self, bpm: f32) {
        self.inner.set_tempo(bpm);
    }

    fn all_notes_off(&mut self) {
        self.pending_len = 0;
        self.push_event(SympEventKind::ControlChange { cc: 123, value: 0.0 });
        self.inner.reset();
    }

    fn reset(&mut self) {
        self.pending_len = 0;
        self.inner.reset();
    }

    fn render_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let n = self.pending_len;
        self.pending_len = 0;
        self.inner.process(&self.pending[..n], left, right);
    }
}

/// Instantiates a ready-to-play `BlockInstrument` for `prowave_engine::SfPlayer::instrument`.
pub fn instantiate_block_instrument(
    id: &str,
    sample_rate: f32,
    preset: usize,
    params: &[f32],
) -> Option<Box<dyn BlockInstrument>> {
    let mut inst = instantiate_instrument(id, sample_rate)?;
    inst.load_preset(preset);
    let specs = inst.param_specs();
    for (i, &val) in params.iter().enumerate() {
        if let Some(spec) = specs.get(i) {
            if val.is_finite() {
                inst.set_param(spec.id, val);
            }
        }
    }
    Some(Box::new(SympBlockInstrument::new(inst)))
}

/// Zero-allocation adapter bridging any [`SympEffect`] into `prowave_engine::BlockEffect`.
pub struct SympBlockEffect {
    inner: Box<dyn SympEffect + Send>,
}

impl SympBlockEffect {
    pub fn new(inner: Box<dyn SympEffect + Send>) -> Self {
        Self { inner }
    }
}

impl BlockEffect for SympBlockEffect {
    fn set_param(&mut self, index: usize, norm: f32) {
        let specs = self.inner.param_specs();
        if let Some(spec) = specs.get(index) {
            let v = spec.min + norm.clamp(0.0, 1.0) * (spec.max - spec.min);
            self.inner.set_param(spec.id, v);
        }
    }

    fn process(&mut self, in_l: &[f32], in_r: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        out_l.copy_from_slice(in_l);
        out_r.copy_from_slice(in_r);
        self.inner.process_stereo(out_l, out_r);
    }

    fn reset(&mut self) {
        self.inner.reset();
    }
}

/// Instantiates a ready-to-insert `BlockEffect` for a mixer Audio FX slot.
pub fn instantiate_block_effect(
    id: &str,
    sample_rate: f32,
    preset: usize,
) -> Option<Box<dyn BlockEffect>> {
    let mut fx = instantiate_effect(id, sample_rate)?;
    fx.load_preset(preset);
    Some(Box::new(SympBlockEffect::new(fx)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_pressure_keeps_note_and_pedal_releases() {
        let mut s = SympBlockInstrument::new(instantiate_instrument("org.symp.violin_v2", 48000.0).unwrap());
        s.note_on(60, 100);
        s.control(64, 127);
        for v in 0..256 {
            s.control(prowave_engine::CHANNEL_PRESSURE_CONTROL, v % 128);
        }
        s.note_off(60);
        s.control(64, 0);
        assert!(matches!(s.pending[0].kind, SympEventKind::NoteOn { note: 60, .. }));
        assert!(matches!(s.pending[125].kind, SympEventKind::ChannelPressure { pressure } if pressure == 1.0));
        assert_eq!(s.pending[126].kind, SympEventKind::NoteOff { note: 60 });
        assert_eq!(s.pending[127].kind, SympEventKind::ControlChange { cc: 64, value: 0.0 });
        s.reset();
        for note in 0..128 { s.note_on(note, 64); }
        s.note_off(0);
        assert_eq!(s.pending[0].kind, SympEventKind::ControlChange { cc: 123, value: 0.0 });
        assert_eq!(s.pending_len, 2);
    }

    #[test]
    fn live_aftertouch_changes_violin_audio_and_clamps_to_midi_range() {
        fn render(pressure: Option<u16>) -> Vec<(f32, f32)> {
            let inst =
                instantiate_block_instrument("org.symp.violin_v2", 48_000.0, 0, &[]).unwrap();
            let mut player = prowave_engine::SfPlayer::instrument(inst, 48_000.0);
            player.note_on(60, 96);
            for _ in 0..4096 {
                player.render();
            }
            if let Some(value) = pressure {
                player.control(prowave_engine::CHANNEL_PRESSURE_CONTROL, value);
            }
            (0..4096).map(|_| player.render()).collect()
        }

        let soft = render(Some(0));
        let firm = render(Some(127));
        assert!(firm == render(Some(u16::MAX)), "pressure must saturate");
        assert!(firm != render(None), "aftertouch should change bow force");
        let delta = soft
            .iter()
            .zip(&firm)
            .map(|(a, b)| (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2))
            .sum::<f32>();
        assert!(
            delta.is_finite() && delta > 1e-5,
            "difference energy = {delta}"
        );
    }

    #[test]
    fn every_catalog_instrument_instantiates_and_renders_finite_audio() {
        let mut count = 0usize;
        for entry in instruments() {
            let mut inst = instantiate_block_instrument(entry.id, 48_000.0, 0, &[])
                .unwrap_or_else(|| panic!("failed to instantiate {}", entry.id));
            inst.note_on(60, 100);
            let mut l = [0.0f32; 128];
            let mut r = [0.0f32; 128];
            for _ in 0..8 {
                l.fill(0.0);
                r.fill(0.0);
                inst.render_block(&mut l, &mut r);
                assert!(
                    l.iter().chain(r.iter()).all(|s| s.is_finite()),
                    "non-finite sample from {}",
                    entry.id
                );
            }
            count += 1;
        }
        assert_eq!(count, 118);
    }

    #[test]
    fn new_synths_render_every_factory_patch() {
        let references = instrument_references::REFERENCES;
        assert_eq!(references.len(), 25);
        let mut ids = std::collections::HashSet::new();
        for (id, _) in references {
            assert!(ids.insert(id));
            let entry = find_entry(id).unwrap();
            let mut inst = instantiate_instrument(id, 48_000.0).unwrap();
            assert_eq!(inst.instrument_id(), entry.id);
            assert_eq!(inst.display_name(), entry.name);

            let mut param_ids = std::collections::HashSet::new();
            for spec in inst.param_specs() {
                assert!(param_ids.insert(spec.id), "{id}: {}", spec.name);
                for value in [spec.min, spec.max] {
                    inst.set_param(spec.id, value);
                    assert_eq!(inst.get_param(spec.id), value, "{id}: {}", spec.name);
                }
            }
            assert!(inst.preset_count() > 0);
            for preset in 0..inst.preset_count() {
                inst.reset();
                inst.load_preset(preset);
                let note = if entry.category == "Drums" { 36 } else { 60 };
                let attack = SympEvent {
                    sample_offset: 17,
                    kind: SympEventKind::NoteOn { note, velocity: 0.8 },
                };
                let release = SympEvent {
                    sample_offset: 63,
                    kind: SympEventKind::NoteOff { note },
                };
                let mut peak = 0.0_f32;
                let mut left = [0.0; 256];
                let mut right = [0.0; 256];
                for block in 0..32 {
                    let events = match block {
                        0 => std::slice::from_ref(&attack),
                        24 => std::slice::from_ref(&release),
                        _ => &[],
                    };
                    inst.process(events, &mut left, &mut right);
                    for &sample in left.iter().chain(&right) {
                        assert!(sample.is_finite(), "{id} preset {preset}");
                        peak = peak.max(sample.abs());
                    }
                }
                assert!((1e-5..=1.0).contains(&peak), "{id} preset {preset} peak {peak}");
            }
        }
    }

    #[test]
    fn matra_extra_oscillators_sound_in_each_filter_route() {
        fn render(route: f32, extra_level: f32) -> [f32; 512] {
            let mut inst = instantiate_instrument("org.symp.matratze", 48_000.0).unwrap();
            inst.set_param(4, route);
            inst.set_param(18, extra_level);
            inst.set_param(20, extra_level);
            let mut left = [0.0; 512];
            let mut right = [0.0; 512];
            inst.process(
                &[SympEvent {
                    sample_offset: 0,
                    kind: SympEventKind::NoteOn { note: 60, velocity: 0.9 },
                }],
                &mut left,
                &mut right,
            );
            left
        }

        for route in [0.0, 1.0, 2.0] {
            let muted = render(route, 0.0);
            let audible = render(route, 0.65);
            let difference = muted.iter().zip(audible).map(|(a, b)| (a - b).abs()).sum::<f32>();
            assert!(difference > 0.01, "route {route}: {difference}");
        }
    }

    #[test]
    fn every_catalog_effect_instantiates_and_processes_finite_audio() {
        let mut count = 0usize;
        let in_l = [0.25f32; prowave_engine::PLUGIN_BLOCK];
        let in_r = [-0.25f32; prowave_engine::PLUGIN_BLOCK];
        let mut out_l = [0.0f32; prowave_engine::PLUGIN_BLOCK];
        let mut out_r = [0.0f32; prowave_engine::PLUGIN_BLOCK];
        for entry in effects() {
            let mut fx = instantiate_block_effect(entry.id, 48_000.0, 0)
                .unwrap_or_else(|| panic!("failed to instantiate {}", entry.id));
            fx.process(&in_l, &in_r, &mut out_l, &mut out_r);
            assert!(
                out_l.iter().chain(out_r.iter()).all(|s| s.is_finite()),
                "non-finite output from {}",
                entry.id
            );
            count += 1;
        }
        assert_eq!(count, 13);
    }
}
pub use symp_hexafm::core::ALGORITHMS as HEXA_ALGORITHMS;
pub use symp_hexafm::presets::BANK_NAMES as HEXA_BANK_NAMES;
pub use symp_freyja::presets::FACTORY as FREYJA_FACTORY;
