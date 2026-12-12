// SPDX-License-Identifier: GPL-3.0-or-later
//! Alias oscillator: port of Surge XT `src/common/dsp/oscillators/AliasOscillator.cpp/.h`
//! (Copyright 2018-2026 the Surge Synth Team).
//!
//! This oscillator is intentionally bad! Not recommended as an example of good DSP! An 8-bit
//! phase accumulator drives naive ramp / pulse / noise shapes, or indexes a 256-byte wavetable
//! (sine, TX quadrant shapes, live audio input, a 16-partial additive table, or "memory").
//!
//! # Memory waves
//!
//! Upstream, the "Memory From..." waves reinterpret raw process memory as an 8-bit wavetable:
//! the oscillator object itself, its `OscillatorStorage`, the patch `scenedata`, the
//! `DAWExtraStateStorage` and the step-sequencer storage. Safe Rust has no such memory, and the
//! C++ results depend on pointers and on compiler layout, so we reproduce the *intent* with
//! deterministic 256-byte images laid out like the C++ objects (on a 64-bit little-endian
//! target with libc++):
//!
//! - **This Alias Instance**: bytes 0..16 stand for the vtable pointer and alignment padding
//!   (zeros here); bytes 16..256 are the oscillator's own `output` block as little-endian
//!   `f32`, read live while the block is being written, exactly the region the C++ reads. So the
//!   wave is a feedback of its own previous output.
//! - **Oscillator Data**: the start of `OscillatorStorage`: zeroed vtable / pointer / empty
//!   `std::string` slots, then the `type` parameter's `val`, `val_default`, `val_min`,
//!   `val_max`, its id, and its `name` ("type"), `dispname` ("Type") and `name_storage` (the
//!   full patch name) strings.
//! - **Scene Data**: the first 64 `pdata` of the scene parameter array, taken from this voice's
//!   `localcopy` (upstream reads scene A's unmodulated `scenedata`). A slot's bits are its int
//!   lane if non-zero, else its float lane.
//! - **DAW Chunk Data**: the default-constructed `DAWExtraStateStorage` image.
//! - **Step Sequencer Data**: the default step sequences of scene A LFOs 1-3 (all steps 0,
//!   loop 0..15).
//!
//! The engine may supply real bytes for the scene / DAW / step-sequencer images with
//! [`AliasOscillator::set_memory_image`].
//!
//! # Float to unsigned conversions
//!
//! The C++ casts out-of-range floats to `uint8_t` / `uint32_t` (Wrap, Pulse "hardsync", Mask,
//! Audio In). That is undefined behaviour; x86 builds wrap modulo 2^8 / 2^32, which is the
//! sound the code intends ("wraparound"), while arm64 builds saturate or keep stray high bits.
//! We implement the x86 result everywhere.

use crate::alias_tables::*;
use crate::local_bb::*;
use crate::sine;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator, OscillatorStatics};
use symp_riptide_core::params::{sid, Parameter};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub const AO_WAVE: usize = 0;
pub const AO_WRAP: usize = 1;
pub const AO_MASK: usize = 2;
pub const AO_THRESHOLD: usize = 3;
pub const AO_BIT_DEPTH: usize = 4;
pub const AO_UNISON_DETUNE: usize = 5;
pub const AO_UNISON_VOICES: usize = 6;

/// `ao_waves`
pub mod waves {
    pub const SINE: i32 = 0;
    pub const RAMP: i32 = 1;
    pub const PULSE: i32 = 2;
    pub const NOISE: i32 = 3;
    pub const MEM_ALIAS: i32 = 4;
    pub const MEM_OSCDATA: i32 = 5;
    pub const MEM_SCENEDATA: i32 = 6;
    pub const MEM_DAWEXTRA: i32 = 7;
    pub const MEM_STEPSEQDATA: i32 = 8;
    pub const AUDIOBUFFER: i32 = 9;
    pub const SINE_TX2: i32 = 10;
    pub const SINE_TX3: i32 = 11;
    pub const SINE_TX4: i32 = 12;
    pub const SINE_TX5: i32 = 13;
    pub const SINE_TX6: i32 = 14;
    pub const SINE_TX7: i32 = 15;
    pub const SINE_TX8: i32 = 16;
    pub const ADDITIVE: i32 = 17;
    pub const N_WAVES: i32 = 18;
}
use waves::*;

