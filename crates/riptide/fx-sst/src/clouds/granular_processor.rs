// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/granular_processor.h/.cc` (Copyright 2014 Emilie Gillet, MIT licence;
//! see NOTICE.md). The persistent-state save/load helpers (hardware only) are not ported.
use super::audio_buffer::{AudioBuffer, Tails};
use super::correlator::Correlator;
use super::fx::diffuser::Diffuser;
use super::fx::pitch_shifter::PitchShifter;
use super::fx::reverb::Reverb;
use super::granular_sample_player::GranularSamplePlayer;
use super::looping_sample_player::LoopingSamplePlayer;
use super::mem::{Mem, Ptr};
use super::parameters::{FloatFrame, Parameters, ShortFrame, MAX_BLOCK_SIZE};
use super::pvoc::phase_vocoder::PhaseVocoder;
use super::resources::{LUT_SINE_WINDOW_4096, LUT_XFADE_IN, LUT_XFADE_OUT};
use super::sample_rate_converter::SampleRateConverter;
use super::stmlib::*;
use super::wsola_sample_player::{WsolaSamplePlayer, MAX_WSOLA_SIZE};

pub const DOWNSAMPLING_FACTOR: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlaybackMode {
    Granular = 0,
    Stretch = 1,
    LoopingDelay = 2,
    Spectral = 3,
    Last = 4,
}

impl PlaybackMode {
    pub fn from_index(i: i32) -> PlaybackMode {
        match i {
            0 => PlaybackMode::Granular,
            1 => PlaybackMode::Stretch,
            2 => PlaybackMode::LoopingDelay,
            3 => PlaybackMode::Spectral,
            _ => PlaybackMode::Last,
        }
    }
}

pub struct GranularProcessor {
    pub mem: Mem,
    rng: Random,

    playback_mode: PlaybackMode,
    previous_playback_mode: PlaybackMode,
    num_channels: i32,
    low_fidelity: bool,
    silence: bool,
    bypass: bool,
    reset_buffers: bool,
    freeze_lp: f32,
    dry_wet: f32,

    buffer: [Ptr; 2],
    buffer_size: [usize; 2],

    correlator: Correlator,
    player: GranularSamplePlayer,
    ws_player: WsolaSamplePlayer,
    looper: LoopingSamplePlayer,
    phase_vocoder: PhaseVocoder,

    diffuser: Diffuser,
    reverb: Reverb,
    pitch_shifter: PitchShifter,
    fb_filter: [Svf; 2],
    hp_filter: [Svf; 2],
    lp_filter: [Svf; 2],

    buffer_8: [AudioBuffer<true>; 2],
    buffer_16: [AudioBuffer<false>; 2],

    in_: [FloatFrame; MAX_BLOCK_SIZE],
    in_downsampled: [FloatFrame; MAX_BLOCK_SIZE / DOWNSAMPLING_FACTOR],
    out_downsampled: [FloatFrame; MAX_BLOCK_SIZE / DOWNSAMPLING_FACTOR],
    out: [FloatFrame; MAX_BLOCK_SIZE],
    fb: [FloatFrame; MAX_BLOCK_SIZE],

    tails: Tails,
    parameters: Parameters,

    src_down: SampleRateConverter<-2>,
    src_up: SampleRateConverter<2>,
}

