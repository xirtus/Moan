// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/StepLFO.h` (plus the `Transport` struct it reads from
//! `modulators/Transport.h`) (Copyright 2023 Paul Walker and the Surge Synth Team, various
//! authors; GPL-3.0-or-later).
//!
//! The C++ holds pointers to its tuning provider, step `Storage` and `Transport`; here they are
//! passed per call. The tuning provider is anything implementing [`TuningProvider`] (12-TET
//! `note_to_pitch`), e.g. [`crate::storage::Storage`].

use super::rng::SurgeRng;
#[allow(unused_imports)]
use crate::util::*;

/// What StepLFO needs of `tables::EqualTuningProvider`.
pub trait TuningProvider {
    /// note is float offset from note 69 / A440; return is 2^(note / 12)
    fn note_to_pitch(&self, note: f32) -> f32;
}

impl TuningProvider for crate::storage::Storage {
    #[inline]
    fn note_to_pitch(&self, note: f32) -> f32 {
        self.note_to_pitch_ignoring_tuning(note)
    }
}

/// sst `modulators::Transport`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transport {
    pub signature_numerator: u16,
    pub signature_denominator: u16,
    pub status: u32,
    pub tempo: f64,
    /// hostTimeInBeats is the time from the host. When playing is stopped it will freeze.
    /// timeInBeats is an internal counter which will synch with the host when playing but will
    /// continue to advance at tempo when stopped.
    pub host_time_in_beats: f64,
    pub time_in_beats: f64,
    pub last_bar_start_in_beats: f64,
    pub host_time_in_seconds: f64,
    pub time_in_seconds: f64,
}

impl Transport {
    pub const STOPPED: u32 = 0;
    pub const PLAYING: u32 = 1 << 1;
    pub const RECORDING: u32 = 1 << 2;
    pub const LOOPING: u32 = 1 << 3;
}

impl Default for Transport {
    fn default() -> Self {
        Self {
            signature_numerator: 4,
            signature_denominator: 4,
            status: Self::STOPPED,
            tempo: 120.0,
            host_time_in_beats: 0.0,
            time_in_beats: 0.0,
            last_bar_start_in_beats: 0.0,
            host_time_in_seconds: 0.0,
            time_in_seconds: 0.0,
        }
    }
}

/// `StepLFO::Storage`: the step values and settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Storage {
    pub data: [f32; Storage::STEP_LFO_STEPS],
    pub repeat: i16,
    pub smooth: f32,
    pub rate_is_for_single_step: bool,
}
pub type StepLfoStorage = Storage;

impl Storage {
    pub const STEP_LFO_STEPS: usize = 32;
}

