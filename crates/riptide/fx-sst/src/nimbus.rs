// SPDX-License-Identifier: GPL-3.0-or-later
//! Nimbus. Port of sst-effects `Nimbus.h` / `NimbusImpl.h` (Copyright 2018-2026 the Surge Synth
//! Team, GPL-3.0-or-later) as wired by Surge's `NimbusEffect.cpp/.h`, around the native Clouds
//! port in [`crate::clouds`] (Copyright 2014 Emilie Gillet, MIT).
//!
//! The host block is resampled to 32 kHz with the Lanczos resampler, fed to the Clouds
//! `GranularProcessor` in 8-frame chunks of 16-bit frames (leftover frames wait as "stubs"),
//! and resampled back into a ring buffer that starts being read once enough output exists.
//!
//! Parameter groups:
//! - Configuration (1): `mode`, `quality`
//! - Grain (7): `position`, `size`, `pitch`, `density`, `texture`, `spread`
//! - Playback (21): `freeze`, `feedback`
//! - Output (27): `reverb`, `mix`
//!
//! Dynamic behaviour Surge attaches to the parameters (the host should evaluate these):
//! [`dynamic_name`] for `size` / `density` / `texture`, [`dynamic_bipolar`] for the same three,
//! and [`spread_dynamically_deactivated`]. No streaming fix-ups (streaming version 1).
use crate::clouds::granular_processor::{GranularProcessor, PlaybackMode};
use crate::clouds::parameters::ShortFrame;
use crate::local_bb::lanczos::LanczosResampler;
use crate::local_bb::lipol::LipolSse;
use crate::local_bb::ops::Block;
use crate::local_bb::params::*;
use symp_riptide_core::consts::{BLOCK_SIZE, N_FX_PARAMS};
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Surge `group_label` / `group_label_ypos`.
pub const GROUP_LABELS: [(&str, i32); 4] = [
    ("Configuration", 1),
    ("Grain", 7),
    ("Playback", 21),
    ("Output", 27),
];

pub const NMB_MODE: usize = 0;
pub const NMB_QUALITY: usize = 1;
pub const NMB_POSITION: usize = 2;
pub const NMB_SIZE: usize = 3;
pub const NMB_PITCH: usize = 4;
pub const NMB_DENSITY: usize = 5;
pub const NMB_TEXTURE: usize = 6;
pub const NMB_SPREAD: usize = 7;
pub const NMB_FREEZE: usize = 8;
pub const NMB_FEEDBACK: usize = 9;
pub const NMB_REVERB: usize = 10;
pub const NMB_MIX: usize = 11;
const NUM_PARAMS: usize = 12;

pub const PMD: [Pmd; NUM_PARAMS] = [
    Pmd::int("Mode", 0.0, 3.0, 0.0),
    Pmd::int("Quality", 0.0, 3.0, 0.0),
    Pmd::float("Position", 0.0, 1.0, 0.0),
    Pmd::float("Size", -1.0, 1.0, 0.0),
    Pmd::float("Pitch", -48.0, 48.0, 0.0),
    Pmd::float("Density", -1.0, 1.0, 0.0),
    Pmd::float("Texture", -1.0, 1.0, 0.0),
    Pmd::float("Spread", 0.0, 1.0, 0.0),
    Pmd::float("Freeze", 0.0, 1.0, 0.0),
    Pmd::float("Feedback", 0.0, 1.0, 0.0),
    Pmd::float("Reverb", 0.0, 1.0, 0.0),
    Pmd::float("Mix", 0.0, 1.0, 0.5),
];

/// Mode names (`ct_nimbusmode`, Clouds build).
pub const MODE_NAMES: [&str; 4] = [
    "Granularizer",
    "Pitch Shifter",
    "Looping Delay",
    "Spectral Madness",
];
/// Quality names (`ct_nimbusquality`).
pub const QUALITY_NAMES: [&str; 4] = [
    "32k 16-bit Stereo",
    "32k 16-bit Mono",
    "16k 8-bit Stereo",
    "16k 8-bit Mono",
];