impl GranularProcessor {
    /// Construction plus `Init(block_mem, memLen, block_ccm, ccmLen)`: everything starts zeroed
    /// as in Surge, which memsets the processor before constructing it.
    pub fn new(large_buffer_size: usize, small_buffer_size: usize) -> Self {
        let mut p = GranularProcessor {
            mem: Mem::new(large_buffer_size, small_buffer_size),
            rng: Random::default(),
            playback_mode: PlaybackMode::Granular,
            previous_playback_mode: PlaybackMode::Granular,
            num_channels: 0,
            low_fidelity: false,
            silence: false,
            bypass: false,
            reset_buffers: false,
            freeze_lp: 0.0,
            dry_wet: 0.0,
            buffer: [Ptr::new(0, 0), Ptr::new(1, 0)],
            buffer_size: [large_buffer_size, small_buffer_size],
            correlator: Correlator::default(),
            player: GranularSamplePlayer::default(),
            ws_player: WsolaSamplePlayer::default(),
            looper: LoopingSamplePlayer::default(),
            phase_vocoder: PhaseVocoder::new(),
            diffuser: Diffuser::default(),
            reverb: Reverb::default(),
            pitch_shifter: PitchShifter::default(),
            fb_filter: [Svf::default(); 2],
            hp_filter: [Svf::default(); 2],
            lp_filter: [Svf::default(); 2],
            buffer_8: [AudioBuffer::default(); 2],
            buffer_16: [AudioBuffer::default(); 2],
            in_: [[0.0; 2]; MAX_BLOCK_SIZE],
            in_downsampled: [[0.0; 2]; MAX_BLOCK_SIZE / DOWNSAMPLING_FACTOR],
            out_downsampled: [[0.0; 2]; MAX_BLOCK_SIZE / DOWNSAMPLING_FACTOR],
            out: [[0.0; 2]; MAX_BLOCK_SIZE],
            fb: [[0.0; 2]; MAX_BLOCK_SIZE],
            tails: Tails::default(),
            parameters: Parameters::default(),
            src_down: SampleRateConverter::default(),
            src_up: SampleRateConverter::default(),
        };
        p.init();
        p
    }

    fn init(&mut self) {
        self.num_channels = 2;
        self.low_fidelity = false;
        self.bypass = false;
        self.src_down.init();
        self.src_up.init();
        self.reset_filters();
        self.previous_playback_mode = PlaybackMode::Last;
        self.reset_buffers = true;
        self.dry_wet = 0.0;
    }

    #[inline]
    pub fn mutable_parameters(&mut self) -> &mut Parameters {
        &mut self.parameters
    }

    #[inline]
    pub fn set_playback_mode(&mut self, m: PlaybackMode) {
        self.playback_mode = m;
    }

    #[inline]
    pub fn set_quality(&mut self, quality: i32) {
        self.set_num_channels(if quality & 1 != 0 { 1 } else { 2 });
        self.set_low_fidelity(quality >> 1 != 0);
    }

    fn set_num_channels(&mut self, num_channels: i32) {
        self.reset_buffers = self.reset_buffers || self.num_channels != num_channels;
        self.num_channels = num_channels;
    }

    fn set_low_fidelity(&mut self, low_fidelity: bool) {
        self.reset_buffers = self.reset_buffers || low_fidelity != self.low_fidelity;
        self.low_fidelity = low_fidelity;
    }

    #[inline]
    fn resolution(&self) -> i32 {
        if self.low_fidelity {
            8
        } else {
            16
        }
    }

    #[inline]
    fn sample_rate(&self) -> f32 {
        32000.0
            / if self.low_fidelity {
                DOWNSAMPLING_FACTOR as f32
            } else {
                1.0
            }
    }

    fn reset_filters(&mut self) {
        for i in 0..2 {
            self.fb_filter[i].init();
            self.lp_filter[i].init();
            self.hp_filter[i].init();
        }
    }

