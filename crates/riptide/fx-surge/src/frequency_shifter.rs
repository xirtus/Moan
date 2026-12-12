// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/FrequencyShifterEffect.{h,cpp}`.
//! Copyright the Surge Synth Team; Vember Audio / Claes Johanson (pre-2018).
//!
//! Parameter groups: Shift (0-1), Delay (2-3), Output (4).

use alloc::boxed::Box;
use alloc::vec;
use core::f64::consts::PI;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx, MAX_DELAY_LENGTH};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use crate::local_bb::halfrate::HalfRateFilter;
use crate::local_bb::lipol::{Lag, Lipol, LipolPsBlock};
use crate::local_bb::osc::SurgeQuadrOsc;
use crate::local_bb::waveshapers::WsTables;

pub const FREQ_SHIFT: usize = 0;
pub const FREQ_RMULT: usize = 1;
pub const FREQ_DELAY: usize = 2;
pub const FREQ_FEEDBACK: usize = 3;
pub const FREQ_MIX: usize = 4;

pub struct FrequencyShifterEffect {
    fr: HalfRateFilter,
    fi: HalfRateFilter,
    mix: LipolPsBlock,
    feedback: Lipol<true>,
    time: Lag<true>,
    #[allow(dead_code)]
    shift_l: Lag<true>,
    #[allow(dead_code)]
    shift_r: Lag<true>,
    inithadtempo: bool,
    buffer: [Box<[f32]>; 2],
    wpos: usize,
    o1l: SurgeQuadrOsc,
    o2l: SurgeQuadrOsc,
    o1r: SurgeQuadrOsc,
    o2r: SurgeQuadrOsc,
    ringout_time: i32,
    ringout: i32,
    tables: Box<WsTables>,
    pending_init: bool,
}

impl FrequencyShifterEffect {
    pub fn new(_storage: &Storage) -> Self {
        Self {
            fr: HalfRateFilter::new(6, true),
            fi: HalfRateFilter::new(6, true),
            mix: LipolPsBlock::new(),
            feedback: Lipol::new(),
            time: Lag::new(0.0001),
            shift_l: Lag::new(0.01),
            shift_r: Lag::new(0.01),
            inithadtempo: false,
            buffer: [
                vec![0.0f32; MAX_DELAY_LENGTH].into_boxed_slice(),
                vec![0.0f32; MAX_DELAY_LENGTH].into_boxed_slice(),
            ],
            wpos: 0,
            o1l: SurgeQuadrOsc::new(),
            o2l: SurgeQuadrOsc::new(),
            o1r: SurgeQuadrOsc::new(),
            o2r: SurgeQuadrOsc::new(),
            ringout_time: 0,
            ringout: 0,
            tables: WsTables::new_boxed(),
            pending_init: false,
        }
    }

    fn setvars(&mut self, ctx: &FxCtx, mut init: bool) {
        let s = ctx.storage;
        let fx = &ctx.fx;
        if !self.inithadtempo && s.temposyncratio_inv != 0.0 {
            init = true;
            self.inithadtempo = true;
        }

        self.feedback.new_value(amp_to_linear(fx.f(FREQ_FEEDBACK)));

        let ts = if fx.p(FREQ_DELAY).temposync {
            s.temposyncratio_inv
        } else {
            1.0
        };
        let dv = if init {
            fx.p(FREQ_DELAY).val.f
        } else {
            fx.f(FREQ_DELAY)
        };
        self.time.new_value(
            ts * s.samplerate * s.note_to_pitch_ignoring_tuning(12.0 * dv) - FIROFFSET as f32,
        );
        self.mix.set_target_smoothed(fx.f(FREQ_MIX));

        // TODO XT2 (upstream): this should use get_extended() for a 10..1000 Hz range; the
        // current behaviour (x100 range) is kept for patch compatibility.
        let shift = fx.f(FREQ_SHIFT) as f64
            * if fx.p(FREQ_SHIFT).extend_range {
                1000.0
            } else {
                10.0
            };
        let mut omega = shift * PI * 2.0 * s.dsamplerate_inv;
        self.o1l.set_rate((PI * 0.5 - omega.min(0.0)) as f32);
        self.o2l.set_rate((PI * 0.5 + omega.max(0.0)) as f32);

        // phase lock oscillators
        if fx.f(FREQ_RMULT) == 1.0 {
            let a = 0.01f64;
            self.o1r.r = (a * self.o1l.r as f64 + (1.0 - a) * self.o1r.r as f64) as f32;
            self.o1r.i = (a * self.o1l.i as f64 + (1.0 - a) * self.o1r.i as f64) as f32;
            self.o2r.r = (a * self.o2l.r as f64 + (1.0 - a) * self.o2r.r as f64) as f32;
            self.o2r.i = (a * self.o2l.i as f64 + (1.0 - a) * self.o2r.i as f64) as f32;
        } else {
            omega *= fx.f(FREQ_RMULT) as f64;
        }
        self.o1r.set_rate((PI * 0.5 - omega.min(0.0)) as f32);
        self.o2r.set_rate((PI * 0.5 + omega.max(0.0)) as f32);

        let db96 = 10.0f32.powf(0.05 * -96.0);
        let maxfb = db96.max(self.feedback.v);
        if maxfb < 1.0 {
            let f = BLOCK_SIZE_INV * self.time.v * (1.0 + db96.ln() / maxfb.ln());
            self.ringout_time = f as i32;
        } else {
            self.ringout_time = -1;
            self.ringout = 0;
        }
    }
}

