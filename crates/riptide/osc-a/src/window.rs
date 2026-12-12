// SPDX-License-Identifier: GPL-3.0-or-later
//! Window oscillator: port of Surge XT `dsp/oscillators/WindowOscillator.cpp/.h`.
//! Copyright 2018-2026 the Surge Synth Team; 2004-2018 Claes Johanson / Vember Audio.
//! GPL-3.0-or-later.
//!
//! A grain oscillator in 16.16 fixed point: each cycle (one pass through the window table,
//! `Storage::window_wt`) reads a frame of the oscillator's wavetable at a formant-scaled rate
//! and multiplies it by the selected window; both reads use the int16 sinc interpolator. A
//! sample (`IS_SAMPLE` table) plays one frame per grain. Optional low/high cut biquads follow.
use crate::local_bb::{
    bit_width, clampi, megapan_l, megapan_r, source_frame_count, BiquadFilter, DriftLfo, LagF32,
    LagF64,
};
use crate::wavetable::{INFINITE_SAMPLELOOP, SAMPLE_PLAY_COUNT};
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator, OscillatorStatics};
use symp_riptide_core::params::{sid, Parameter};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;
use symp_riptide_core::wavetable::{wtflags, Wavetable};

pub const WIN_MORPH: usize = 0;
pub const WIN_FORMANT: usize = 1;
pub const WIN_WINDOW: usize = 2;
pub const WIN_LOWCUT: usize = 3;
pub const WIN_HIGHCUT: usize = 4;
pub const WIN_UNISON_DETUNE: usize = 5;
pub const WIN_UNISON_VOICES: usize = 6;

/// `Float2Int`.
#[inline]
fn float2int(x: f32) -> i32 {
    (x + 0.5f32) as i32
}

/// 64-bit unsigned multiply with right shift by 16 bits.
#[inline]
fn big_mul_r16(a: u32, b: u32) -> u32 {
    ((a as u64 * b as u64) >> 16) as u32
}

/// The `Window` state block of the upstream class.
#[derive(Clone)]
#[allow(dead_code)]
struct WindowState {
    pos: [u32; MAX_UNISON],
    sub_pos: [u32; MAX_UNISON],
    ratio: [u32; MAX_UNISON],
    table: [[u32; MAX_UNISON]; 2],
    formant_mul: [u32; MAX_UNISON],
    gain: [[u8; 2]; MAX_UNISON],
    dispatch_delay: [u32; MAX_UNISON],
    drift_lfo: [DriftLfo; MAX_UNISON],
    /// Sample playback: the frame a grain reads, advancing one per grain.
    frame: [i32; MAX_UNISON],
    /// Plays remaining; at INFINITE_SAMPLELOOP it stops counting down.
    sample_loop: [i32; MAX_UNISON],
    /// Set on a voice that has run out of plays; it stops being mixed in.
    done: [bool; MAX_UNISON],
    fm_ratio: [[i32; BLOCK_SIZE_OS]; MAX_UNISON],
}

impl WindowState {
    const fn zeroed() -> Self {
        WindowState {
            pos: [0; MAX_UNISON],
            sub_pos: [0; MAX_UNISON],
            ratio: [0; MAX_UNISON],
            table: [[0; MAX_UNISON]; 2],
            formant_mul: [0; MAX_UNISON],
            gain: [[0; 2]; MAX_UNISON],
            dispatch_delay: [0; MAX_UNISON],
            drift_lfo: [DriftLfo::new(); MAX_UNISON],
            frame: [0; MAX_UNISON],
            sample_loop: [0; MAX_UNISON],
            done: [false; MAX_UNISON],
            fm_ratio: [[0; BLOCK_SIZE_OS]; MAX_UNISON],
        }
    }
}