pub const N_ADDITIVE_PARTIALS: usize = 16;

/// This linear representation is required for automation and needs to match the param ID the
/// UI is driven by (`alias_wave_name`).
pub const ALIAS_WAVE_NAMES: [&str; 18] = [
    "Sine",
    "Ramp",
    "Pulse",
    "Noise",
    "Alias Mem",
    "Osc Mem",
    "Scene Mem",
    "DAW Chunk Mem",
    "Step Seq Mem",
    "Audio In",
    "TX 2 Wave",
    "TX 3 Wave",
    "TX 4 Wave",
    "TX 5 Wave",
    "TX 6 Wave",
    "TX 7 Wave",
    "TX 8 Wave",
    "Additive",
];

/// Menu ordering and grouping of the wave parameter (the C++ `WaveRemapper`): streamed index ->
/// (display index, group name, display name).
pub fn wave_display_info(i: i32) -> (i32, &'static str, &'static str) {
    let display = match i {
        SINE | RAMP | PULSE | NOISE => i,
        ADDITIVE => 4,
        AUDIOBUFFER => 5,
        SINE_TX2..=SINE_TX8 => 6 + (i - SINE_TX2),
        MEM_ALIAS | MEM_OSCDATA => 13 + (i - MEM_ALIAS),
        MEM_STEPSEQDATA => 15,
        MEM_SCENEDATA => 16,
        MEM_DAWEXTRA => 17,
        _ => i,
    };
    let group = match i {
        SINE_TX2..=SINE_TX8 => "Quadrant Shaping",
        MEM_ALIAS | MEM_OSCDATA | MEM_STEPSEQDATA | MEM_SCENEDATA | MEM_DAWEXTRA => {
            "Memory From..."
        }
        _ => "",
    };
    const TX: [&str; 7] = ["TX 2", "TX 3", "TX 4", "TX 5", "TX 6", "TX 7", "TX 8"];
    let name = match i {
        SINE..=NOISE => ALIAS_WAVE_NAMES[i as usize],
        SINE_TX2..=SINE_TX8 => TX[(i - SINE_TX2) as usize],
        MEM_ALIAS => "This Alias Instance",
        MEM_OSCDATA => "Oscillator Data",
        MEM_SCENEDATA => "Scene Data",
        MEM_DAWEXTRA => "DAW Chunk Data",
        MEM_STEPSEQDATA => "Step Sequencer Data",
        AUDIOBUFFER => "Audio In",
        ADDITIVE => "Additive",
        _ => "ERROR",
    };
    (display, group, name)
}

/// Which memory image [`AliasOscillator::set_memory_image`] replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasMemory {
    SceneData,
    DawExtra,
    StepSeqData,
}

/// `UInt8RNG`: 8-bit xorshift. Based on http://en.wikipedia.org/wiki/Xorshift and inspired by
/// https://github.com/edrosten/8bit_rng and
/// http://www.donnelly-house.net/programming/cdp1802/8bitPRNGtest.html
#[derive(Clone, Copy, Debug)]
pub struct UInt8Rng {
    pub x: u8,
    pub y: u8,
    pub z: u8,
    pub a: u8,
    pub step_count: u8,
}

impl UInt8Rng {
    pub fn new(a: u8) -> Self {
        UInt8Rng {
            x: 21,
            y: 229,
            z: 181,
            a,
            step_count: 0,
        }
    }
    #[inline]
    pub fn step(&mut self) -> u8 {
        let t = self.x ^ self.x.wrapping_shl(3);
        self.x = self.y;
        self.y = self.z;
        self.z = self.a;
        self.a = self.a ^ (self.a >> 5) ^ (t ^ (t >> 2));
        self.a
    }
    #[inline]
    pub fn step_to(&mut self, sc: u8, every: u8) -> u8 {
        let mut r = self.a;
        while self.step_count != sc {
            self.step_count = self.step_count.wrapping_add(1);
            if self.step_count % every == 0 {
                r = self.step();
            }
        }
        r
    }
}