impl Effect for FrequencyShifterEffect {
    fn init(&mut self, ctx: &FxCtx) {
        for b in self.buffer.iter_mut() {
            b.fill(0.0);
        }
        self.wpos = 0;
        self.fr.reset();
        self.fi.reset();
        self.ringout = 10000000;
        // See upstream issue #1444
        self.inithadtempo = ctx.storage.temposyncratio_inv != 0.0;
        self.setvars(ctx, true);
        self.inithadtempo = ctx.storage.temposyncratio_inv != 0.0;
    }

    fn process(
        &mut self,
        ctx: &FxCtx,
        data_l: &mut [f32; BLOCK_SIZE],
        data_r: &mut [f32; BLOCK_SIZE],
    ) {
        if self.pending_init {
            self.pending_init = false;
            self.init(ctx);
            self.ringout = 10000000;
        }
        self.setvars(ctx, false);
        let sinc1x = &ctx.storage.sinc.sinctable1x;
        const MASK: i32 = MAX_DELAY_LENGTH as i32 - 1;

        let mut l = [0.0f32; BLOCK_SIZE];
        let mut r = [0.0f32; BLOCK_SIZE];
        let mut li = [0.0f32; BLOCK_SIZE];
        let mut ri = [0.0f32; BLOCK_SIZE];
        let mut lr = [0.0f32; BLOCK_SIZE];
        let mut rr = [0.0f32; BLOCK_SIZE];

        for k in 0..BLOCK_SIZE {
            self.time.process();
            let i_dtime = ((FIRIPOL_N + BLOCK_SIZE) as i32)
                .max((self.time.v as i32).min((MAX_DELAY_LENGTH - FIRIPOL_N - 1) as i32));
            let rp = self.wpos as i32 - i_dtime + k as i32;
            let sinc = FIRIPOL_N as i32
                * limit_range_i(
                    (FIRIPOL_M as f32 * ((i_dtime + 1) as f32 - self.time.v)) as i32,
                    0,
                    FIRIPOL_M as i32 - 1,
                );
            l[k] = 0.0;
            r[k] = 0.0;
            for i in 0..FIRIPOL_N as i32 {
                let idx = ((rp - i) & MASK) as usize;
                let c = sinc1x[(sinc + FIRIPOL_N as i32 - i) as usize];
                l[k] += self.buffer[0][idx] * c;
                r[k] += self.buffer[1][idx] * c;
            }
            // do freqshift (part I)
            self.o1l.process();
            lr[k] = l[k] * self.o1l.r;
            li[k] = l[k] * self.o1l.i;
            self.o1r.process();
            rr[k] = r[k] * self.o1r.r;
            ri[k] = r[k] * self.o1r.i;
        }

        self.fr.process_block(&mut lr, &mut rr, BLOCK_SIZE);
        self.fi.process_block(&mut li, &mut ri, BLOCK_SIZE);

        for k in 0..BLOCK_SIZE {
            self.o2l.process();
            lr[k] *= self.o2l.r;
            li[k] *= self.o2l.i;
            self.o2r.process();
            rr[k] *= self.o2r.r;
            ri[k] *= self.o2r.i;

            l[k] = 2.0 * (lr[k] + li[k]);
            r[k] = 2.0 * (rr[k] + ri[k]);

            let wp = (self.wpos + k) & (MAX_DELAY_LENGTH - 1);
            self.feedback.process();
            self.buffer[0][wp] =
                data_l[k] + self.tables.lookup_soft((l[k] * self.feedback.v) as f64) as f32;
            self.buffer[1][wp] =
                data_r[k] + self.tables.lookup_soft((r[k] * self.feedback.v) as f64) as f32;
        }

        self.mix.fade_2_blocks_inplace(data_l, &l, data_r, &r);

        self.wpos += BLOCK_SIZE;
        self.wpos &= MAX_DELAY_LENGTH - 1;
    }

    fn suspend(&mut self) {
        // Upstream: init(); ringout = 10000000.
        self.pending_init = true;
        self.ringout = 10000000;
    }

    fn get_ringout_decay(&self) -> i32 {
        self.ringout_time
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}

impl EffectStatics for FrequencyShifterEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[FREQ_SHIFT].set_type_with_label(Ct::freq_shift, "Left");
        p[FREQ_RMULT].set_type_with_label(Ct::percent_bipolar, "Right");
        p[FREQ_DELAY].set_type_with_label(Ct::envtime, "Time");
        p[FREQ_FEEDBACK].set_type_with_label(Ct::percent, "Feedback");
        p[FREQ_MIX].set_type_with_label(Ct::percent, "Mix");
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[FREQ_SHIFT].val.f = 0.0;
        p[FREQ_RMULT].val.f = 1.0;
        p[FREQ_DELAY].val.f = p[FREQ_DELAY].val_min.f;
        p[FREQ_FEEDBACK].val.f = 0.0;
        p[FREQ_MIX].val.f = 1.0;
    }
}
