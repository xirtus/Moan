// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/tape/HysteresisProcessor.h/.cpp` (Surge XT, GPL-3.0-or-later; Jatin
//! Chowdhury): 4x-oversampled tape hysteresis with smoothed drive / width / saturation, makeup
//! gain and a DC blocker.
use super::hysteresis_processing::{HysteresisProcessing, SolverType};
use crate::local_bb::biquad::BiquadFilter;
use crate::shared::oversampling::Oversampling;
use crate::shared::smoothed_value::{SmoothedLinear, SmoothedMult};
use symp_riptide_core::consts::BLOCK_SIZE;

const NUM_STEPS: i32 = 500;

pub fn calc_makeup(width: f32, sat: f32) -> f32 {
    (1.0 + 0.6 * width) / (0.5 + 1.5 * (1.0 - sat))
}

pub struct HysteresisProcessor {
    drive: SmoothedLinear,
    width: SmoothedLinear,
    sat: SmoothedLinear,
    makeup: SmoothedMult,
    h_procs: [HysteresisProcessing; 2],
    /// `None` = an out-of-range solver id (signal passes the oversampler unprocessed).
    solver: Option<SolverType>,
    os: Oversampling<2>,
    dc_blocker: BiquadFilter,
}

impl Default for HysteresisProcessor {
    fn default() -> Self {
        Self::new()
    }
}

impl HysteresisProcessor {
    pub fn new() -> Self {
        HysteresisProcessor {
            drive: SmoothedLinear::default(),
            width: SmoothedLinear::default(),
            sat: SmoothedLinear::default(),
            makeup: SmoothedMult::default(),
            h_procs: [HysteresisProcessing::default(); 2],
            // upstream leaves `solver` uninitialised until set_solver(); TapeEffect always sets it
            solver: Some(SolverType::Rk4),
            os: Oversampling::new(),
            dc_blocker: BiquadFilter::new(),
        }
    }

    pub fn reset(&mut self, sample_rate: f64) {
        self.drive.reset(NUM_STEPS);
        self.width.reset(NUM_STEPS);
        self.sat.reset(NUM_STEPS);
        self.makeup.reset(NUM_STEPS);
        self.os.reset();

        self.dc_blocker.suspend();
        // (sic) omega = 35 / fs, without the 2 pi, as upstream
        self.dc_blocker
            .coeff_hp((35.0f32 as f64) / sample_rate, 0.707);
        self.dc_blocker.coeff_instantize();

        for h in self.h_procs.iter_mut() {
            h.set_sample_rate(sample_rate);
            h.reset();
        }
    }

    pub fn set_params(&mut self, drive_val: f32, sat_val: f32, bias_val: f32) {
        let width_val = 1.0 - bias_val;
        let makeup_val = calc_makeup(width_val, sat_val);
        self.drive.set_target_value(drive_val);
        self.sat.set_target_value(sat_val);
        self.width.set_target_value(width_val);
        self.makeup.set_target_value(makeup_val);
    }

    pub fn set_solver(&mut self, new_solver: i32) {
        self.solver = SolverType::from_i32(new_solver);
    }

    pub fn process_block(&mut self, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        let needs_smoothing =
            self.drive.is_smoothing() || self.width.is_smoothing() || self.sat.is_smoothing();

        self.os.upsample(l, r);
        const UP: usize = Oversampling::<2>::UP_BLOCK_SIZE;

        let mut left_d = [0.0f64; UP];
        let mut right_d = [0.0f64; UP];
        for i in 0..UP {
            left_d[i] = self.os.left_up[i] as f64;
            right_d[i] = self.os.right_up[i] as f64;
        }

        if let Some(solver) = self.solver {
            for samp in 0..UP {
                if needs_smoothing {
                    let cur_drive = self.drive.get_next_value();
                    let cur_sat = self.sat.get_next_value();
                    let cur_width = self.width.get_next_value();
                    let cur_makeup = self.makeup.get_next_value() as f64;
                    for h in self.h_procs.iter_mut() {
                        h.cook(cur_drive, cur_width, cur_sat, false);
                    }
                    left_d[samp] = self.h_procs[0].process(solver, left_d[samp]) * cur_makeup;
                    right_d[samp] = self.h_procs[1].process(solver, right_d[samp]) * cur_makeup;
                } else {
                    let cur_makeup = self.makeup.get_next_value() as f64;
                    left_d[samp] = self.h_procs[0].process(solver, left_d[samp]) * cur_makeup;
                    right_d[samp] = self.h_procs[1].process(solver, right_d[samp]) * cur_makeup;
                }
            }
        }

        for i in 0..UP {
            self.os.left_up[i] = left_d[i] as f32;
            self.os.right_up[i] = right_d[i] as f32;
        }

        self.os.downsample(l, r);
        self.dc_blocker.process_block_stereo(l, r);
    }
}