const fn default_stepseq_image() -> [u8; 256] {
    // StepSequencerStorage = { float steps[16]; int loop_start, loop_end; float shuffle;
    // uint64_t trigmask; } -> 88 bytes; defaults: steps 0, loop 0..15, shuffle 0, trigmask 0
    let mut b = [0u8; 256];
    b[68] = 15;
    b[88 + 68] = 15;
    b[176 + 68] = 15;
    b
}
const fn default_dawextra_image() -> [u8; 256] {
    // DAWExtraStateStorage: bool isPopulated, then (8-aligned) EditorState { int
    // instanceZoomFactor = -1; int current_scene, current_fx, current_osc[2]; bool isMSEGOpen,
    // msegStateIsPopulated; modsources modsource = ms_lfo1 (17), modsource_editor[2] = ms_lfo1;
    // int msegEditState[2][12]; int modulationSourceButtonState[2][12]; FormulaEditState
    // { int codeOrPrelude; bool debuggerOpen = false, userVarsOpen = true, builtInsOpen = true,
    // groupState[8] = true; std::string ... } ... }
    let mut b = [0u8; 256];
    b[8] = 0xff;
    b[9] = 0xff;
    b[10] = 0xff;
    b[11] = 0xff;
    b[32] = 17;
    b[36] = 17;
    b[40] = 17;
    let mut i = 245;
    while i < 255 {
        b[i] = 1;
        i += 1;
    }
    b
}
pub const DEFAULT_STEPSEQ_IMAGE: [u8; 256] = default_stepseq_image();
pub const DEFAULT_DAWEXTRA_IMAGE: [u8; 256] = default_dawextra_image();

#[derive(Clone, Copy, PartialEq, Eq)]
enum TableSrc {
    None,
    Sine,
    Shaped(usize),
    Dynamic,
    Image,
    SelfMem,
}

pub struct AliasOscillator {
    output: [f32; BLOCK_SIZE_OS],
    output_r: [f32; BLOCK_SIZE_OS],
    fmdepth: LagF32,
    char_filt: CharacterFilter,
    n_unison: usize,
    phase: [u32; MAX_UNISON],
    unison_offsets: [f32; MAX_UNISON],
    mix_l: [f32; MAX_UNISON],
    mix_r: [f32; MAX_UNISON],
    dynamic_wavetable: [u8; 256],
    /// blocks to wait before recalculating dynamic wavetable
    dynamic_wavetable_sleep: u32,
    /// Per-voice 8-bit noise generators (seeded from the storage RNG at construction).
    pub urng8: [UInt8Rng; MAX_UNISON],
    drift_lfo: [DriftLfo; MAX_UNISON],
    image: [u8; 256],
    scene_override: Option<[u8; 256]>,
    dawextra_override: Option<[u8; 256]>,
    stepseq_override: Option<[u8; 256]>,
    /// Patch "Character" (Surge `storage->getPatch().character`), read at `init`. 1 = neutral.
    pub character: i32,
}

impl AliasOscillator {
    pub fn new(storage: &Storage) -> Self {
        let mut urng8 = [UInt8Rng::new(0); MAX_UNISON];
        for r in urng8.iter_mut() {
            r.a = (storage.rand() & 0xFF) as u8;
        }
        AliasOscillator {
            output: [0.0; BLOCK_SIZE_OS],
            output_r: [0.0; BLOCK_SIZE_OS],
            fmdepth: LagF32::new(),
            char_filt: CharacterFilter::new(),
            n_unison: 1,
            phase: [0; MAX_UNISON],
            unison_offsets: [0.0; MAX_UNISON],
            mix_l: [1.0; MAX_UNISON],
            mix_r: [1.0; MAX_UNISON],
            dynamic_wavetable: [0; 256],
            dynamic_wavetable_sleep: 0,
            urng8,
            drift_lfo: [DriftLfo::new(); MAX_UNISON],
            image: [0; 256],
            scene_override: None,
            dawextra_override: None,
            stepseq_override: None,
            character: 1,
        }
    }

    /// Supply (or with `None`, revert to the built-in default) the bytes a memory wave reads.
    pub fn set_memory_image(&mut self, which: AliasMemory, bytes: Option<[u8; 256]>) {
        match which {
            AliasMemory::SceneData => self.scene_override = bytes,
            AliasMemory::DawExtra => self.dawextra_override = bytes,
            AliasMemory::StepSeqData => self.stepseq_override = bytes,
        }
    }

    #[inline]
    fn self_mem_byte(&self, idx: usize) -> u8 {
        if idx < 16 {
            0
        } else {
            let o = idx - 16;
            self.output[o >> 2].to_le_bytes()[o & 3]
        }
    }