pub struct WindowOscillator {
    output: [f32; BLOCK_SIZE_OS],
    output_r: [f32; BLOCK_SIZE_OS],
    i_output_l: [i32; BLOCK_SIZE_OS],
    i_output_r: [i32; BLOCK_SIZE_OS],
    window: WindowState,
    lp: BiquadFilter,
    hp: BiquadFilter,
    fm_depth: [LagF64; MAX_UNISON],
    l_morph: LagF32,
    out_attenuation: f32,
    detune_bias: f32,
    detune_offset: f32,
    num_unison: i32,
    /// Cached `Wavetable::SourceFrameCount()` and the (n_tables, size, flags) it was computed for.
    src_frames: i32,
    src_key: (u32, i32, i32),
}

#[inline]
fn wt_usable(wt: Option<&Wavetable>) -> Option<&Wavetable> {
    match wt {
        Some(w) if w.size > 0 && w.n_tables > 0 && !w.i16_offsets.is_empty() => Some(w),
        _ => None,
    }
}

impl WindowOscillator {
    pub fn new(_storage: &Storage) -> Self {
        WindowOscillator {
            output: [0.0; BLOCK_SIZE_OS],
            output_r: [0.0; BLOCK_SIZE_OS],
            i_output_l: [0; BLOCK_SIZE_OS],
            i_output_r: [0; BLOCK_SIZE_OS],
            window: WindowState::zeroed(),
            lp: BiquadFilter::new(),
            hp: BiquadFilter::new(),
            fm_depth: [LagF64::new(true); MAX_UNISON],
            l_morph: LagF32::new(true),
            out_attenuation: 0.0,
            detune_bias: 1.0,
            detune_offset: 0.0,
            num_unison: 1,
            src_frames: 0,
            src_key: (0, 0, 0),
        }
    }

    fn source_frames(&mut self, wt: &Wavetable) -> i32 {
        let key = (wt.n_tables, wt.size, wt.flags);
        if key != self.src_key {
            self.src_key = key;
            self.src_frames = source_frame_count(wt);
        }
        self.src_frames
    }

    fn update_lagvals(&mut self, ctx: &OscCtx, is_init: bool) {
        self.l_morph
            .new_value(limit_range(ctx.osc.f(WIN_MORPH), 0.0, 1.0));
        if is_init {
            self.l_morph.instantize();
        }
    }

