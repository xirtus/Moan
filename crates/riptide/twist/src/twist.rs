// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `src/common/dsp/oscillators/TwistOscillator.{h,cpp}` (Copyright 2018-2026
//! the Surge Synth Team and various authors), GPL-3.0-or-later.
//!
//! The "Twist" oscillator: a macro oscillator with 16 synthesis engines (the Plaits DSP port
//! in [`crate::plaits`]), run at its native 48 kHz in sub-blocks and resampled to the
//! oscillator rate with a Lanczos resampler. The main output is mixed with the engine's aux
//! output (or panned against it when the aux-mix parameter's range is extended).
//!
//! Differences from the C++ (all non-functional unless noted):
//! - Surge borrows the plaits voice, its 16 kB scratch RAM and the two resamplers from a
//!   storage memory pool; here they live inline in the oscillator (no heap allocation).
//! - The patch "Character" is not reachable from `OscCtx`/`Storage`; it is the public
//!   [`TwistOscillator::character`] field (default 1 = no filter), read at `init`.
//! - Tuning is 12-TET in core, so `tuningAwarePitch` is `max(pitch, -24)`.
//! - `DriftLFO` draws from the engine RNG (core convention) instead of C `rand()`.
use crate::local_bb::lanczos::LanczosResampler;
use crate::plaits::voice::{Frame, Modulations, Patch, Voice};
use symp_riptide_core::bb::lag::SurgeLag;
use symp_riptide_core::bb::oscillator_drift_unison_character::{CharacterFilter, DriftLFO};
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator, OscillatorStatics};
use symp_riptide_core::params::{sid, Parameter};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// `TwistOscillator::twist_params`.
pub const TWIST_ENGINE: usize = 0;
pub const TWIST_HARMONICS: usize = 1;
pub const TWIST_TIMBRE: usize = 2;
pub const TWIST_MORPH: usize = 3;
pub const TWIST_AUX_MIX: usize = 4;
pub const TWIST_LPG_RESPONSE: usize = 5;
pub const TWIST_LPG_DECAY: usize = 6;
pub const N_TWIST_PARAMS: usize = 7;

pub const N_TWIST_ENGINES: usize = 16;

/// The internal block size of the synthesis engines.
const MAX_SUBBLOCK: usize = 12;

/// `twist_engine_name(i)`: engines named by what they do.
pub fn engine_name(i: i32) -> &'static str {
    match i {
        0 => "Waveforms",
        1 => "Waveshaper",
        2 => "2-Operator FM",
        3 => "Formant/PD",
        4 => "Harmonic",
        5 => "Wavetable",
        6 => "Chords",
        7 => "Vowels/Speech",
        8 => "Granular Cloud",
        9 => "Filtered Noise",
        10 => "Particle Noise",
        11 => "Inharmonic String",
        12 => "Modal Resonator",
        13 => "Analog Kick",
        14 => "Analog Snare",
        15 => "Analog Hi-Hat",
        _ => "Error",
    }
}

/// `EngineDynamicName::engineLabels`: per engine, the names of Harmonics, Timbre, Morph and
/// the aux output.
const ENGINE_LABELS: [[&str; 4]; N_TWIST_ENGINES] = [
    ["Detune", "Square Shape", "Saw Shape", "Sync"],
    ["Waveshaper", "Fold", "Asymmetry", "Variation"],
    ["Ratio", "Amount", "Feedback", "Sub"],
    ["Ratio/Type", "Formant", "Shape", "PD"],
    ["Bump", "Peak", "Shape", "Organ"],
    ["Bank", "Morph X", "Morph Y", "Lo-Fi"],
    ["Type", "Inversion", "Shape", "Root"],
    ["Speak", "Species", "Segment", "Raw"],
    ["Pitch Random", "Grain Density", "Grain Duration", "Sine"],
    ["Type", "Clock Frequency", "Resonance", "Dual Peak"],
    ["Freq Random", "Density", "Filter Type", "Raw"],
    ["Inharmonicity", "Brightness", "Decay Time", "Exciter"],
    ["Material", "Brightness", "Decay Time", "Exciter"],
    ["Sharpness", "Brightness", "Decay Time", "Variation"],
    ["Tone<>Noise", "Model", "Decay Time", "Variation"],
    ["Tone<>Noise", "Low Cut", "Decay Time", "Variation"],
];