/// Surge's `DynTexDynamicNameBip::getName` for `size`, `density` and `texture` (other slots,
/// and modes outside 0..=3 where upstream returns a stale string, give `None`).
pub fn dynamic_name(p: &[Parameter; N_FX_PARAMS], idx: usize) -> Option<&'static str> {
    match (p[NMB_MODE].val.i, idx) {
        (0, NMB_DENSITY) => Some("Density"),
        (0, NMB_TEXTURE) => Some("Texture"),
        (0, NMB_SIZE) => Some("Size"),
        (1 | 2, NMB_DENSITY) => Some("Diffusion"),
        (1 | 2, NMB_TEXTURE) => Some("Filter"),
        (1 | 2, NMB_SIZE) => Some("Size"),
        (3, NMB_DENSITY) => Some("Smear"),
        (3, NMB_TEXTURE) => Some("Texture"),
        (3, NMB_SIZE) => Some("Warp"),
        _ => None,
    }
}

/// Surge's `DynTexDynamicNameBip::getValue`: whether the slot displays as bipolar.
pub fn dynamic_bipolar(p: &[Parameter; N_FX_PARAMS], idx: usize) -> bool {
    match p[NMB_MODE].val.i {
        0 => idx == NMB_DENSITY,
        1 | 2 => idx == NMB_TEXTURE,
        3 => idx != NMB_SIZE,
        _ => false,
    }
}

/// Surge's `SpreadDeactivator`: `spread` only applies in Granularizer mode.
pub fn spread_dynamically_deactivated(p: &[Parameter; N_FX_PARAMS]) -> bool {
    p[NMB_MODE].val.i != 0
}

const PROCESSOR_SR: f32 = 32000.0;
const PROCESSOR_SR_INV: f32 = 1.0 / 32000.0;
const RAW_OUT_SZ: usize = BLOCK_SIZE << 6;
const NIMBUSPROCESS_BLOCKSIZE: usize = 8;
const MEM_LEN: usize = 118784;
const CCM_LEN: usize = 65536 - 128;
const TMP: usize = BLOCK_SIZE << 3;

pub struct NimbusEffect {
    processor: GranularProcessor,
    mix: LipolSse<BLOCK_SIZE, false>,
    surge_sr_to_euro_sr: LanczosResampler,
    euro_sr_to_surge_sr: LanczosResampler,
    resampled_output: [[f32; RAW_OUT_SZ]; 2],
    resamp_read_ptr: usize,
    resamp_write_ptr: usize,
    stub_input: [[f32; NIMBUSPROCESS_BLOCKSIZE]; 2],
    num_stubs: usize,
    created: i32,
    built_buffer: bool,
    /// Rack-only external trigger (`setNimbusTrigger`); Surge never sets it.
    pub nimbus_trigger: bool,
    samplerate: f32,
    ringout: i32,
}

impl NimbusEffect {
    pub fn new(s: &Storage) -> Self {
        let sr = s.samplerate as f64 as f32;
        let mut e = NimbusEffect {
            processor: GranularProcessor::new(MEM_LEN, CCM_LEN),
            mix: LipolSse::new(),
            surge_sr_to_euro_sr: LanczosResampler::new(sr, PROCESSOR_SR),
            euro_sr_to_surge_sr: LanczosResampler::new(PROCESSOR_SR, sr),
            resampled_output: [[0.0; RAW_OUT_SZ]; 2],
            resamp_read_ptr: 0,
            resamp_write_ptr: 1,
            stub_input: [[0.0; NIMBUSPROCESS_BLOCKSIZE]; 2],
            num_stubs: 0,
            created: 0,
            built_buffer: false,
            nimbus_trigger: false,
            samplerate: sr,
            ringout: 10000000,
        };
        e.mix.set_blocksize(BLOCK_SIZE);
        // NimbusEffect's constructor calls sampleRateReset(), i.e. initialize().
        e.initialize();
        e
    }

    fn initialize(&mut self) {
        self.mix.set_target(1.0);
        self.mix.instantize();
        self.surge_sr_to_euro_sr
            .reset(self.samplerate, PROCESSOR_SR);
        self.euro_sr_to_surge_sr
            .reset(PROCESSOR_SR, self.samplerate);
        self.resampled_output = [[0.0; RAW_OUT_SZ]; 2];
        self.created = 0;
        self.built_buffer = false;
        self.resamp_read_ptr = 0;
        // why 1? well while we are stalling we want to output 0 so write 1 ahead
        self.resamp_write_ptr = 1;
    }