    fn build_oscdata_image(&mut self, ctx: &OscCtx) {
        let b = &mut self.image;
        *b = [0; 256];
        let tp = &ctx.osc.params[sid::OSC_TYPE];
        let put =
            |b: &mut [u8; 256], at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(b, 48, tp.val.i as u32);
        put(b, 52, tp.val_default.i as u32);
        put(b, 56, tp.val_min.i as u32);
        put(b, 60, tp.val_max.i as u32);
        put(b, 72, tp.id as u32);
        let strs: [(&[u8], usize, usize); 3] = [
            (tp.name.as_bytes(), 76, 64),
            (b"Type", 140, 64),
            (tp.full_name.as_bytes(), 204, 52),
        ];
        for (s, at, cap) in strs {
            let n = s.len().min(cap.min(63));
            b[at..at + n].copy_from_slice(&s[..n]);
        }
    }

    fn build_scene_image(&mut self, ctx: &OscCtx) {
        if let Some(o) = self.scene_override {
            self.image = o;
            return;
        }
        self.image = [0; 256];
        for k in 0..64.min(ctx.osc.localcopy.len()) {
            let pd = ctx.osc.localcopy[k];
            let bits = if pd.i != 0 {
                pd.i as u32
            } else {
                pd.f.to_bits()
            };
            self.image[k * 4..k * 4 + 4].copy_from_slice(&bits.to_le_bytes());
        }
    }

    fn build_additive(&mut self, ctx: &OscCtx) {
        // The engine passes the oscillator's extra config; if it is missing, use the defaults
        // init_extra_config would have written.
        let mut data = [0.0f32; N_ADDITIVE_PARTIALS];
        for (h, d) in data.iter_mut().enumerate() {
            *d = if ctx.osc.extra_config.len() >= N_ADDITIVE_PARTIALS {
                ctx.osc.extra_config[h]
            } else {
                1.0 / (h + 1) as f32
            };
        }
        // obtain normalization factor for amp array. normally we'd multiply the array by
        // 1/sqrt(squared sum) but since we want the output to go -127..127, instead make it
        // 127/sqrt(squared sum). n.b. this will mean that the max amplitude of a single
        // harmonic is 1/2 of full scale.
        let mut norm = 0.0f32;
        for d in data.iter() {
            norm += d * d;
        }
        norm = 127.0 / norm.sqrt();
        // convert [-1, 1] floats into 8-bit ints
        let mut amps = [0i8; N_ADDITIVE_PARTIALS];
        for h in 0..N_ADDITIVE_PARTIALS {
            amps[h] = (data[h] * norm) as i8;
        }
        // s for sample
        for s in 0..256usize {
            let mut sample: i16 = 0;
            // h for harmonic
            for h in 0..N_ADDITIVE_PARTIALS {
                // sine table is unsigned where zero is 0x7F, correct for this
                let scaled =
                    ((ALIAS_SINETABLE[(s * (h + 1)) & 0xFF] as i32 - 0x7F) * amps[h] as i32) as i16;
                // above is fixed point 0.8*0.8->8.8 multiplication; so accumulate the top 8 bits
                sample = sample.wrapping_add(scaled >> 8);
            }
            // clamp sample
            sample = sample.clamp(-0x7F, 0x7F);
            // shift our zero-is-zero signed integer to a zero-is-7F unsigned
            self.dynamic_wavetable[s] = (sample + 0x7F) as u8;
        }
    }