impl Default for Storage {
    fn default() -> Self {
        Self {
            data: [0.0; Self::STEP_LFO_STEPS],
            repeat: 16,
            smooth: 0.0,
            rate_is_for_single_step: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct StepLFO<const BLOCK_SIZE: usize> {
    pub output: f32,
    pub phase: f64,

    pub lrate: f32,
    pub ts_val: f64,

    state: i64,
    #[allow(dead_code)]
    state_tminus1: i64,
    phase_inc: f64,
    wf_history: [f32; 4],
    #[allow(dead_code)]
    ratemult: f32,
    #[allow(dead_code)]
    shuffle_id: i32,
    #[allow(dead_code)]
    prior_rate: f32,
    assigned: bool,

    samplerate: f64,
    samplerate_inv: f64,
}

impl<const BLOCK_SIZE: usize> Default for StepLFO<BLOCK_SIZE> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const BLOCK_SIZE: usize> StepLFO<BLOCK_SIZE> {
    pub fn new() -> Self {
        Self {
            output: 0.0,
            phase: 0.0,
            lrate: -10000.0,
            ts_val: 0.0,
            state: 0,
            state_tminus1: 0,
            phase_inc: 0.0,
            wf_history: [0.0; 4],
            ratemult: 1.0,
            shuffle_id: 0,
            prior_rate: -1000.0,
            assigned: false,
            samplerate: 1.0,
            samplerate_inv: 1.0,
        }
    }

    pub fn assign<T: TuningProvider>(
        &mut self,
        tuning: &T,
        s: &Storage,
        rate: f32,
        td: Option<&Transport>,
        _rng: &SurgeRng,
        tempo_sync: bool,
    ) {
        self.assigned = true;
        self.state = 0;
        self.output = 0.0;
        self.phase = 0.0;
        self.ratemult = 1.0;
        self.shuffle_id = 0;

        // Upstream keeps two disabled (`if (false)`) trigger-mode branches here: a free-running
        // random start phase (triggerMode == 2) and a songpos-synced phase (triggerMode == 1).

        // move state one step ahead to reflect the lag in the interpolation
        let repeat = (s.repeat as i64).max(1);
        self.state = (self.state + 1) % repeat;
        for i in 0..4 {
            self.wf_history[i as usize] =
                s.data[(((self.state + repeat - i) % repeat) & 0x1f) as usize];
        }

        self.update_phase_increment(tuning, s, rate, td, tempo_sync);
    }

    pub fn update_phase_increment<T: TuningProvider>(
        &mut self,
        tuning: &T,
        s: &Storage,
        rate: f32,
        td: Option<&Transport>,
        tempo_sync: bool,
    ) {
        let steps = if s.rate_is_for_single_step {
            1.0
        } else {
            s.repeat as f64
        };
        match td {
            Some(td) if tempo_sync => {
                // Temposync rates change less often and need full
                // double precision to avoid drift fo things like
                // 5 minute voices and the like.
                if self.lrate != rate {
                    self.ts_val = 2.0f64.powf(rate as f64);
                }
                self.lrate = rate;
                self.phase_inc = BLOCK_SIZE as f64
                    * self.ts_val
                    * self.samplerate_inv
                    * steps
                    * td.tempo
                    * (1.0 / 120.0);
            }
            _ => {
                // size_t * float is evaluated in float upstream
                self.phase_inc = (BLOCK_SIZE as f32 * tuning.note_to_pitch(12.0 * rate)) as f64
                    * self.samplerate_inv
                    * steps;
            }
        }
    }

    pub fn set_sample_rate(&mut self, sr: f64, sri: f64) {
        self.samplerate = sr;
        self.samplerate_inv = sri;
    }

    pub fn retrigger(&mut self, s: &Storage) {
        self.state = 0;
        self.phase = 0.0;

        // Again a 1 step lag in interpolation
        let repeat = (s.repeat as i64).max(1);
        self.state = (self.state + 1) % repeat;
        for i in 0..4 {
            self.wf_history[i as usize] =
                s.data[(((self.state + repeat - i) % repeat) & 0x1f) as usize];
        }
    }

    pub fn set_phase_to(&mut self, s: &Storage, step: i32, ph: f32) {
        if !self.assigned || s.repeat <= 0 {
            return;
        }
        let repeat = s.repeat as i64;

        self.state = ((step as i64 % repeat) + repeat) % repeat;
        self.phase = ph.clamp(0.0, 1.0) as f64;

        // match the 1-step interpolation lag applied in assign/retrigger
        self.state = (self.state + 1) % repeat;
        for i in 0..4 {
            self.wf_history[i as usize] =
                s.data[(((self.state + repeat - i) % repeat) & 0x1f) as usize];
        }

        self.output = Self::lfo_ipol(
            &self.wf_history,
            self.phase as f32,
            s.smooth,
            (self.state & 1) as i32,
        )
        .clamp(-1.0, 1.0);
    }

    /// Advance one block. `_trigger_mode` and `_samples` are unused upstream as well.
    pub fn process<T: TuningProvider>(
        &mut self,
        tuning: &T,
        s: &Storage,
        td: Option<&Transport>,
        rate: f32,
        _trigger_mode: i32,
        ts: bool,
        one_shot: bool,
        _samples: i32,
    ) {
        if !self.assigned {
            return;
        }
        self.phase += self.phase_inc;
        while self.phase > 1.0 {
            self.state += 1;

            if one_shot {
                self.state = (s.repeat as i64 - 1).min(self.state);
            } else if self.state >= s.repeat as i64 {
                self.state = 0;
            }
            self.phase -= 1.0;

            self.wf_history[3] = self.wf_history[2];
            self.wf_history[2] = self.wf_history[1];
            self.wf_history[1] = self.wf_history[0];
            self.wf_history[0] =
                s.data[(self.state & (Storage::STEP_LFO_STEPS as i64 - 1)) as usize];
        }

        self.update_phase_increment(tuning, s, rate, td, ts);
        self.output = Self::lfo_ipol(
            &self.wf_history,
            self.phase as f32,
            s.smooth,
            (self.state & 1) as i32,
        )
        .clamp(-1.0, 1.0);
    }

    #[allow(non_snake_case)]
    #[inline]
    pub fn QuadraticBSpline(y0: f32, y1: f32, y2: f32, mu: f32) -> f32 {
        0.5 * (y2 * (mu * mu)
            + y1 * (-2.0 * mu * mu + 2.0 * mu + 1.0)
            + y0 * (mu * mu - 2.0 * mu + 1.0))
    }

    pub fn lfo_ipol(wf_history: &[f32; 4], phase: f32, smooth: f32, _odd: i32) -> f32 {
        let df = smooth * 0.5;
        let iout: f32;

        if df > 0.5 {
            let linear = if phase > 0.5 {
                let ph = phase - 0.5;
                (1.0 - ph) * wf_history[1] + ph * wf_history[0]
            } else {
                let ph = phase + 0.5;
                (1.0 - ph) * wf_history[2] + ph * wf_history[1]
            };

            let qbs = Self::QuadraticBSpline(wf_history[2], wf_history[1], wf_history[0], phase);

            iout = (2.0 - 2.0 * df) * linear + (2.0 * df - 1.0) * qbs;
        } else if df > -0.0001 {
            if phase > 0.5 {
                let mut cf = 0.5 - (phase - 1.0) / (2.0 * df + 0.00001);
                cf = 0.0f32.max(cf.min(1.0));
                iout = (1.0 - cf) * wf_history[0] + cf * wf_history[1];
            } else {
                let mut cf = 0.5 - phase / (2.0 * df + 0.00001);
                cf = 0.0f32.max(cf.min(1.0));
                iout = (1.0 - cf) * wf_history[1] + cf * wf_history[2];
            }
        } else if df > -0.5 {
            let cf = 0.0f32.max(((1.0 - phase) / (-2.0 * df + 0.00001)).min(1.0));
            iout = (1.0 - cf) * 0.0 + cf * wf_history[1];
        } else {
            let cf = 0.0f32.max((phase / (2.0 + 2.0 * df + 0.00001)).min(1.0));
            iout = (1.0 - cf) * wf_history[1] + cf * 0.0;
        }
        iout
    }

    pub fn get_current_step(&self, s: &Storage) -> i64 {
        let mut res = self.state - 1;
        if res < 0 {
            res = s.repeat as i64 - 1;
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BLOCK_SIZE as BS;

    #[test]
    fn steps_through_values() {
        for srhz in [44100.0f64, 48000.0, 96000.0] {
            let st = *crate::storage::Storage::new(srhz as f32);
            let mut s = Storage::default();
            s.repeat = 8;
            for i in 0..8 {
                s.data[i] = i as f32 / 8.0 - 0.5;
            }
            let rng = SurgeRng::new(3);
            let mut lfo = StepLFO::<BS>::new();
            lfo.set_sample_rate(srhz, 1.0 / srhz);
            // rate 0 -> note_to_pitch(0) = 1: a full 8-step cycle per second
            lfo.assign(&st, &s, 0.0, None, &rng, false);
            let nblocks = (srhz / BS as f64) as usize;
            let mut seen = [false; 8];
            let mut steps_changed = 0;
            let mut last_step = lfo.get_current_step(&s);
            for _ in 0..nblocks {
                lfo.process(&st, &s, None, 0.0, 0, false, false, BS as i32);
                assert!(lfo.output.is_finite() && lfo.output.abs() <= 1.0);
                // smooth 0: output is the held step value (one step lag)
                let cs = lfo.get_current_step(&s);
                if cs != last_step {
                    steps_changed += 1;
                    last_step = cs;
                }
                for (i, v) in s.data[..8].iter().enumerate() {
                    if (lfo.output - v).abs() < 1e-6 {
                        seen[i] = true;
                    }
                }
            }
            assert!(seen.iter().all(|x| *x), "{seen:?}");
            assert!((7..=9).contains(&steps_changed), "{steps_changed}");

            // tempo sync: rate 0 at 120 bpm == same speed
            let td = Transport::default();
            let mut l2 = StepLFO::<BS>::new();
            l2.set_sample_rate(srhz, 1.0 / srhz);
            l2.assign(&st, &s, 0.0, Some(&td), &rng, true);
            assert!((l2.phase_inc - lfo.phase_inc).abs() < 1e-6 * lfo.phase_inc);
        }
    }

    #[test]
    fn smooth_interpolation_bounded() {
        let st = *crate::storage::Storage::new(48000.0);
        let rng = SurgeRng::new(3);
        for smooth in [-1.0f32, -0.6, -0.2, 0.0, 0.4, 1.0] {
            let mut s = Storage::default();
            for i in 0..32 {
                s.data[i] = if i % 2 == 0 { 1.0 } else { -1.0 };
            }
            s.smooth = smooth;
            let mut lfo = StepLFO::<BS>::new();
            lfo.set_sample_rate(48000.0, 1.0 / 48000.0);
            lfo.assign(&st, &s, 2.0, None, &rng, false);
            for _ in 0..5000 {
                lfo.process(&st, &s, None, 2.0, 0, false, false, BS as i32);
                assert!(lfo.output.is_finite() && lfo.output.abs() <= 1.0);
            }
        }
    }
}