    fn process_window_oscs(
        &mut self,
        ctx: &OscCtx,
        wt: &Wavetable,
        fm: bool,
        full16: bool,
        stereo: bool,
    ) {
        let storage = ctx.storage;
        let o = &ctx.osc;
        let wwt = &storage.window_wt;
        let sinc_i16 = &storage.sinc.sinctable_i16;

        let size_mask: u32 = ((wt.size as u32) << 16).wrapping_sub(1);
        let size_mask_win: u32 = ((wwt.size as u32) << 16).wrapping_sub(1);

        let sel_window = clampi(o.static_i(WIN_WINDOW), 0, 8)
            .min(wwt.n_tables as i32 - 1)
            .max(0) as usize;

        let n_tables = wt.n_tables;
        let table = clampi(
            (n_tables as f32 * self.l_morph.v) as i32,
            0,
            n_tables as i32 - 1,
        );
        let table_plus_one = clampi(table + 1, 0, n_tables as i32 - 1);
        let frac = n_tables as f32 * self.l_morph.v;
        let mut f_table = limit_range(frac - table as f32, 0.0, 1.0);

        let is_sample = wt.flags & wtflags::IS_SAMPLE != 0;

        // Re-derived per block, since the table can be re-sliced under a sounding voice
        let last_frame = (self.source_frames(wt).min(n_tables as i32) - 1).max(0);

        if is_sample || !o.p(WIN_MORPH).extend_range {
            // If I'm not extended, then clamp to table. A sample never crossfades either.
            f_table = 0.0;
        }

        let mut formant_mul =
            (65536.0f32 * storage.note_to_pitch_tuningctr(o.f(WIN_FORMANT))) as i32;

        // We can actually get input tables bigger than the convolution table
        let window_vs_wave_po2 = wwt.size_po2 - wt.size_po2;
        if window_vs_wave_po2 < 0 {
            formant_mul = formant_mul
                .wrapping_shl((-window_vs_wave_po2) as u32)
                .max(1);
        } else {
            formant_mul = (formant_mul >> window_vs_wave_po2).max(1);
        }

        let n_wave_levels = wt.i16_offsets.len() as i32;
        let n_win_levels = wwt.i16_offsets.len() as i32;
        let w = &mut self.window;

        for so in 0..self.num_unison as usize {
            // A voice that has run out of plays contributes nothing
            if is_sample && w.done[so] {
                continue;
            }

            let mut pos = w.pos[so];
            let mut ratio_a = w.ratio[so];
            if fm {
                ratio_a = w.fm_ratio[so][0] as u32;
            }

            let mut mip_map_a: i32 = 0;
            let mut mip_map_b: i32 = 0;

            if is_sample {
                // Both slots hold the playback frame; FTable is pinned to zero anyway
                let f = clampi(w.frame[so], 0, last_frame) as u32;
                w.table[0][so] = f;
                w.table[1][so] = f;
            } else {
                if w.table[0][so] >= n_tables || o.p(WIN_MORPH).extend_range {
                    w.table[0][so] = table as u32;
                }
                if w.table[1][so] >= n_tables || o.p(WIN_MORPH).extend_range {
                    w.table[1][so] = table_plus_one as u32;
                }
            }

            let bs = big_mul_r16(ratio_a, (3i32.wrapping_mul(formant_mul)) as u32);
            if bs > 0 {
                mip_map_b = clampi(bit_width(bs) - 18, 0, wt.size_po2 - 1);
            }
            let ratio_a3 = 3u32.wrapping_mul(ratio_a);
            if ratio_a3 > 0 {
                mip_map_a = clampi(bit_width(ratio_a3) - 18, 0, wwt.size_po2 - 1);
            }
            // never index a mip level that was not built
            mip_map_b = mip_map_b.min(n_wave_levels - 1).max(0);
            mip_map_a = mip_map_a.min(n_win_levels - 1).max(0);

            let wt_tab = |lvl: i32, t: u32| -> &[i16] {
                let t = (t as usize).min(n_tables as usize - 1);
                wt.table_i16(lvl as usize, t)
            };
            let mut wave_adr = wt_tab(mip_map_b, w.table[0][so]);
            let mut wave_adr_p1 = wt_tab(mip_map_b, w.table[1][so]);
            let win_adr = wwt.table_i16(mip_map_a as usize, sel_window);

            for i in 0..BLOCK_SIZE_OS {
                if fm {
                    pos = pos.wrapping_add(w.fm_ratio[so][i] as u32);
                } else {
                    pos = pos.wrapping_add(ratio_a);
                }

                if pos & !size_mask_win != 0 {
                    w.formant_mul[so] = formant_mul as u32;

                    if is_sample {
                        // One frame per grain, so the table plays through in order
                        w.frame[so] += 1;

                        if w.frame[so] > last_frame {
                            if w.sample_loop[so] < INFINITE_SAMPLELOOP {
                                w.sample_loop[so] -= 1;
                            }
                            if w.sample_loop[so] > 0 {
                                w.frame[so] = 0;
                            } else {
                                // No integrator to drain here, so the voice simply stops
                                w.done[so] = true;
                                break;
                            }
                        }

                        let f = w.frame[so] as u32;
                        w.table[0][so] = f;
                        w.table[1][so] = f;
                        wave_adr = wt_tab(mip_map_b, f);
                        wave_adr_p1 = wave_adr;
                    } else {
                        w.table[0][so] = table as u32;
                        w.table[1][so] = table_plus_one as u32;
                        wave_adr = wt_tab(mip_map_b, table as u32);
                        wave_adr_p1 = wt_tab(mip_map_b, table_plus_one as u32);
                    }

                    pos &= size_mask_win;
                }

                let win_pos = (pos >> (16 + mip_map_a)) as usize;
                let win_s_pos = ((pos >> (8 + mip_map_a)) & 0xFF) as usize;

                let f_pos = big_mul_r16(w.formant_mul[so], pos) & size_mask;

                let m_pos = (f_pos >> (16 + mip_map_b)) as usize;
                let ms_pos = ((f_pos >> (8 + mip_map_b)) & 0xFF) as usize;

                // _mm_madd_epi16 pairs summed, then the horizontal sum of the four lanes
                let mut i_wave: i32 = 0;
                let mut i_wave_p1: i32 = 0;
                let mut i_win: i32 = 0;
                let sw = &sinc_i16[ms_pos * FIRIPOL_I16_N..ms_pos * FIRIPOL_I16_N + FIRIPOL_I16_N];
                let sn =
                    &sinc_i16[win_s_pos * FIRIPOL_I16_N..win_s_pos * FIRIPOL_I16_N + FIRIPOL_I16_N];
                for j in 0..FIRIPOL_I16_N {
                    i_wave = i_wave.wrapping_add(sw[j] as i32 * wave_adr[m_pos + j] as i32);
                    i_wave_p1 =
                        i_wave_p1.wrapping_add(sw[j] as i32 * wave_adr_p1[m_pos + j] as i32);
                    i_win = i_win.wrapping_add(sn[j] as i32 * win_adr[win_pos + j] as i32);
                }

                i_win >>= 13;
                let shift = 13 + if full16 { 1 } else { 0 };
                i_wave >>= shift;
                i_wave_p1 >>= shift;

                i_wave = ((1.0f32 - f_table) * i_wave as f32 + f_table * i_wave_p1 as f32) as i32;

                if stereo {
                    let out = i_win.wrapping_mul(i_wave) >> 7;
                    self.i_output_l[i] = self.i_output_l[i]
                        .wrapping_add(out.wrapping_mul(w.gain[so][0] as i32) >> 6);
                    self.i_output_r[i] = self.i_output_r[i]
                        .wrapping_add(out.wrapping_mul(w.gain[so][1] as i32) >> 6);
                } else {
                    self.i_output_l[i] =
                        self.i_output_l[i].wrapping_add(i_win.wrapping_mul(i_wave) >> 6);
                }
            }

            w.pos[so] = pos;
        }
    }