    fn process_block_internal(
        &mut self,
        ctx: &OscCtx,
        wavetype: i32,
        pitch: f32,
        drift: f32,
        stereo: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        fmdepth_v: f32,
        crush_bits: f32,
    ) {
        let st = ctx.storage;
        let o = &ctx.osc;
        let do_bitcrush = crush_bits < 8.0;

        let mut ud = o.p(AO_UNISON_DETUNE).get_extended(o.f(AO_UNISON_DETUNE));
        let mut abs_off = 0.0f32;
        if o.p(AO_UNISON_DETUNE).absolute {
            abs_off = ud * 16.0;
            ud = 0.0;
        }

        if fm.is_some() {
            let fv = 16.0f32 * fmdepth_v * fmdepth_v * fmdepth_v;
            self.fmdepth.new_value(fv);
        }

        let mut src = TableSrc::None;
        match wavetype {
            SINE => src = TableSrc::Sine,
            MEM_ALIAS => src = TableSrc::SelfMem,
            MEM_OSCDATA => {
                self.build_oscdata_image(ctx);
                src = TableSrc::Image;
            }
            MEM_SCENEDATA => {
                self.build_scene_image(ctx);
                src = TableSrc::Image;
            }
            MEM_DAWEXTRA => {
                self.image = self.dawextra_override.unwrap_or(DEFAULT_DAWEXTRA_IMAGE);
                src = TableSrc::Image;
            }
            MEM_STEPSEQDATA => {
                self.image = self.stepseq_override.unwrap_or(DEFAULT_STEPSEQ_IMAGE);
                src = TableSrc::Image;
            }
            AUDIOBUFFER => {
                src = TableSrc::Dynamic;
                // make sure we definitely rebuild the dynamic wavetable next time after e.g.
                // switching to additive mode after using this mode.
                self.dynamic_wavetable_sleep = 0;
                for qs in 0..BLOCK_SIZE_OS {
                    // Surge's audio_in is oversampled (BLOCK_SIZE_OS); ours is at the base rate,
                    // so each input sample is held for two oversampled positions.
                    let l = st.audio_in[0][qs >> 1] as f64 * 0xFFFF_FFFFu32 as f64;
                    let r = st.audio_in[1][qs >> 1] as f64 * 0xFFFF_FFFFu32 as f64;
                    // C++ converts double -> uint32_t; for negative input that is the x86
                    // two's-complement wrap, which we reproduce through i64.
                    let llong = ((l as i64 as u32) >> 24) & 0xFF;
                    let rlong = ((r as i64 as u32) >> 24) & 0xFF;
                    self.dynamic_wavetable[4 * qs] = llong as u8;
                    self.dynamic_wavetable[4 * qs + 1] = rlong as u8;
                    self.dynamic_wavetable[4 * qs + 2] = llong as u8;
                    self.dynamic_wavetable[4 * qs + 3] = rlong as u8;
                }
            }
            ADDITIVE => {
                src = TableSrc::Dynamic;
                if self.dynamic_wavetable_sleep > 0 {
                    // skip if recently generated
                    self.dynamic_wavetable_sleep -= 1;
                } else {
                    self.build_additive(ctx);
                    // wait some blocks before generating again. TODO: define this better
                    self.dynamic_wavetable_sleep = 20;
                }
            }
            _ => {}
        }
        if (SINE_TX2..=SINE_TX8).contains(&wavetype) {
            src = TableSrc::Shaped((wavetype - SINE_TX2) as usize);
        }
        let wavetable_mode = src != TableSrc::None;

        const BIT_MASK: u32 = (1 << 8) - 1; // 0xFF 255
        let inv_bit_mask = (1.0 / BIT_MASK as f32 as f64) as f32; // 1/255

        let wrap = 1.0f32 + (limit01(o.f(AO_WRAP)) * 15.0);
        // float -> uint32_t of a negative (modulated) value is undefined in C++; like every
        // float -> unsigned conversion in this file we use the x86 (cvttss2si) result, which
        // wraps, so a negative mask clamps to 0xFF.
        let mask = (((BIT_MASK as f32 * o.f(AO_MASK)) as i64) as u32).clamp(0, BIT_MASK);
        let ramp_unmasked_after_threshold = o.p(AO_MASK).deform_type != 0;
        let threshold = (BIT_MASK as f32 * limit01(o.f(AO_THRESHOLD))) as u8;
        let two32: f64 = 4294967296.0;

        // when we're not using the bit crusher we want to avoid these expensive operations.
        let quant = if do_bitcrush {
            2.0f32.powf(crush_bits)
        } else {
            0.0
        };
        let dequant = if do_bitcrush { 1.0 / quant } else { 0.0 };

        // compute once for each unison voice here, then apply per sample
        let mut phase_increments = [0u32; MAX_UNISON];
        for u in 0..self.n_unison {
            let lfodrift = drift * self.drift_lfo[u].next(st);
            let x = pitch + lfodrift + ud * self.unison_offsets[u];
            let off = abs_off * self.unison_offsets[u];
            let dphase = (1.0f64).max(MIDI_0_FREQ * st.note_to_pitch(x) as f64 + off as f64)
                * st.dsamplerate_os_inv;
            phase_increments[u] = (dphase * two32) as u32;
        }

        for i in 0..BLOCK_SIZE_OS {
            // int64_t since I can span +/- two32 or beyond
            let mut fm_phase_shift: i64 = 0;
            if let Some(m) = fm {
                fm_phase_shift = ((self.fmdepth.v * m[i]) as f64 * two32) as i64;
            }

            let mut v_l = 0.0f32;
            let mut v_r = 0.0f32;
            for u in 0..self.n_unison {
                let mut ph = self.phase[u]; // default to this
                if wavetype == PULSE {
                    // but for pulse... fake hardsync. (float -> uint32_t overflow wraps on x86;
                    // that wrap is the intended "hardsync")
                    ph = ((self.phase[u] as f32 * wrap) as u64) as u32;
                }
                let upper = (ph >> 24) as u8; // upper 8 bits
                let masked = upper ^ mask as u8;
                let mut result = masked; // default to this

                if wavetype == RAMP {
                    // flip wave to make a triangle shape (n.b. has a DC offset)
                    if upper > threshold {
                        result = if ramp_unmasked_after_threshold {
                            (BIT_MASK - upper as u32) as u8
                        } else {
                            (BIT_MASK - masked as u32) as u8
                        };
                    }
                } else if wavetype == PULSE {
                    result = if masked > threshold {
                        BIT_MASK as u8
                    } else {
                        0x00
                    };
                } else if wavetype == NOISE {
                    result = self.urng8[u].step_to(upper, threshold | 8);
                    // OK so we want to wrap towards 255/0 so
                    let mut shapes = result as i32 - 0x7F;
                    shapes = ((shapes as f32 * wrap) as i32).clamp(-0x7F, 0x7F - 1);
                    result = (shapes + 0x7F) as u8;
                }

                if wavetype != NOISE && wavetype != PULSE {
                    // wraparound. scales the result by a float, then casts back down to a byte
                    result = ((result as f32 * wrap) as i32) as u8;
                }

                // default to this
                let mut out = (result as f32 - 0x7F as f32) * inv_bit_mask;

                // but for wavetable modes, index a table instead
                if wavetable_mode {
                    if result > threshold {
                        result = (result as i32 + 0x7F - threshold as i32) as u8;
                    }
                    let idx = (0xFF - result) as usize;
                    let tv = match src {
                        TableSrc::Sine => ALIAS_SINETABLE[idx],
                        TableSrc::Shaped(t) => SHAPED_SINETABLE[t][idx],
                        TableSrc::Dynamic => self.dynamic_wavetable[idx],
                        TableSrc::Image => self.image[idx],
                        TableSrc::SelfMem => self.self_mem_byte(idx),
                        TableSrc::None => 0,
                    };
                    out = (tv as f32 - 0x7F as f32) * inv_bit_mask;
                }

                if do_bitcrush {
                    out = dequant * ((out * quant) as i32) as f32;
                }

                v_l += out * self.mix_l[u];
                v_r += out * self.mix_r[u];

                // this order actually kinda matters in 32-bit especially
                if fm.is_some() {
                    self.phase[u] = self.phase[u].wrapping_add(fm_phase_shift as u32);
                }
                self.phase[u] = self.phase[u].wrapping_add(phase_increments[u]);
            }

            self.output[i] = v_l;
            self.output_r[i] = v_r;
            self.fmdepth.process();
        }

        if !stereo {
            for s in 0..BLOCK_SIZE_OS {
                self.output[s] = 0.5 * (self.output[s] + self.output_r[s]);
            }
        }
        if self.char_filt.do_filter {
            if stereo {
                self.char_filt
                    .process_block_stereo(&mut self.output, &mut self.output_r);
            } else {
                self.char_filt.process_block(&mut self.output);
            }
        }
    }
}