/// `EngineDynamicBipolar::engineBipolars` (Harmonics, Timbre, Morph, Aux).
const ENGINE_BIPOLARS: [[bool; 4]; N_TWIST_ENGINES] = [
    [true, true, true, true],    // Waveforms
    [true, false, false, true],  // Waveshaper
    [false, false, true, true],  // 2-Operator FM
    [false, false, false, true], // Formant/PD
    [false, false, false, true], // Harmonic
    [true, false, false, true],  // Wavetable
    [false, true, true, true],   // Chords
    [false, true, false, true],  // Vowels/Speech
    [false, false, false, true], // Granular Cloud
    [false, false, false, true], // Filtered Noise
    [false, false, true, true],  // Particle Noise
    [false, false, false, true], // Inharmonic String
    [false, false, false, true], // Modal Resonator
    [false, false, false, true], // Analog Kick
    [true, false, false, true],  // Analog Snare
    [true, false, false, true],  // Analog Hi-Hat
];

/// A dynamic parameter label: a base name plus the aux-mix decoration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynamicLabel {
    /// Use the name as is.
    Plain(&'static str),
    /// `"Main<>{name} Pan"` (aux mix with extended range).
    Pan(&'static str),
    /// `"{name} Mix"` (aux mix).
    Mix(&'static str),
}

impl DynamicLabel {
    /// Write the label into `buf`, returning the used part (no allocation).
    pub fn write<'a>(&self, buf: &'a mut [u8; 64]) -> &'a str {
        let (pre, name, post) = match *self {
            DynamicLabel::Plain(n) => ("", n, ""),
            DynamicLabel::Pan(n) => ("Main<>", n, " Pan"),
            DynamicLabel::Mix(n) => ("", n, " Mix"),
        };
        let mut len = 0;
        for s in [pre, name, post] {
            let b = s.as_bytes();
            let n = b.len().min(buf.len() - len);
            buf[len..len + n].copy_from_slice(&b[..n]);
            len += n;
        }
        core::str::from_utf8(&buf[..len]).unwrap_or("")
    }
}

/// `EngineDynamicName::getName`: the label of osc param `param` (1..=4: Harmonics, Timbre,
/// Morph, Aux Mix) for `engine`. `None` for other params (they keep their static label) or
/// an out-of-range engine (the C++ shows "ERROR").
pub fn dynamic_label(engine: i32, param: usize, aux_extend_range: bool) -> Option<DynamicLabel> {
    if !(0..N_TWIST_ENGINES as i32).contains(&engine)
        || !(TWIST_HARMONICS..=TWIST_AUX_MIX).contains(&param)
    {
        return None;
    }
    let lab = ENGINE_LABELS[engine as usize][param - 1];
    Some(if param == TWIST_AUX_MIX {
        if aux_extend_range {
            DynamicLabel::Pan(lab)
        } else {
            DynamicLabel::Mix(lab)
        }
    } else {
        DynamicLabel::Plain(lab)
    })
}

/// `EngineDynamicBipolar::getValue`: whether osc param `param` (1..=4) displays bipolar.
pub fn dynamic_bipolar(engine: i32, param: usize, aux_extend_range: bool) -> bool {
    if !(0..N_TWIST_ENGINES as i32).contains(&engine)
        || !(TWIST_HARMONICS..=TWIST_AUX_MIX).contains(&param)
    {
        return false;
    }
    if param == TWIST_AUX_MIX {
        return aux_extend_range;
    }
    ENGINE_BIPOLARS[engine as usize][param - 1]
}

