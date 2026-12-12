// SPDX-License-Identifier: MIT
//! Clouds `GranularProcessor` (Copyright 2014 Emilie Gillet, MIT).

use alloc::vec;
use alloc::vec::Vec;

use super::audio_buffer::{AudioBuffer, Resolution};
use super::fx::{Diffuser, PitchShifter, Reverb};
use super::players::*;
use super::pvoc::PhaseVocoder;
use super::resources::{LUT_XFADE_IN, LUT_XFADE_OUT, SRC_FILTER_1X_2_45};
use super::{FloatFrame, Parameters, ShortFrame};
use crate::lumen::stmlib::*;

const DOWNSAMPLING_FACTOR: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PlaybackMode {
    #[default]
    Granular = 0,
    Stretch = 1,
    LoopingDelay = 2,
    Spectral = 3,
    Last = 4,
}

impl PlaybackMode {
    pub fn from_i64(v: i64) -> Self {
        match v {
            0 => Self::Granular,
            1 => Self::Stretch,
            2 => Self::LoopingDelay,
            3 => Self::Spectral,
            _ => Self::Last,
        }
    }
}

/// `SampleRateConverter<ratio, 45, src_filter_1x_2_45>`; negative ratio decimates.
struct Src {
    ratio: i32,
    history: [FloatFrame; 90],
    history_ptr: i32,
}

impl Src {
    fn new(ratio: i32) -> Self {
        Self { ratio, history: [FloatFrame::default(); 90], history_ptr: 0 }
    }
    fn init(&mut self) {
        self.history = [FloatFrame::default(); 90];
        self.history_ptr = 44;
    }
    fn process(&mut self, input: &[FloatFrame], out: &mut [FloatFrame]) {
        const FS: i32 = 45;
        let mut hp = self.history_ptr;
        let scale = if self.ratio < 0 { 1.0 } else { self.ratio as f32 };
        let mut ii = 0;
        let mut oi = 0;
        let mut input_size = input.len();
        while input_size > 0 {
            let consumed = if self.ratio < 0 { -self.ratio } else { 1 };
            for _ in 0..consumed {
                self.history[(hp + FS) as usize] = input[ii];
                self.history[hp as usize] = input[ii];
                ii += 1;
                input_size -= 1;
                hp -= 1;
                if hp < 0 {
                    hp += FS;
                }
            }
            let produced = if self.ratio > 0 { self.ratio } else { 1 };
            for i in 0..produced {
                let mut y_l = 0.0f32;
                let mut y_r = 0.0f32;
                let mut x = (hp + 1) as usize;
                let mut j = i;
                while j < FS {
                    let h = SRC_FILTER_1X_2_45[j as usize];
                    y_l += self.history[x].l * h;
                    y_r += self.history[x].r * h;
                    x += 1;
                    j += produced;
                }
                out[oi] = FloatFrame { l: y_l * scale, r: y_r * scale };
                oi += 1;
            }
        }
        self.history_ptr = hp;
    }
}

pub struct GranularProcessor {
    playback_mode: PlaybackMode,
    previous_playback_mode: PlaybackMode,
    num_channels: i32,
    low_fidelity: bool,
    silence: bool,
    bypass: bool,
    reset_buffers: bool,
    freeze_lp: f32,
    dry_wet: f32,
    buffer_size: [usize; 2],
    player: GranularSamplePlayer,
    ws_player: WsolaSamplePlayer,
    looper: LoopingSamplePlayer,
    correlator: Correlator,
    /// Correlator words / pitch shifter delay memory (shared, as upstream).
    shared_mem: Vec<u16>,
    phase_vocoder: PhaseVocoder,
    diffuser: Diffuser,
    reverb: Reverb,
    pitch_shifter: PitchShifter,
    fb_filter: [Svf; 2],
    hp_filter: [Svf; 2],
    lp_filter: [Svf; 2],
    buffer: [AudioBuffer; 2],
    in_: [FloatFrame; MAX_BLOCK_SIZE],
    in_downsampled: [FloatFrame; MAX_BLOCK_SIZE / DOWNSAMPLING_FACTOR],
    out_downsampled: [FloatFrame; MAX_BLOCK_SIZE / DOWNSAMPLING_FACTOR],
    out: [FloatFrame; MAX_BLOCK_SIZE],
    fb: [FloatFrame; MAX_BLOCK_SIZE],
    parameters: Parameters,
    src_down: Src,
    src_up: Src,
}

fn process_strided(f: &mut Svf, mode: FilterMode, frames: &mut [FloatFrame], right: bool) {
    for fr in frames.iter_mut() {
        let x = if right { &mut fr.r } else { &mut fr.l };
        *x = f.process(mode, *x);
    }
}