impl Oscillator for AliasOscillator {
    fn init(&mut self, ctx: &OscCtx, _pitch: f32, is_display: bool, nonzero_init_drift: bool) {
        let st = ctx.storage;
        self.n_unison = if is_display {
            1
        } else {
            limit_range_i(ctx.osc.static_i(AO_UNISON_VOICES), 1, MAX_UNISON as i32) as usize
        };
        let us = UnisonSetup::new(self.n_unison as i32);
        for u in 0..self.n_unison {
            self.unison_offsets[u] = us.detune(u as i32);
            let (l, r) = us.attenuated_pan_law(u as i32);
            self.mix_l[u] = l;
            self.mix_r[u] = r;
            // (C++: the ternary's type is float, so the random u32 goes through a float)
            self.phase[u] = if ctx.osc.retrigger() || is_display {
                0
            } else {
                st.rand_u32() as f32 as u32
            };
            self.drift_lfo[u].init(nonzero_init_drift, st);
            // Seed the RNGs in display mode
            if is_display {
                self.urng8[u].a = 73;
            }
        }
        self.char_filt.init(self.character, st);
    }

    fn process_block(
        &mut self,
        ctx: &OscCtx,
        pitch: f32,
        drift: f32,
        stereo: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        fm_depth: f32,
    ) {
        let crush_bits = limit_range(ctx.osc.f(AO_BIT_DEPTH), 1.0, 8.0);
        let wavetype = ctx.osc.static_i(AO_WAVE);
        if !(0..N_WAVES).contains(&wavetype) {
            // getting here is an error but for now just do nothing
            return;
        }
        self.process_block_internal(
            ctx, wavetype, pitch, drift, stereo, fm, fm_depth, crush_bits,
        );
    }

    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output
    }
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output_r
    }
}