/// Chord names shown by the Chords engine's Harmonics control.
const CHORD_NAMES: [&str; 11] = [
    "oct", "5", "sus4", "m", "m7", "m9", "m11", "6/9", "M9", "M7", "M",
];

/// `EngineDisplayFormatter::formatAltValue` (Harmonics): with the Chords engine, the chord name
/// for bipolar `value` in [-1, 1]; `None` for other engines.
pub fn format_alt_value(engine: i32, value: f32) -> Option<&'static str> {
    if engine != 6 {
        return None;
    }
    let univalue = (value + 1.0) * 0.5;
    let which = (univalue * CHORD_NAMES.len() as f32).floor() as i32;
    Some(CHORD_NAMES[which.clamp(0, CHORD_NAMES.len() as i32 - 1) as usize])
}

/// `EngineDynamicDeact::getValue`: LPG Decay is deactivated when LPG Response is.
/// `osc_params` is the oscillator's 12-param block.
pub fn lpg_decay_deactivated(osc_params: &[Parameter]) -> bool {
    osc_params[sid::OSC_P0 + TWIST_LPG_RESPONSE].deactivated
}

/// The patch-loader fix Surge applies to Twist oscillators in patches saved at streaming
/// revision <= 27 (`SurgePatch::load_xml`, GitHub issue #8049: the engines used to run
/// 4.61 cents flat). `osc_params` is the oscillator's 12-param block. This is *not* part of
/// `handleStreamingMismatches` upstream (TwistOscillator has no override); call it once from
/// the patch loader, after the type is known.
pub fn apply_revision_27_pitch_fix(osc_params: &mut [Parameter], streaming_revision: i32) {
    if streaming_revision > 27 {
        return;
    }
    let p = &mut osc_params[sid::OSC_PITCH];
    if p.absolute {
        if p.extend_range {
            p.val.f *= 1.000_222_222_222_222_221_66_f32;
        } else {
            p.val.f *= 1.002_666_666_666_666_66_f32;
        }
    } else if p.extend_range {
        p.val.f += 0.003_842_066_666_666_666_6_f32;
    } else {
        p.val.f += 0.046_104_8_f32;
    }
}

/// Surge's Twist oscillator.
pub struct TwistOscillator {
    pub output: [f32; BLOCK_SIZE_OS],
    pub output_r: [f32; BLOCK_SIZE_OS],

    voice: Voice,
    patch: Patch,
    modulations: Modulations,
    /// 48 kHz engine output -> oscillator rate.
    lanc_res: LanczosResampler<BLOCK_SIZE>,
    /// Oscillator-rate FM input -> 48 kHz.
    fm_down_sampler: LanczosResampler<BLOCK_SIZE>,
    /// The C++ builds the resamplers on the first `init` only (later inits keep their state).
    state_ready: bool,

    fmlagbuffer: [f32; BLOCK_SIZE_OS << 1],
    fmwp: usize,
    fmrp: usize,

    /// The LPG in Surge 1.1 runs the engines in 1-sample sub-blocks; `true` uses the correct
    /// 12-sample block (the VCV Rack option). Default false (legacy).
    pub use_correct_lpg_block_size: bool,
    keep_phase_on_init: bool,

    harm: SurgeLag<f32, true>,
    timb: SurgeLag<f32, true>,
    morph: SurgeLag<f32, true>,
    lpgcol: SurgeLag<f32, true>,
    lpgdec: SurgeLag<f32, true>,
    auxmix: SurgeLag<f32, true>,

    drift_lfo: DriftLFO,
    char_filt: CharacterFilter<f32>,
    /// Patch "Character" (Surge `storage->getPatch().character`), read at `init`.
    /// 0 = warm, 1 = neutral (default), 2 = bright.
    pub character: i32,
    gate: bool,
}