fn as_flat(frames: &mut [FloatFrame]) -> &mut [f32] {
    // SAFETY: FloatFrame is two f32 fields with no padding (repr(Rust) but trivially laid out);
    // use an explicit copy-free view via chunks instead to stay safe.
    let len = frames.len() * 2;
    let ptr = frames.as_mut_ptr() as *mut f32;
    unsafe { core::slice::from_raw_parts_mut(ptr, len) }
}

impl GranularProcessor {
    /// Upstream `Init(block_mem, 118784, block_ccm, 65536 - 128)` after a zeroing memset.
    pub fn new(large_buffer_size: usize, small_buffer_size: usize) -> Self {
        let mut p = Self {
            playback_mode: PlaybackMode::Granular,
            previous_playback_mode: PlaybackMode::Last,
            num_channels: 2,
            low_fidelity: false,
            silence: false,
            bypass: false,
            reset_buffers: true,
            freeze_lp: 0.0,
            dry_wet: 0.0,
            buffer_size: [large_buffer_size, small_buffer_size],
            player: GranularSamplePlayer::default(),
            ws_player: WsolaSamplePlayer::default(),
            looper: LoopingSamplePlayer::default(),
            correlator: Correlator::default(),
            shared_mem: vec![0; 4096],
            phase_vocoder: PhaseVocoder::default(),
            diffuser: Diffuser::default(),
            reverb: Reverb::default(),
            pitch_shifter: PitchShifter::default(),
            fb_filter: Default::default(),
            hp_filter: Default::default(),
            lp_filter: Default::default(),
            buffer: Default::default(),
            in_: [FloatFrame::default(); MAX_BLOCK_SIZE],
            in_downsampled: [FloatFrame::default(); MAX_BLOCK_SIZE / DOWNSAMPLING_FACTOR],
            out_downsampled: [FloatFrame::default(); MAX_BLOCK_SIZE / DOWNSAMPLING_FACTOR],
            out: [FloatFrame::default(); MAX_BLOCK_SIZE],
            fb: [FloatFrame::default(); MAX_BLOCK_SIZE],
            parameters: Parameters::default(),
            src_down: Src::new(-(DOWNSAMPLING_FACTOR as i32)),
            src_up: Src::new(DOWNSAMPLING_FACTOR as i32),
        };
        p.src_down.init();
        p.src_up.init();
        p.reset_filters();
        p
    }
    pub fn mutable_parameters(&mut self) -> &mut Parameters {
        &mut self.parameters
    }
    pub fn parameters(&self) -> &Parameters {
        &self.parameters
    }
    pub fn set_playback_mode(&mut self, m: PlaybackMode) {
        self.playback_mode = m;
    }
    pub fn playback_mode(&self) -> PlaybackMode {
        self.playback_mode
    }
    pub fn set_quality(&mut self, quality: i32) {
        self.set_num_channels(if quality & 1 != 0 { 1 } else { 2 });
        self.set_low_fidelity(quality >> 1 != 0);
    }
    pub fn set_num_channels(&mut self, n: i32) {
        self.reset_buffers = self.reset_buffers || self.num_channels != n;
        self.num_channels = n;
    }
    pub fn set_low_fidelity(&mut self, lf: bool) {
        self.reset_buffers = self.reset_buffers || lf != self.low_fidelity;
        self.low_fidelity = lf;
    }
    fn resolution(&self) -> i32 {
        if self.low_fidelity { 8 } else { 16 }
    }
    fn sample_rate(&self) -> f32 {
        32000.0 / if self.low_fidelity { DOWNSAMPLING_FACTOR as f32 } else { 1.0 }
    }
    fn reset_filters(&mut self) {
        for i in 0..2 {
            self.fb_filter[i].init();
            self.lp_filter[i].init();
            self.hp_filter[i].init();
        }
    }
    fn process_granular(&mut self, input_ds: bool, size: usize) {
        let nch = self.num_channels as usize;
        let mode = self.playback_mode;
        {
            let input: &mut [FloatFrame] = if input_ds { &mut self.in_downsampled[..size] } else { &mut self.in_[..size] };
            if mode != PlaybackMode::Spectral {
                let flat = as_flat(input);
                for i in 0..nch {
                    self.buffer[i].write_fade(flat, i, size as i32, 2, !self.parameters.freeze);
                }
            }
        }
        let p = &mut self.parameters;
        let output: &mut [FloatFrame] = if input_ds { &mut self.out_downsampled[..size] } else { &mut self.out[..size] };
        match mode {
            PlaybackMode::Granular => {
                p.granular.use_deterministic_seed = p.density < 0.5;
                if p.density >= 0.53 {
                    p.granular.overlap = (p.density - 0.53) * 2.12;
                } else if p.density <= 0.47 {
                    p.granular.overlap = (0.47 - p.density) * 2.12;
                } else {
                    p.granular.overlap = 0.0;
                }
                p.granular.window_shape = if p.texture < 0.75 { p.texture * 1.333 } else { 1.0 };
                self.player.play(&self.buffer, p, as_flat(output));
            }
            PlaybackMode::Stretch => {
                self.ws_player.play(&self.buffer, &self.correlator, p, as_flat(output));
            }
            PlaybackMode::LoopingDelay => {
                self.looper.play(&self.buffer, p, as_flat(output));
            }
            PlaybackMode::Spectral => {
                p.spectral.quantization = p.texture;
                p.spectral.refresh_rate = 0.01 + 0.99 * p.density;
                let warp = p.size - 0.5;
                p.spectral.warp = 4.0 * warp * warp * warp + 0.5;
                let mut randomization = p.density - 0.5;
                randomization *= randomization * 4.2;
                randomization -= 0.05;
                p.spectral.phase_randomization = constrain(randomization, 0.0, 1.0);
                let input: &[FloatFrame] = if input_ds { &self.in_downsampled[..size] } else { &self.in_[..size] };
                self.phase_vocoder.process(input, output);
                if nch == 1 {
                    for f in output.iter_mut() {
                        f.r = f.l;
                    }
                }
            }
            PlaybackMode::Last => {}
        }
    }