    fn apply_filter(&mut self, ctx: &OscCtx) {
        let o = &ctx.osc;
        let storage = ctx.storage;
        let lc = o.p(WIN_LOWCUT);
        let hc = o.p(WIN_HIGHCUT);
        if !lc.deactivated {
            let pv = limit_range(o.f(WIN_LOWCUT), lc.val_min.f, lc.val_max.f);
            self.hp.coeff_hp(
                BiquadFilter::calc_omega(storage, pv as f64 / 12.0) / OSC_OVERSAMPLING as f64,
                0.707,
            );
        }
        if !hc.deactivated {
            let pv = limit_range(o.f(WIN_HIGHCUT), hc.val_min.f, hc.val_max.f);
            self.lp.coeff_lp2b(
                BiquadFilter::calc_omega(storage, pv as f64 / 12.0) / OSC_OVERSAMPLING as f64,
                0.707,
            );
        }
        let mut k = 0;
        while k < BLOCK_SIZE_OS {
            if !lc.deactivated {
                self.hp.process_block_stereo(
                    &mut self.output[k..k + BLOCK_SIZE],
                    &mut self.output_r[k..k + BLOCK_SIZE],
                );
            }
            if !hc.deactivated {
                self.lp.process_block_stereo(
                    &mut self.output[k..k + BLOCK_SIZE],
                    &mut self.output_r[k..k + BLOCK_SIZE],
                );
            }
            k += BLOCK_SIZE;
        }
    }

