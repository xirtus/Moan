// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/tape/LossFilter.h/.cpp` (Surge XT, GPL-3.0-or-later; Jatin Chowdhury).
//!
//! Filter for the playhead loss characteristics of an analog tape machine: tape speed (HF loss
//! and head bump), tape-head spacing (HF loss), playhead gap (HF loss and head bump) and tape
//! thickness (HF loss). A frequency-sampled FIR plus a peaking "head bump" biquad; FIR changes
//! cross-fade over 1024 samples between two filters.
//!
//! Faithful quirks kept: `calcCoefs` accumulates into the time-domain coefficients (`+=`)
//! without clearing them first, and element 0 is never written, exactly as upstream.
use crate::local_bb::biquad::BiquadFilter;
use crate::shared::fir_filter::FirFilter;
use alloc::vec::Vec;
#[allow(unused_imports)]
use symp_riptide_core::util::*;
use symp_riptide_core::{consts::BLOCK_SIZE, Storage};

const FADE_LENGTH: i32 = 1024;
const PI: f64 = core::f64::consts::PI;

pub struct LossFilter {
    filters: [FirFilter; 2],
    bump_filter: BiquadFilter,
    active_filter: usize,
    fade_count: i32,
    fade_buffer_l: [f32; BLOCK_SIZE],
    fade_buffer_r: [f32; BLOCK_SIZE],
    cur_speed: f32,
    prev_speed: f32,
    cur_spacing: f32,
    prev_spacing: f32,
    cur_thick: f32,
    prev_thick: f32,
    cur_gap: f32,
    prev_gap: f32,
    fs: f32,
    fs_factor: f32,
    bin_width: f32,
    order: usize,
    cur_order: usize,
    current_coefs: Vec<f32>,
    h_coefs: Vec<f32>,
}

impl LossFilter {
    pub fn new(storage: &Storage, order: usize) -> Self {
        let mut bump_filter = BiquadFilter::new();
        bump_filter.suspend();
        bump_filter.coeff_peak_eq(
            storage,
            BiquadFilter::calc_omega_from_hz(storage, 100.0),
            0.5,
            0.0,
        );
        bump_filter.coeff_instantize();
        LossFilter {
            filters: [FirFilter::new(1), FirFilter::new(1)],
            bump_filter,
            active_filter: 0,
            fade_count: 0,
            fade_buffer_l: [0.0; BLOCK_SIZE],
            fade_buffer_r: [0.0; BLOCK_SIZE],
            cur_speed: 0.0,
            prev_speed: 0.0,
            cur_spacing: 0.0,
            prev_spacing: 0.0,
            cur_thick: 0.0,
            prev_thick: 0.0,
            cur_gap: 0.0,
            prev_gap: 0.0,
            // (sic) `float binWidth = fs = 100.0f;` leaves fs at 100 until prepare()
            fs: 100.0,
            fs_factor: 1.0,
            bin_width: 100.0,
            order,
            cur_order: 0,
            current_coefs: Vec::new(),
            h_coefs: Vec::new(),
        }
    }

    pub fn prepare(&mut self, storage: &Storage, sample_rate: f32, _block_size: usize) {
        self.fs = sample_rate;
        self.fs_factor = self.fs / 44100.0;
        self.cur_order = (self.order as f32 * self.fs_factor) as i32 as usize;
        self.current_coefs.resize(self.cur_order, 0.0);
        self.h_coefs.resize(self.cur_order, 0.0);
        self.set_params(30.0, 0.1, 1.0, 0.1);

        self.calc_coefs(storage);
        for f in self.filters.iter_mut() {
            *f = FirFilter::new(self.cur_order);
            f.reset();
            f.set_coefs(&self.current_coefs);
        }

        // initialise parameters
        self.prev_speed = self.cur_speed;
        self.prev_spacing = self.cur_spacing;
        self.prev_gap = self.cur_gap;
        self.prev_thick = self.cur_thick;
    }

    fn calc_head_bump_filter(
        storage: &Storage,
        speed_ips: f32,
        gap_meters: f32,
        filter: &mut BiquadFilter,
    ) {
        let bump_freq = speed_ips * 0.0254 / (gap_meters * 500.0);
        let gain = (1.5 * (1000.0 - (bump_freq - 100.0).abs()) / 100.0).max(1.0f32);
        let gain_db = 20.0 * (gain as f64).log10();
        filter.coeff_peak_eq(
            storage,
            BiquadFilter::calc_omega_from_hz(storage, bump_freq as f64),
            0.5,
            gain_db,
        );
    }