    /// `ProcessGranular(input, output, size)`; `downsampled` selects the half-rate buffers.
    fn process_granular(&mut self, downsampled: bool, size: usize) {
        let (input, output): (&[FloatFrame], &mut [FloatFrame]) = if downsampled {
            (
                &self.in_downsampled[..size],
                &mut self.out_downsampled[..size],
            )
        } else {
            (&self.in_[..size], &mut self.out[..size])
        };
        let mem = &mut self.mem;
        let p = &mut self.parameters;

        // At the exception of the spectral mode, all modes require the incoming
        // audio signal to be written to the recording buffer.
        if self.playback_mode != PlaybackMode::Spectral {
            for i in 0..self.num_channels.max(0) as usize {
                if self.low_fidelity {
                    self.buffer_8[i].write_fade(
                        mem,
                        &mut self.tails,
                        input,
                        i,
                        !p.freeze,
                        p.position,
                    );
                } else {
                    self.buffer_16[i].write_fade(
                        mem,
                        &mut self.tails,
                        input,
                        i,
                        !p.freeze,
                        p.position,
                    );
                }
            }
        }

        match self.playback_mode {
            PlaybackMode::Granular => {
                // In Granular mode, DENSITY is a meta parameter.
                p.granular.use_deterministic_seed = p.density < 0.5;
                if p.density >= 0.53 {
                    p.granular.overlap = (p.density - 0.53) * 2.12;
                } else if p.density <= 0.47 {
                    p.granular.overlap = (0.47 - p.density) * 2.12;
                } else {
                    p.granular.overlap = 0.0;
                }
                // And TEXTURE too.
                p.granular.window_shape = if p.texture < 0.75 {
                    p.texture * 1.333
                } else {
                    1.0
                };
                if self.low_fidelity {
                    self.player
                        .play(mem, &self.buffer_8, p, output, &mut self.rng);
                } else {
                    self.player
                        .play(mem, &self.buffer_16, p, output, &mut self.rng);
                }
            }
            PlaybackMode::Stretch => {
                if self.low_fidelity {
                    self.ws_player
                        .play(mem, &self.buffer_8, &self.correlator, p, output);
                } else {
                    self.ws_player
                        .play(mem, &self.buffer_16, &self.correlator, p, output);
                }
            }
            PlaybackMode::LoopingDelay => {
                if self.low_fidelity {
                    self.looper.play(mem, &self.buffer_8, p, output);
                } else {
                    self.looper.play(mem, &self.buffer_16, p, output);
                }
            }
            PlaybackMode::Spectral => {
                p.spectral.quantization = p.texture;
                p.spectral.refresh_rate = 0.01 + 0.99 * p.density;
                let warp = p.size - 0.5;
                p.spectral.warp = 4.0 * warp * warp * warp + 0.5;
                let mut randomization = p.density - 0.5;
                randomization *= randomization * 4.2;
                randomization -= 0.05;
                randomization = constrain(randomization, 0.0, 1.0);
                p.spectral.phase_randomization = randomization;
                self.phase_vocoder.process(mem, input, output);
                if self.num_channels == 1 {
                    for f in output.iter_mut() {
                        f[1] = f[0];
                    }
                }
            }
            PlaybackMode::Last => {}
        }
    }