    /// Upstream `silentSamplesLength` (not part of the engine's `Effect` trait).
    pub fn silent_samples_length(s: &Storage) -> usize {
        (s.samplerate as f64 * 5.0) as usize
    }

    fn process_block(&mut self, v: &Vals, data_l: &mut Block, data_r: &mut Block) {
        let mut resample_this = [[0.0f32; TMP]; 2];
        let mut resample_into = [[0.0f32; TMP]; 2];

        for i in 0..BLOCK_SIZE {
            self.surge_sr_to_euro_sr.push(data_l[i], data_r[i]);
        }
        let [ri0, ri1] = &mut resample_into;
        let output_frames_gen = self.surge_sr_to_euro_sr.populate_next(ri0, ri1, TMP);

        if output_frames_gen != 0 {
            let mut input = [ShortFrame::default(); TMP];
            let mut output = [ShortFrame::default(); TMP];
            let mut frames_to_go = output_frames_gen as i32;
            let mut outpos = 0usize;

            let mode_int = v.i(NMB_MODE).clamp(0, 3);
            self.processor
                .set_playback_mode(PlaybackMode::from_index(mode_int));
            self.processor.set_quality(v.i(NMB_QUALITY));

            let mut consume_ptr = 0usize;
            let to_short = |x: f32| (x.clamp(-1.0, 1.0) * 32767.0) as i16;

            while frames_to_go + self.num_stubs as i32 >= NIMBUSPROCESS_BLOCKSIZE as i32 {
                let mut sp = 0usize;
                while self.num_stubs > 0 {
                    input[sp] = ShortFrame {
                        l: to_short(self.stub_input[0][sp]),
                        r: to_short(self.stub_input[1][sp]),
                    };
                    sp += 1;
                    self.num_stubs -= 1;
                }
                for i in sp..NIMBUSPROCESS_BLOCKSIZE {
                    input[i] = ShortFrame {
                        l: to_short(resample_into[0][consume_ptr]),
                        r: to_short(resample_into[1][consume_ptr]),
                    };
                    consume_ptr += 1;
                }

                let input_sz = NIMBUSPROCESS_BLOCKSIZE;
                let den_val = (v.f(NMB_DENSITY) + 1.0) * 0.5;
                let tex_val = (v.f(NMB_TEXTURE) + 1.0) * 0.5;
                let parm = self.processor.mutable_parameters();
                parm.position = v.f(NMB_POSITION).clamp(0.0, 1.0);
                parm.size = v.f(NMB_SIZE).clamp(0.0, 1.0);
                parm.density = den_val.clamp(0.0, 1.0);
                parm.texture = tex_val.clamp(0.0, 1.0);
                parm.pitch = v.f(NMB_PITCH).clamp(-48.0, 48.0);
                parm.stereo_spread = v.f(NMB_SPREAD).clamp(0.0, 1.0);
                parm.feedback = v.f(NMB_FEEDBACK).clamp(0.0, 1.0);
                parm.freeze = v.f(NMB_FREEZE) > 0.5;
                parm.reverb = v.f(NMB_REVERB).clamp(0.0, 1.0);
                // Supercell (and maybe original) has a bug with an interpolation
                // read off end of mix line at exactly 1.0
                parm.dry_wet = 0.99999;
                parm.trigger = self.nimbus_trigger;
                parm.gate = parm.freeze; // This is the CV for the freeze button

                self.processor.prepare();
                self.processor
                    .process(&input[..input_sz], &mut output[..input_sz]);

                for i in 0..input_sz {
                    resample_this[0][outpos + i] = output[i].l as f32 / 32767.0;
                    resample_this[1][outpos + i] = output[i].r as f32 / 32767.0;
                }
                outpos += input_sz;
                frames_to_go -= (NIMBUSPROCESS_BLOCKSIZE - sp) as i32;
            }

            if frames_to_go > 0 {
                let start_sub = self.num_stubs;
                let add_stub = frames_to_go as usize;
                self.num_stubs += add_stub;
                for i in 0..add_stub {
                    self.stub_input[0][i + start_sub] = resample_into[0][consume_ptr];
                    self.stub_input[1][i + start_sub] = resample_into[1][consume_ptr];
                    consume_ptr += 1;
                }
            }

            if outpos > 0 {
                for i in 0..outpos {
                    self.euro_sr_to_surge_sr
                        .push(resample_this[0][i], resample_this[1][i]);
                }
                let [ri0, ri1] = &mut resample_into;
                let ds_output_frames_gen = self.euro_sr_to_surge_sr.populate_next(ri0, ri1, TMP);
                // `created` is a plain int upstream (signed overflow after ~2^31 samples);
                // saturate instead.
                self.created = self.created.saturating_add(ds_output_frames_gen as i32);

                let mut w = self.resamp_write_ptr;
                for i in 0..ds_output_frames_gen {
                    self.resampled_output[0][w] = resample_into[0][i];
                    self.resampled_output[1][w] = resample_into[1][i];
                    w = (w + 1) & (RAW_OUT_SZ - 1);
                }
                self.resamp_write_ptr = w;
            }
        }

        let ratio = ((PROCESSOR_SR_INV as f64 * self.samplerate as f64).ceil() as i32 - 2).max(0);
        let rpi = self.created > (BLOCK_SIZE as i32 * (1 + ratio) + 8); // leave some buffer
        if rpi {
            self.built_buffer = true;
        }

        let mut l = [0.0f32; BLOCK_SIZE];
        let mut r = [0.0f32; BLOCK_SIZE];
        let mut rp = self.resamp_read_ptr;
        for i in 0..BLOCK_SIZE {
            l[i] = self.resampled_output[0][rp];
            r[i] = self.resampled_output[1][rp];
            rp = (rp + rpi as usize) & (RAW_OUT_SZ - 1);
        }
        self.resamp_read_ptr = rp;

        self.mix.set_target_smoothed(v.f(NMB_MIX).clamp(0.0, 1.0));
        self.mix.fade_2_blocks_inplace(data_l, &l, data_r, &r);
    }
}