impl TwistOscillator {
    pub fn new(storage: &Storage) -> Self {
        let os = storage.dsamplerate_os as f32;
        TwistOscillator {
            output: [0.0; BLOCK_SIZE_OS],
            output_r: [0.0; BLOCK_SIZE_OS],
            voice: Voice::default(),
            patch: Patch::default(),
            modulations: Modulations::default(),
            lanc_res: LanczosResampler::new(48000.0, os),
            fm_down_sampler: LanczosResampler::new(os, 48000.0),
            state_ready: false,
            fmlagbuffer: [0.0; BLOCK_SIZE_OS << 1],
            fmwp: 0,
            fmrp: 0,
            use_correct_lpg_block_size: false,
            keep_phase_on_init: false,
            harm: SurgeLag::new(),
            timb: SurgeLag::new(),
            morph: SurgeLag::new(),
            lpgcol: SurgeLag::new(),
            lpgdec: SurgeLag::new(),
            auxmix: SurgeLag::new(),
            drift_lfo: DriftLFO::new(),
            char_filt: CharacterFilter::new(),
            character: 1,
            gate: true,
        }
    }

    /// Index of the engine the voice rendered last (-1 before the first render).
    pub fn active_engine(&self) -> i32 {
        self.voice.active_engine()
    }

    #[inline]
    fn tuning_aware_pitch(pitch: f32) -> f32 {
        pitch.max(-24.0)
    }

    #[inline]
    fn pitch_to_dphase(storage: &Storage, x: f32) -> f64 {
        MIDI_0_FREQ * storage.note_to_pitch(x) as f64 * storage.dsamplerate_os_inv
    }

    #[inline]
    fn fvbp(ctx: &OscCtx, i: usize) -> f32 {
        ((ctx.osc.f(i) + 1.0) * 0.5).clamp(0.0, 1.0)
    }