    pub fn process(&mut self, input: &[ShortFrame], output: &mut [ShortFrame]) {
        let size = input.len();
        if self.bypass {
            output.copy_from_slice(input);
            return;
        }
        if self.silence || self.reset_buffers || self.previous_playback_mode != self.playback_mode {
            output.iter_mut().for_each(|f| *f = ShortFrame::default());
            return;
        }
        for i in 0..size {
            self.in_[i].l = input[i].l as f32 / 32768.0;
            self.in_[i].r = input[i].r as f32 / 32768.0;
        }
        if self.num_channels == 1 {
            for f in self.in_[..size].iter_mut() {
                f.l = (f.l + f.r) * 0.5;
                f.r = f.l;
            }
        }
        one_pole(&mut self.freeze_lp, if self.parameters.freeze { 1.0 } else { 0.0 }, 0.0005);
        let feedback = self.parameters.feedback;
        let cutoff = (20.0 + 100.0 * feedback * feedback) / self.sample_rate();
        self.fb_filter[0].set_f_q(FreqApprox::Fast, cutoff, 1.0);
        let f0 = self.fb_filter[0];
        self.fb_filter[1].set(&f0);
        process_strided(&mut self.fb_filter[0], FilterMode::HighPass, &mut self.fb[..size], false);
        process_strided(&mut self.fb_filter[1], FilterMode::HighPass, &mut self.fb[..size], true);
        let fb_gain = feedback * (1.0 - self.freeze_lp);
        for i in 0..size {
            let f = &mut self.in_[i];
            f.l += fb_gain * (soft_limit(fb_gain * 1.4 * self.fb[i].l + f.l) - f.l);
            f.r += fb_gain * (soft_limit(fb_gain * 1.4 * self.fb[i].r + f.r) - f.r);
        }
        if self.low_fidelity {
            let ds = size / DOWNSAMPLING_FACTOR;
            self.src_down.process(&self.in_[..size], &mut self.in_downsampled);
            self.process_granular(true, ds);
            self.src_up.process(&self.out_downsampled[..ds], &mut self.out);
        } else {
            self.process_granular(false, size);
        }
        let mode = self.playback_mode;
        if mode != PlaybackMode::Spectral {
            let texture = self.parameters.texture;
            let diffusion = if mode == PlaybackMode::Granular {
                if texture > 0.75 { (texture - 0.75) * 4.0 } else { 0.0 }
            } else {
                self.parameters.density
            };
            self.diffuser.set_amount(diffusion);
            self.diffuser.process(&mut self.out[..size]);
        }
        if mode == PlaybackMode::LoopingDelay && (!self.parameters.freeze || self.looper.synchronized()) {
            self.pitch_shifter.set_ratio(semitones_to_ratio(self.parameters.pitch));
            self.pitch_shifter.set_size(self.parameters.size);
            self.pitch_shifter.process(&mut self.shared_mem, &mut self.out[..size]);
        }
        if mode == PlaybackMode::LoopingDelay || mode == PlaybackMode::Stretch {
            let cutoff = self.parameters.texture;
            let lp_cutoff = constrain(0.5 * semitones_to_ratio((if cutoff < 0.5 { cutoff - 0.5 } else { 0.0 }) * 216.0), 0.0, 0.499);
            let hp_cutoff = constrain(0.25 * semitones_to_ratio((if cutoff < 0.5 { -0.5 } else { cutoff - 1.0 }) * 216.0), 0.0, 0.499);
            let lpq = 1.0 + 3.0 * (1.0 - feedback) * (0.5 - lp_cutoff);
            self.lp_filter[0].set_f_q(FreqApprox::Fast, lp_cutoff, lpq);
            process_strided(&mut self.lp_filter[0], FilterMode::LowPass, &mut self.out[..size], false);
            let f = self.lp_filter[0];
            self.lp_filter[1].set(&f);
            process_strided(&mut self.lp_filter[1], FilterMode::LowPass, &mut self.out[..size], true);
            self.hp_filter[0].set_f_q(FreqApprox::Fast, hp_cutoff, 1.0);
            process_strided(&mut self.hp_filter[0], FilterMode::HighPass, &mut self.out[..size], false);
            let f = self.hp_filter[0];
            self.hp_filter[1].set(&f);
            process_strided(&mut self.hp_filter[1], FilterMode::HighPass, &mut self.out[..size], true);
        }
        self.fb[..size].copy_from_slice(&self.out[..size]);
        let mut reverb_amount = self.parameters.reverb * 0.95;
        reverb_amount += feedback * (2.0 - feedback) * self.freeze_lp;
        reverb_amount = constrain(reverb_amount, 0.0, 1.0);
        self.reverb.set_amount(reverb_amount * 0.54);
        self.reverb.set_diffusion(0.7);
        self.reverb.set_time(0.35 + 0.63 * reverb_amount);
        self.reverb.set_input_gain(0.2);
        self.reverb.set_lp(0.6 + 0.37 * feedback);
        self.reverb.process(&mut self.out[..size]);
        const POST_GAIN: f32 = 1.2;
        let mut dry_wet_mod = ParameterInterpolator::new(self.dry_wet, self.parameters.dry_wet, size);
        for i in 0..size {
            let dry_wet = dry_wet_mod.next();
            let fade_in = interpolate(&LUT_XFADE_IN, dry_wet, 16.0);
            let fade_out = interpolate(&LUT_XFADE_OUT, dry_wet, 16.0);
            let mut l = input[i].l as f32 / 32768.0 * fade_out;
            let mut r = input[i].r as f32 / 32768.0 * fade_out;
            l += self.out[i].l * POST_GAIN * fade_in;
            r += self.out[i].r * POST_GAIN * fade_in;
            output[i].l = soft_convert(l);
            output[i].r = soft_convert(r);
        }
        dry_wet_mod.done(&mut self.dry_wet);
    }