    pub fn set_params(&mut self, speed: f32, spacing: f32, gap: f32, thick: f32) {
        self.cur_speed = speed;
        self.cur_spacing = spacing;
        self.cur_gap = gap;
        self.cur_thick = thick;
    }

    fn calc_coefs(&mut self, storage: &Storage) {
        let n_ord = self.cur_order;
        // Set freq domain multipliers
        self.bin_width = self.fs / n_ord as f32;
        for k in 0..n_ord / 2 {
            let freq = k as f32 * self.bin_width;
            let wave_number =
                2.0f32 as f64 * PI * (freq.max(20.0) as f64) / ((self.cur_speed * 0.0254) as f64);
            let thick_times_k = wave_number * ((self.cur_thick * 1.0e-6f32) as f64);
            let k_gap_over_two = wave_number * ((self.cur_gap * 1.0e-6f32) as f64) / 2.0;
            let mut hk = (-wave_number * ((self.cur_spacing * 1.0e-6f32) as f64)).exp() as f32; // spacing loss
            hk = (hk as f64 * ((1.0 - (-thick_times_k).exp()) / thick_times_k)) as f32; // thickness loss
            hk = (hk as f64 * (k_gap_over_two.sin() / k_gap_over_two)) as f32; // gap loss
            self.h_coefs[k] = hk;
            self.h_coefs[n_ord - k - 1] = hk;
        }

        // Create time domain filter signal
        for n in 0..n_ord / 2 {
            let idx = n_ord / 2 + n;
            for k in 0..n_ord {
                let c = (2.0f32 as f64 * PI * (k as f32) as f64 * (n as f32) as f64
                    / (n_ord as f32) as f64)
                    .cos();
                self.current_coefs[idx] =
                    (self.current_coefs[idx] as f64 + self.h_coefs[k] as f64 * c) as f32;
            }
            self.current_coefs[idx] /= n_ord as f32;
            self.current_coefs[n_ord / 2 - n] = self.current_coefs[idx];
        }

        // compute head bump filters
        Self::calc_head_bump_filter(
            storage,
            self.cur_speed,
            self.cur_gap * 1.0e-6,
            &mut self.bump_filter,
        );
    }

    pub fn process(
        &mut self,
        storage: &Storage,
        l: &mut [f32; BLOCK_SIZE],
        r: &mut [f32; BLOCK_SIZE],
    ) {
        if (self.cur_speed != self.prev_speed
            || self.cur_spacing != self.prev_spacing
            || self.cur_thick != self.prev_thick
            || self.cur_gap != self.prev_gap)
            && self.fade_count == 0
        {
            self.calc_coefs(storage);
            let inactive = 1 - self.active_filter;
            self.filters[inactive].set_coefs(&self.current_coefs);
            self.fade_count = FADE_LENGTH;
            self.prev_speed = self.cur_speed;
            self.prev_spacing = self.cur_spacing;
            self.prev_thick = self.cur_thick;
            self.prev_gap = self.cur_gap;
        }

        let inactive = 1 - self.active_filter;
        if self.fade_count > 0 {
            self.fade_buffer_l = *l;
            self.fade_buffer_r = *r;
        } else {
            self.filters[inactive].process_bypassed(l, r, BLOCK_SIZE);
        }

        // normal processing here...
        self.filters[self.active_filter].process(l, r, BLOCK_SIZE);

        if self.fade_count > 0 {
            self.filters[inactive].process(
                &mut self.fade_buffer_l,
                &mut self.fade_buffer_r,
                BLOCK_SIZE,
            );

            // fade between buffers
            let start_gain = self.fade_count as f32 / FADE_LENGTH as f32;
            let samples_to_fade = self.fade_count.min(BLOCK_SIZE as i32);
            self.fade_count -= samples_to_fade;
            let end_gain = self.fade_count as f32 / FADE_LENGTH as f32;
            let increment = (end_gain - start_gain) / BLOCK_SIZE as f32;

            let mut cur_gain = start_gain;
            let mut fade_gain = 1.0 - start_gain;
            for i in 0..BLOCK_SIZE {
                l[i] = l[i] * cur_gain + self.fade_buffer_l[i] * fade_gain;
                r[i] = r[i] * cur_gain + self.fade_buffer_r[i] * fade_gain;
                cur_gain += increment;
                fade_gain = 1.0 - cur_gain;
            }

            if self.fade_count == 0 {
                self.active_filter = inactive;
            }
        }

        self.bump_filter.process_block_stereo(l, r);
    }
}