    /// `process_block_internal<FM, throwaway>`.
    fn process_block_internal(
        &mut self,
        ctx: &OscCtx,
        pitch: f32,
        drift: f32,
        stereo: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        fm_depth: f32,
        throwaway: Option<usize>,
    ) {
        let osc = &ctx.osc;
        let pitch = Self::tuning_aware_pitch(pitch);
        let driftv = self.drift_lfo.next(&ctx.storage.rng);
        self.patch.note = pitch + drift * driftv;
        self.patch.engine = osc.static_i(TWIST_ENGINE);

        self.harm
            .new_value(limit_range(Self::fvbp(ctx, TWIST_HARMONICS), -1.0, 1.0));
        self.timb
            .new_value(limit_range(Self::fvbp(ctx, TWIST_TIMBRE), -1.0, 1.0));
        self.morph
            .new_value(limit_range(Self::fvbp(ctx, TWIST_MORPH), -1.0, 1.0));
        self.lpgcol
            .new_value(limit_range(osc.f(TWIST_LPG_RESPONSE), 0.0, 1.0));
        self.lpgdec
            .new_value(limit_range(osc.f(TWIST_LPG_DECAY), 0.0, 1.0));
        self.auxmix
            .new_value(limit_range(Self::fvbp(ctx, TWIST_AUX_MIX), -1.0, 1.0));

        let lpg_is_on = !osc.p(TWIST_LPG_RESPONSE).deactivated;

        // The LPG in Surge 1.1 is wrong because it doesn't use the correct block size; this
        // retains legacy behaviour unless `use_correct_lpg_block_size` is set (#6760).
        let mut subblock = if lpg_is_on || fm.is_some() { 1 } else { 4 };
        if lpg_is_on && self.use_correct_lpg_block_size {
            subblock = MAX_SUBBLOCK;
        }

        let mut norm_fm_depth = 0.0f32;
        if let Some(master_osc) = fm {
            let mut dsmaster = [[0.0f32; BLOCK_SIZE_OS << 2]; 2];
            for &m in master_osc.iter() {
                self.fm_down_sampler.push(m, 0.0);
            }
            const BL: f32 = -143.5;
            const BHI: f32 = 71.7;
            let oos = 1.0 / (BHI - BL);
            let adb = limit_range(amp_to_db(fm_depth), BL, BHI);
            let nfm = (adb - BL) * oos;
            norm_fm_depth = limit_range(nfm, 0.0, 1.0);
            let [ds0, ds1] = &mut dsmaster;
            let output_frames_gen =
                self.fm_down_sampler
                    .populate_next(ds0, ds1, BLOCK_SIZE_OS << 2);
            for &v in ds0[..output_frames_gen].iter() {
                self.fmlagbuffer[self.fmwp] = v;
                self.fmwp = (self.fmwp + 1) & ((BLOCK_SIZE_OS << 1) - 1);
            }
        }

        let required_blocks = throwaway.unwrap_or(BLOCK_SIZE_OS);
        let mut total_generated = required_blocks as i64
            - self
                .lanc_res
                .inputs_required_to_generate_outputs(required_blocks) as i64;

        if lpg_is_on {
            self.modulations.trigger = if self.gate { 1.0 } else { 0.0 };
            self.modulations.trigger_patched = true;
        }

        while total_generated < required_blocks as i64 {
            let mut poutput = [Frame::default(); MAX_SUBBLOCK];
            self.patch.harmonics = self.harm.v;
            self.patch.timbre = self.timb.v;
            self.patch.morph = self.morph.v;
            self.patch.decay = self.lpgdec.v;
            self.patch.lpg_colour = self.lpgcol.v;

            self.harm.process();
            self.timb.process();
            self.morph.process();
            self.lpgdec.process();
            self.lpgcol.process();

            if fm.is_some() {
                self.modulations.frequency_patched = true;
                self.modulations.frequency = 137.0 * self.fmlagbuffer[self.fmrp]; // this is in 'notes'
                self.fmrp = (self.fmrp + 1) & ((BLOCK_SIZE_OS << 1) - 1);
                self.patch.frequency_modulation_amount = norm_fm_depth;
            } else {
                self.modulations.frequency_patched = false;
                self.patch.frequency_modulation_amount = 0.0;
            }

            self.voice
                .render(&self.patch, &self.modulations, &mut poutput[..subblock]);
            for f in poutput[..subblock].iter() {
                self.lanc_res
                    .push(f.out as f32 / 32768.0, f.aux as f32 / 32768.0);
            }
            total_generated = required_blocks as i64
                - self
                    .lanc_res
                    .inputs_required_to_generate_outputs(required_blocks) as i64;
        }

        if throwaway.is_some() {
            self.lanc_res.advance_read_pointer(required_blocks);
        } else {
            let mut t_l = [0.0f32; BLOCK_SIZE_OS];
            let mut t_r = [0.0f32; BLOCK_SIZE_OS];
            self.lanc_res
                .populate_next_block_size_os(&mut t_l, &mut t_r);
            let pan = osc.p(TWIST_AUX_MIX).extend_range;
            for i in 0..BLOCK_SIZE_OS {
                let a = self.auxmix.v;
                if pan {
                    self.output[i] = a * t_l[i] + (1.0 - a) * t_r[i];
                    self.output_r[i] = a * t_r[i] + (1.0 - a) * t_l[i];
                } else {
                    self.output[i] = a * t_r[i] + (1.0 - a) * t_l[i];
                    self.output_r[i] = self.output[i];
                }
                self.auxmix.process();
            }
        }

        self.lanc_res.renormalize_phases();

        if throwaway.is_none() && self.char_filt.do_filter {
            if stereo {
                self.char_filt
                    .process_block_stereo(&mut self.output, &mut self.output_r);
            } else {
                self.char_filt.process_block(&mut self.output);
            }
        }
    }
}