impl EffectStatics for NimbusEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        effect_init_ctrltypes(p);
        set_type(&mut p[NMB_MODE], Ct::nimbusmode, "Mode");
        // Surge's Clouds build (EURORACK_CLOUDS_IS_CLOUDS) limits ct_nimbusmode to 0..3; the
        // 0..7 range is the SuperParasites build.
        p[NMB_MODE].val_max.i = 3;
        set_type(&mut p[NMB_QUALITY], Ct::nimbusquality, "Quality");
        set_type(&mut p[NMB_POSITION], Ct::percent, "Position");
        set_type(
            &mut p[NMB_SIZE],
            Ct::percent_bipolar_w_dynamic_unipolar_formatting,
            "Size",
        );
        // Overwritten with the metadata default (0) by configureControlsFromFXMetadata below.
        p[NMB_SIZE].val_default.f = 0.5;
        set_type(&mut p[NMB_PITCH], Ct::pitch4oct, "Pitch");
        set_type(
            &mut p[NMB_DENSITY],
            Ct::percent_bipolar_w_dynamic_unipolar_formatting,
            "Density",
        );
        set_type(
            &mut p[NMB_TEXTURE],
            Ct::percent_bipolar_w_dynamic_unipolar_formatting,
            "Texture",
        );
        set_type(&mut p[NMB_SPREAD], Ct::percent, "Spread");
        set_type(&mut p[NMB_FREEZE], Ct::float_toggle, "Freeze"); // so that it can be modulated
        set_type(&mut p[NMB_FEEDBACK], Ct::percent, "Feedback");
        set_type(&mut p[NMB_REVERB], Ct::percent, "Reverb");
        set_type(&mut p[NMB_MIX], Ct::percent, "Mix");
        p[NMB_MIX].val_default.f = 0.5;
        configure_controls_from_fx_metadata(p, &PMD);
    }
    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        adapter_init_default_values(p, &PMD);
    }
}

impl Effect for NimbusEffect {
    fn init(&mut self, _ctx: &FxCtx) {
        self.initialize();
    }
    fn process(&mut self, ctx: &FxCtx, l: &mut Block, r: &mut Block) {
        let v = Vals::from_ctx(ctx);
        self.process_block(&v, l, r);
    }
    fn suspend(&mut self) {
        self.initialize();
    }
    fn sample_rate_reset(&mut self, ctx: &FxCtx) {
        self.samplerate = ctx.storage.samplerate as f64 as f32;
        self.initialize();
    }
    fn get_ringout_decay(&self) -> i32 {
        -1
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}