    pub fn process(&mut self, input: &[ShortFrame], output: &mut [ShortFrame]) {
        let size = input.len();
        if self.bypass {
            output[..size].copy_from_slice(input);
            return;
        }
        if self.silence || self.reset_buffers || self.previous_playback_mode != self.playback_mode {
            output[..size]
                .iter_mut()
                .for_each(|f| *f = ShortFrame::default());
            return;
        }

        // Convert input buffers to float, and mixdown for mono processing.
        for i in 0..size {
            self.in_[i] = [input[i].l as f32 / 32768.0, input[i].r as f32 / 32768.0];
        }
        if self.num_channels == 1 {
            for f in self.in_[..size].iter_mut() {
                f[0] = (f[0] + f[1]) * 0.5;
                f[1] = f[0];
            }
        }

        // Apply feedback, with high-pass filtering to prevent build-ups at very
        // low frequencies (causing large DC swings).
        one_pole(
            &mut self.freeze_lp,
            if self.parameters.freeze { 1.0 } else { 0.0 },
            0.0005,
        );
        let feedback = self.parameters.feedback;
        let cutoff = (20.0 + 100.0 * feedback * feedback) / self.sample_rate();
        self.fb_filter[0].set_f_q_fast(cutoff, 1.0);
        let f0 = self.fb_filter[0];
        self.fb_filter[1].set(&f0);
        self.fb_filter[0].process_frames(FilterMode::HighPass, &mut self.fb[..size], 0);
        self.fb_filter[1].process_frames(FilterMode::HighPass, &mut self.fb[..size], 1);
        let fb_gain = feedback * (1.0 - self.freeze_lp);
        for i in 0..size {
            for c in 0..2 {
                let x = self.in_[i][c];
                self.in_[i][c] += fb_gain * (soft_limit(fb_gain * 1.4 * self.fb[i][c] + x) - x);
            }
        }

        if self.low_fidelity {
            let downsampled_size = size / DOWNSAMPLING_FACTOR;
            self.src_down
                .process(&self.in_[..size], &mut self.in_downsampled);
            self.process_granular(true, downsampled_size);
            self.src_up
                .process(&self.out_downsampled[..downsampled_size], &mut self.out);
        } else {
            self.process_granular(false, size);
        }

        let out = &mut self.out[..size];
        let mem = &mut self.mem;
        let p = &self.parameters;

        // Diffusion and pitch-shifting post-processings.
        if self.playback_mode != PlaybackMode::Spectral {
            let texture = p.texture;
            let diffusion = if self.playback_mode == PlaybackMode::Granular {
                if texture > 0.75 {
                    (texture - 0.75) * 4.0
                } else {
                    0.0
                }
            } else {
                p.density
            };
            self.diffuser.set_amount(diffusion);
            self.diffuser.process(mem, out);
        }

        if self.playback_mode == PlaybackMode::LoopingDelay
            && (!p.freeze || self.looper.synchronized())
        {
            self.pitch_shifter.set_ratio(semitones_to_ratio(p.pitch));
            self.pitch_shifter.set_size(p.size);
            self.pitch_shifter.process(mem, out);
        }

        // Apply filters.
        if self.playback_mode == PlaybackMode::LoopingDelay
            || self.playback_mode == PlaybackMode::Stretch
        {
            let cutoff = p.texture;
            let mut lp_cutoff =
                0.5 * semitones_to_ratio((if cutoff < 0.5 { cutoff - 0.5 } else { 0.0 }) * 216.0);
            let mut hp_cutoff =
                0.25 * semitones_to_ratio((if cutoff < 0.5 { -0.5 } else { cutoff - 1.0 }) * 216.0);
            lp_cutoff = constrain(lp_cutoff, 0.0, 0.499);
            hp_cutoff = constrain(hp_cutoff, 0.0, 0.499);
            let lpq = 1.0 + 3.0 * (1.0 - feedback) * (0.5 - lp_cutoff);
            self.lp_filter[0].set_f_q_fast(lp_cutoff, lpq);
            self.lp_filter[0].process_frames(FilterMode::LowPass, out, 0);
            let l0 = self.lp_filter[0];
            self.lp_filter[1].set(&l0);
            self.lp_filter[1].process_frames(FilterMode::LowPass, out, 1);

            self.hp_filter[0].set_f_q_fast(hp_cutoff, 1.0);
            self.hp_filter[0].process_frames(FilterMode::HighPass, out, 0);
            let h0 = self.hp_filter[0];
            self.hp_filter[1].set(&h0);
            self.hp_filter[1].process_frames(FilterMode::HighPass, out, 1);
        }

        // This is what is fed back. Reverb is not fed back.
        self.fb[..size].copy_from_slice(out);

        // Apply reverb.
        let mut reverb_amount = p.reverb * 0.95;
        reverb_amount += feedback * (2.0 - feedback) * self.freeze_lp;
        reverb_amount = constrain(reverb_amount, 0.0, 1.0);

        self.reverb.set_amount(reverb_amount * 0.54);
        self.reverb.set_diffusion(0.7);
        self.reverb.set_time(0.35 + 0.63 * reverb_amount);
        self.reverb.set_input_gain(0.2);
        self.reverb.set_lp(0.6 + 0.37 * feedback);
        self.reverb.process(mem, out);

        let post_gain = 1.2f32;
        let mut dry_wet_mod = ParameterInterpolator::new(self.dry_wet, p.dry_wet, size);
        for i in 0..size {
            let dry_wet = dry_wet_mod.next();
            let fade_in = interpolate(&LUT_XFADE_IN, dry_wet, 16.0);
            let fade_out = interpolate(&LUT_XFADE_OUT, dry_wet, 16.0);
            let mut l = input[i].l as f32 / 32768.0 * fade_out;
            let mut r = input[i].r as f32 / 32768.0 * fade_out;
            l += out[i][0] * post_gain * fade_in;
            r += out[i][1] * post_gain * fade_in;
            output[i] = ShortFrame {
                l: soft_convert(l),
                r: soft_convert(r),
            };
        }
        self.dry_wet = dry_wet_mod.value;
    }