impl Oscillator for TwistOscillator {
    fn init(&mut self, ctx: &OscCtx, pitch: f32, is_display: bool, nonzero_init_drift: bool) {
        let storage = ctx.storage;
        if !self.state_ready {
            self.state_ready = true;
            let os = storage.dsamplerate_os as f32;
            self.lanc_res.reset(48000.0, os);
            // FM downsampling with a linear interpolator is absolutely fine
            self.fm_down_sampler.reset(os, 48000.0);
        }
        self.voice.init();
        self.char_filt.init(self.character, storage.dsamplerate_inv);

        let tpitch = Self::tuning_aware_pitch(pitch);

        self.patch = Patch::default();
        self.modulations = Modulations::default();

        self.drift_lfo.init(nonzero_init_drift, &storage.rng);

        // Lets run forward a cycle
        let mut cycle_in_samples = (1.0 / Self::pitch_to_dphase(storage, tpitch)).max(1.0);
        while cycle_in_samples < 10.0 {
            cycle_in_samples *= 2.0;
        }
        if !(ctx.osc.retrigger() || is_display || self.keep_phase_on_init) {
            cycle_in_samples *= 1.0 + storage.rand_01() as f64;
        }

        self.fmlagbuffer = [0.0; BLOCK_SIZE_OS << 1];
        self.fmrp = 0;
        self.fmwp = (BLOCK_SIZE_OS as f64 * 48000.0 * storage.dsamplerate_os_inv) as usize;

        let throwaway = cycle_in_samples.ceil() as i32;
        self.process_block_internal(
            ctx,
            pitch,
            0.0,
            false,
            None,
            0.0,
            Some(throwaway.max(0) as usize),
        );
    }

    fn retrigger(&mut self, ctx: &OscCtx, pitch: f32, nonzero_init_drift: bool, reset_phase: bool) {
        // Without the LPG there is no per-note attack to re-excite, so a voice which is
        // keeping its phase has nothing to do here
        if !reset_phase && ctx.osc.p(TWIST_LPG_RESPONSE).deactivated {
            return;
        }
        self.keep_phase_on_init = !reset_phase;
        self.init(ctx, pitch, false, nonzero_init_drift);
        self.keep_phase_on_init = false;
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
        self.process_block_internal(ctx, pitch, drift, stereo, fm, fm_depth, None);
    }

    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output
    }

    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output_r
    }

    fn set_gate(&mut self, gate: bool) {
        self.gate = gate;
    }
}

impl OscillatorStatics for TwistOscillator {
    fn init_ctrltypes(params: &mut [Parameter], _scene: usize, _oscnum: usize) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_TWIST_PARAMS];
        p[TWIST_ENGINE].set_type_with_label(Ct::twist_engine, "Engine");
        // Harmonics/Timbre/Morph/Aux Mix get per-engine names and bipolarity at display time:
        // see `dynamic_label`, `dynamic_bipolar` and `format_alt_value`.
        p[TWIST_HARMONICS].set_type_with_label(
            Ct::percent_bipolar_w_dynamic_unipolar_formatting,
            "Harmonics",
        );
        p[TWIST_TIMBRE]
            .set_type_with_label(Ct::percent_bipolar_w_dynamic_unipolar_formatting, "Timbre");
        p[TWIST_MORPH]
            .set_type_with_label(Ct::percent_bipolar_w_dynamic_unipolar_formatting, "Morph");
        p[TWIST_AUX_MIX].set_type_with_label(Ct::twist_aux_mix, "Aux Mix");
        p[TWIST_LPG_RESPONSE].set_type_with_label(Ct::percent_deactivatable, "LPG Response");
        // LPG Decay's deactivation follows LPG Response: see `lpg_decay_deactivated`.
        p[TWIST_LPG_DECAY].set_type_with_label(Ct::percent, "LPG Decay");
    }

    fn init_default_values(params: &mut [Parameter]) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_TWIST_PARAMS];
        p[TWIST_ENGINE].val.i = 0;
        p[TWIST_HARMONICS].val.f = 0.0;
        p[TWIST_TIMBRE].val.f = 0.0;
        p[TWIST_MORPH].val.f = 0.0;
        p[TWIST_AUX_MIX].val.f = -1.0;
        p[TWIST_AUX_MIX].extend_range = false;
        p[TWIST_LPG_RESPONSE].val.f = 0.0;
        p[TWIST_LPG_RESPONSE].deactivated = true;
        p[TWIST_LPG_DECAY].val.f = 0.0;
    }
}