impl OscillatorStatics for AliasOscillator {
    fn init_ctrltypes(params: &mut [Parameter], _scene: usize, _oscnum: usize) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        // (the C++ attaches the WaveRemapper menu ordering; see `wave_display_info`)
        p[AO_WAVE].set_type_with_label(Ct::alias_wave, "Shape");
        p[AO_WRAP].set_type_with_label(Ct::percent, "Wrap");
        p[AO_MASK].set_type_with_label(Ct::alias_mask, "Mask");
        // (the C++ attaches an "always 255" counted set so the slider steps in 1/255ths)
        p[AO_THRESHOLD].set_type_with_label(Ct::countedset_percent, "Threshold");
        p[AO_THRESHOLD].val_default.f = 0.5;
        p[AO_BIT_DEPTH].set_type_with_label(Ct::alias_bits, "Bitcrush");
        p[AO_UNISON_DETUNE].set_type_with_label(Ct::oscspread, "Unison Detune");
        p[AO_UNISON_VOICES].set_type_with_label(Ct::osccount, "Unison Voices");
    }

    fn init_default_values(params: &mut [Parameter]) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[AO_WAVE].val.i = 0;
        p[AO_WRAP].val.f = 0.0;
        p[AO_MASK].val.f = 0.0;
        p[AO_MASK].deform_type = 0;
        p[AO_THRESHOLD].val.f = 0.5;
        p[AO_BIT_DEPTH].val.f = 8.0;
        p[AO_UNISON_DETUNE].val.f = 0.2;
        p[AO_UNISON_VOICES].val.i = 1;
    }

    fn init_extra_config(extra: &mut [f32; 16]) -> usize {
        for (i, e) in extra.iter_mut().enumerate() {
            *e = 1.0 / (i + 1) as f32;
        }
        16
    }
}

/// Recompute the TX shaped tables from the Sine oscillator shapes exactly as the C++ init does
/// (used by the tests to check [`SHAPED_SINETABLE`]).
pub fn compute_shaped_sinetable() -> [[u8; 256]; 7] {
    let mut t = [[0u8; 256]; 7];
    let d_phase = (2.0 * PI_F64 / (256 - 1) as f64) as f32;
    for (i, row) in t.iter_mut().enumerate() {
        for (k, v) in row.iter_mut().enumerate() {
            let c = (k as f32 * d_phase).cos();
            let s = (k as f32 * d_phase).sin();
            // Editorial decision: Rather than add a slew of shapes to alias, retain the pre-xt
            // 1.4 shapes for the 'spiky' waveforms which will sound better here anyway.
            let wf = if i % 2 == 0 {
                (i / 2 + 28) as i32
            } else {
                (i + 1) as i32
            };
            let r = sine::value_from_sin_and_cos(s, c, wf);
            let r01 = (r as f64 + 1.0) * 0.5;
            *v = (r01 * 0xFF as f64) as u8;
        }
    }
    t
}