    pub fn prepare(&mut self) {
        let playback_mode_changed = self.previous_playback_mode != self.playback_mode;
        let benign_change = self.previous_playback_mode != PlaybackMode::Spectral
            && self.playback_mode != PlaybackMode::Spectral
            && self.previous_playback_mode != PlaybackMode::Last;

        if !self.reset_buffers && playback_mode_changed && benign_change {
            self.reset_filters();
            self.pitch_shifter.clear(&mut self.mem);
            self.previous_playback_mode = self.playback_mode;
        }

        if (playback_mode_changed && !benign_change) || self.reset_buffers {
            self.parameters.freeze = false;
        }

        if self.reset_buffers || (playback_mode_changed && !benign_change) {
            let buffer: [Ptr; 2];
            let buffer_size: [usize; 2];
            let workspace: Ptr;
            let workspace_size: usize;
            if self.num_channels == 1 {
                // Large buffer: 120k of sample memory.
                // small buffer: fully allocated to FX workspace.
                buffer = [self.buffer[0], Ptr::NULL];
                buffer_size = [self.buffer_size[0], 0];
                workspace = self.buffer[1];
                workspace_size = self.buffer_size[1];
            } else {
                // Large buffer: 64k of sample memory + FX workspace.
                // small buffer: 64k of sample memory.
                buffer = [self.buffer[0], self.buffer[1]];
                buffer_size = [self.buffer_size[1], self.buffer_size[1]];
                workspace_size = self.buffer_size[0] - self.buffer_size[1];
                workspace = buffer[0].add(buffer_size[0]);
            }

            let lofi = self.low_fidelity;
            let mem = &mut self.mem;
            let mut allocator = BufferAllocator::new(workspace, workspace_size);
            self.diffuser.init(mem, allocator.allocate(4, 2048));
            self.reverb.init(mem, allocator.allocate(2, 16384));

            let correlator_block_size = (MAX_WSOLA_SIZE as usize / 32) + 2;
            let correlator_data = allocator.allocate(4, correlator_block_size * 3);
            self.correlator.init(
                correlator_data,
                if correlator_data.is_null() {
                    Ptr::NULL
                } else {
                    correlator_data.add(correlator_block_size * 4)
                },
            );
            self.pitch_shifter.init(mem, correlator_data);

            if self.playback_mode == PlaybackMode::Spectral {
                self.phase_vocoder.init(
                    mem,
                    buffer,
                    buffer_size,
                    LUT_SINE_WINDOW_4096.len(),
                    self.num_channels,
                );
            } else {
                for i in 0..self.num_channels.max(0) as usize {
                    if lofi {
                        self.buffer_8[i].init(mem, buffer[i], buffer_size[i] as i32, i);
                    } else {
                        self.buffer_16[i].init(mem, buffer[i], (buffer_size[i] >> 1) as i32, i);
                    }
                }
                let num_grains = ((if self.num_channels == 1 { 40 } else { 32 })
                    * (if self.low_fidelity { 23 } else { 16 }))
                    >> 4;
                self.player.init(self.num_channels, num_grains);
                self.ws_player.init(self.num_channels);
                self.looper.init(self.num_channels);
            }
            self.reset_buffers = false;
            self.previous_playback_mode = self.playback_mode;
        }

        if self.playback_mode == PlaybackMode::Spectral {
            self.phase_vocoder
                .buffer(&mut self.mem, &mut self.rng, &self.parameters);
        } else if self.playback_mode == PlaybackMode::Stretch {
            if self.resolution() == 8 {
                self.ws_player
                    .load_correlator(&mut self.mem, &self.buffer_8, &mut self.correlator);
            } else {
                self.ws_player.load_correlator(
                    &mut self.mem,
                    &self.buffer_16,
                    &mut self.correlator,
                );
            }
            self.correlator.evaluate_some_candidates(&self.mem);
        }
    }
}