    /// Surge `processSamplesForDisplay` (`real == false`: formant-stretched frame, windowed,
    /// then filtered). `samples.len()` must be at most 64.
    pub fn process_samples_for_display(&mut self, ctx: &OscCtx, samples: &mut [f32], real: bool) {
        let size = samples.len();
        if real || size == 0 {
            samples.fill(0.0);
            return;
        }
        let o = &ctx.osc;
        let storage = ctx.storage;
        let formant = o.static_f(WIN_FORMANT);
        let mut new_samples = [0.0f32; 64];
        let mult = 2.0f32.powf(formant / 12.0);
        for i in 0..size.min(64) {
            let pos = i as f32 * mult;
            let mut from = pos as i32;
            let proc_ = pos - from as f32;
            from %= size as i32;
            let to = (from + 1) % size as i32;
            new_samples[i] = samples[from as usize] * (1.0 - proc_) + samples[to as usize] * proc_;
        }
        let window = clampi(o.static_i(WIN_WINDOW), 0, 8) as usize;
        let wwt = &storage.window_wt;
        let window_size = wwt.size;
        for i in 0..size.min(64) {
            samples[i] = new_samples[i];
        }
        if window_size > 0 && !wwt.i16_offsets.is_empty() && window < wwt.n_tables as usize {
            let wtab = wwt.table_i16(0, window);
            for i in 0..size {
                let mut window_pos = i as f32 / size as f32;
                window_pos *= window_size as f32;
                let v = wtab[window_pos as usize] as f32;
                samples[i] = (samples[i] as f64 * v as f64 * 0.00006103515625) as f32;
            }
        }
        let mut k = 0;
        while k < size {
            let mut block = [0.0f32; BLOCK_SIZE];
            for i in 0..BLOCK_SIZE {
                let s = i + k;
                block[i] = if s < size { samples[s] } else { 0.0 };
            }
            if !o.p(WIN_LOWCUT).deactivated {
                self.hp.process_block(&mut block);
            }
            if !o.p(WIN_HIGHCUT).deactivated {
                self.lp.process_block(&mut block);
            }
            for i in 0..BLOCK_SIZE {
                let s = i + k;
                if s < size {
                    samples[s] = block[i];
                }
            }
            k += BLOCK_SIZE;
        }
    }
}