    pub fn prepare(&mut self) {
        let playback_mode_changed = self.previous_playback_mode != self.playback_mode;
        let benign_change = self.previous_playback_mode != PlaybackMode::Spectral
            && self.playback_mode != PlaybackMode::Spectral
            && self.previous_playback_mode != PlaybackMode::Last;
        if !self.reset_buffers && playback_mode_changed && benign_change {
            self.reset_filters();
            self.pitch_shifter.clear(&mut self.shared_mem);
            self.previous_playback_mode = self.playback_mode;
        }
        if (playback_mode_changed && !benign_change) || self.reset_buffers {
            self.parameters.freeze = false;
        }
        if self.reset_buffers || (playback_mode_changed && !benign_change) {
            let nch = self.num_channels;
            let buffer_size: [usize; 2] = if nch == 1 {
                [self.buffer_size[0], 0]
            } else {
                [self.buffer_size[1], self.buffer_size[1]]
            };
            self.diffuser.init();
            self.reverb.init();
            self.correlator.init();
            self.pitch_shifter.init(&mut self.shared_mem);
            if self.playback_mode == PlaybackMode::Spectral {
                self.phase_vocoder.init(buffer_size, nch as usize);
            } else {
                for i in 0..nch as usize {
                    if self.resolution() == 8 {
                        self.buffer[i].init(Resolution::MuLaw8, buffer_size[i] as i32);
                    } else {
                        self.buffer[i].init(Resolution::Bit16, (buffer_size[i] >> 1) as i32);
                    }
                }
                let num_grains = ((if nch == 1 { 40 } else { 32 }) * (if self.low_fidelity { 23 } else { 16 })) >> 4;
                self.player.init(nch, num_grains);
                self.ws_player.init(nch);
                self.looper.init(nch);
            }
            self.reset_buffers = false;
            self.previous_playback_mode = self.playback_mode;
        }
        if self.playback_mode == PlaybackMode::Spectral {
            let p = self.parameters;
            self.phase_vocoder.buffer(&p);
        } else if self.playback_mode == PlaybackMode::Stretch {
            self.ws_player.load_correlator(&self.buffer, &mut self.correlator, &mut self.shared_mem);
            self.correlator.evaluate_some_candidates(&self.shared_mem);
        }
    }
}