impl Oscillator for WindowOscillator {
    fn init(&mut self, ctx: &OscCtx, _pitch: f32, is_display: bool, nonzero_init_drift: bool) {
        let storage = ctx.storage;
        let o = &ctx.osc;
        self.window = WindowState::zeroed();

        self.l_morph.set_rate(0.05);
        self.update_lagvals(ctx, true);

        self.num_unison = limit_range_i(o.static_i(WIN_UNISON_VOICES), 1, MAX_UNISON as i32 - 1);

        let wt = wt_usable(o.wavetable);
        let is_sample = wt
            .map(|w| w.flags & wtflags::IS_SAMPLE != 0)
            .unwrap_or(false);

        let mut playcount = 1;
        if is_sample {
            if o.p(WIN_UNISON_VOICES).deform_type == SAMPLE_PLAY_COUNT {
                // The parameter, not NumUnison, which this oscillator clamps to MAX_UNISON - 1
                playcount = limit_range_i(o.static_i(WIN_UNISON_VOICES), 1, MAX_UNISON as i32);
                self.num_unison = 1;
            }
            // An explicit loop flag overrides the count rather than adding to it
            if wt
                .map(|w| w.flags & wtflags::LOOP_SAMPLE != 0)
                .unwrap_or(false)
            {
                playcount = INFINITE_SAMPLELOOP;
            }
        }

        if is_display {
            self.num_unison = 1;
        }

        let out_attenuation_inv = (self.num_unison as f32).sqrt();
        self.out_attenuation = 1.0f32 / (out_attenuation_inv * 16777216.0f32);

        let wsize = storage.window_wt.size;
        let wmask = wsize.wrapping_sub(1);

        if self.num_unison == 1 {
            self.detune_bias = 1.0;
            self.detune_offset = 0.0;

            self.window.gain[0][0] = 128;
            self.window.gain[0][1] = 128; // unity gain

            if o.retrigger() || is_display {
                self.window.pos[0] = ((wsize + wsize) as u32) << 16;
            } else {
                self.window.pos[0] = ((wsize + (storage.rand() & wmask)) as u32) << 16;
            }

            self.window.drift_lfo[0].init(storage, nonzero_init_drift);
        } else {
            let n = self.num_unison;
            self.detune_bias = 2.0f32 / (n as f32 - 1.0f32);
            self.detune_offset = -1.0;

            let odd = n & 1 != 0;
            let mid = (n as f64 * 0.5 - 0.5) as f32;
            let half = n >> 1;

            for i in 0..n {
                let mut d = (i as f32 - mid).abs() / mid;
                if odd && i >= half {
                    d = -d;
                }
                if i & 1 != 0 {
                    d = -d;
                }

                let iu = i as usize;
                self.window.gain[iu][0] = clampi((128.0f32 * megapan_l(d)) as i32, 0, 255) as u8;
                self.window.gain[iu][1] = clampi((128.0f32 * megapan_r(d)) as i32, 0, 255) as u8;

                if o.retrigger() {
                    self.window.pos[iu] = ((wsize + ((wsize * i) / n)) as u32) << 16;
                } else {
                    self.window.pos[iu] = ((wsize + (storage.rand() & wmask)) as u32) << 16;
                }

                // Window has always started uni voices with non zero drift
                self.window.drift_lfo[iu].init(storage, true);
            }
        }

        // Morph is the start point offset, seeded a frame low for the first advance to cancel
        let mut start_frame = 0;
        let frames = match wt {
            Some(w) => self.source_frames(w),
            None => 0,
        };
        if is_sample && frames > 0 {
            start_frame = clampi((frames as f32 * self.l_morph.v) as i32, 0, frames - 1);
        }

        for i in 0..MAX_UNISON {
            self.window.frame[i] = start_frame - 1;
            self.window.sample_loop[i] = playcount;
            self.window.done[i] = false;
        }

        self.hp.coeff_instantize();
        self.lp.coeff_instantize();

        self.hp.coeff_hp(
            BiquadFilter::calc_omega(storage, o.static_f(WIN_LOWCUT) as f64 / 12.0)
                / OSC_OVERSAMPLING as f64,
            0.707,
        );
        self.lp.coeff_lp2b(
            BiquadFilter::calc_omega(storage, o.static_f(WIN_HIGHCUT) as f64 / 12.0)
                / OSC_OVERSAMPLING as f64,
            0.707,
        );
    }

    fn process_block(
        &mut self,
        ctx: &OscCtx,
        pitch: f32,
        drift: f32,
        stereo: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        fmdepth: f32,
    ) {
        let storage = ctx.storage;
        let o = &ctx.osc;

        self.i_output_l.fill(0);
        if stereo {
            self.i_output_r.fill(0);
        }

        self.update_lagvals(ctx, false);
        self.l_morph.process();

        let dp = o.p(WIN_UNISON_DETUNE);
        let detune: f32 = if dp.absolute {
            // See comment in ClassicOscillator
            ((dp.get_extended(o.f(WIN_UNISON_DETUNE))
                * storage.note_to_pitch_inv_ignoring_tuning(pitch.min(148.0))
                * 16.0) as f64
                / 0.9443) as f32
        } else {
            dp.get_extended(o.f(WIN_UNISON_DETUNE))
        };

        let fmstrength =
            (32.0 * core::f64::consts::PI * (fmdepth * fmdepth * fmdepth) as f64) as f32;
        let wsize = storage.window_wt.size as f32;

        for l in 0..self.num_unison as usize {
            self.window.drift_lfo[l].next(storage);
            // This original code uses note 57 as a center point with a frequency of 220.
            let f = storage.note_to_pitch(
                pitch
                    + drift * self.window.drift_lfo[l].val()
                    + detune * (self.detune_offset + self.detune_bias * l as f32),
            );
            let ratio = float2int(8.175798915f32 * 32768.0f32 * f * wsize * storage.samplerate_inv); // 0.5 for oversampling
            self.window.ratio[l] = ratio as u32;

            if let Some(master_osc) = fm {
                self.fm_depth[l].new_value(fmstrength as f64);
                for i in 0..BLOCK_SIZE_OS {
                    let fmadj = (1.0 + self.fm_depth[l].v * master_osc[i] as f64) as f32;
                    let f = storage.note_to_pitch(
                        pitch
                            + drift * self.window.drift_lfo[l].val()
                            + detune * (self.detune_offset + self.detune_bias * l as f32),
                    );
                    let ratio = float2int(
                        8.175798915f32 * 32768.0f32 * f * fmadj * wsize * storage.samplerate_inv,
                    );
                    self.window.fm_ratio[l][i] = ratio;
                    self.fm_depth[l].process();
                }
            }
        }

        // Surge spawns a Sine oscillator instead when the window table is missing; without
        // one (or without a wavetable) we output silence.
        let wwt_ok = storage.window_wt.size > 0 && !storage.window_wt.i16_offsets.is_empty();
        if let (Some(wt), true) = (wt_usable(o.wavetable), wwt_ok) {
            let is16 = wt.flags & wtflags::INT16_IS_16 != 0;
            self.process_window_oscs(ctx, wt, fm.is_some(), is16, stereo);
        }

        // int32 -> float conversion
        let scale = self.out_attenuation;
        for i in 0..BLOCK_SIZE_OS {
            self.output[i] = self.i_output_l[i] as f32 * scale;
        }
        if stereo {
            for i in 0..BLOCK_SIZE_OS {
                self.output_r[i] = self.i_output_r[i] as f32 * scale;
            }
        }

        self.apply_filter(ctx);
    }

    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output
    }
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output_r
    }
}

impl OscillatorStatics for WindowOscillator {
    fn init_ctrltypes(params: &mut [Parameter], _scene: usize, _oscnum: usize) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[WIN_MORPH].set_type_with_label(Ct::countedset_percent_extendable, "Morph");
        p[WIN_FORMANT].set_type_with_label(Ct::pitch, "Formant");
        p[WIN_WINDOW].set_type_with_label(Ct::wt2window, "Window");
        p[WIN_LOWCUT].set_type_with_label(Ct::freq_audible_deactivatable_hp, "Low Cut");
        p[WIN_HIGHCUT].set_type_with_label(Ct::freq_audible_deactivatable_lp, "High Cut");
        // Dynamic name/deactivation in Surge: see `crate::wavetable::sample_unison_name`.
        p[WIN_UNISON_DETUNE].set_type_with_label(Ct::oscspread, "Unison Detune");
        p[WIN_UNISON_VOICES].set_type_with_label(Ct::osccount_or_playcount, "Unison Voices");
    }
    fn init_default_values(params: &mut [Parameter]) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[WIN_MORPH].val.f = 0.0;
        p[WIN_FORMANT].val.f = 0.0;
        p[WIN_WINDOW].val.i = 0;
        // low cut at the bottom
        p[WIN_LOWCUT].val.f = p[WIN_LOWCUT].val_min.f;
        p[WIN_LOWCUT].deactivated = true;
        // high cut at the top
        p[WIN_HIGHCUT].val.f = p[WIN_HIGHCUT].val_max.f;
        p[WIN_HIGHCUT].deactivated = true;
        p[WIN_UNISON_DETUNE].val.f = 0.1;
        p[WIN_UNISON_VOICES].val.i = 1;
    }
    fn handle_streaming_mismatches(
        params: &mut [Parameter],
        streaming_revision: i32,
        _current: i32,
    ) {
        if streaming_revision <= 12 {
            let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
            p[WIN_LOWCUT].val.f = p[WIN_LOWCUT].val_min.f;
            p[WIN_LOWCUT].deactivated = true;
            p[WIN_HIGHCUT].val.f = p[WIN_HIGHCUT].val_max.f;
            p[WIN_HIGHCUT].deactivated = true;
        }
        if streaming_revision <= 15 && params[sid::OSC_P0 + WIN_UNISON_VOICES].val.i == 1 {
            params[sid::OSC_RETRIGGER].val.i = 1;
        }
    }
}
