// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Slew2: port of `libs/airwindows/src/{Slew2.h, Slew2.cpp, Slew2Proc.cpp}` as shipped in Surge XT.
//! Airwindows is Copyright (c) Chris Johnson (MIT licence, see NOTICE.md); the Surge
//! adaptation is Copyright the Surge Synth Team (GPL-3.0-or-later).
//! Mechanically translated from the clang AST by `tools/transpile.py`: same arithmetic,
//! same evaluation order, `long double` as `f64`. Do not hand-edit; regenerate instead.
#![allow(
    clippy::all,
    unused_parens,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_braces,
    non_snake_case,
    unreachable_code,
    dead_code,
    unused_labels,
    non_upper_case_globals,
    unused_imports
)]
use crate::base::*;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

fn pinParameter(mut data: f32) -> f32 {
    if (data < 0_f32) {
        return 0_f32;
    }
    if (data > 1_f32) {
        return 1_f32;
    }
    return data;
}

pub const NUM_PARAMETERS: usize = 1;

pub struct Slew2 {
    pub base: AwBase,
    LataLast3Sample: f64,
    LataLast2Sample: f64,
    LataLast1Sample: f64,
    LataHalfwaySample: f64,
    LataHalfDrySample: f64,
    LataHalfDiffSample: f64,
    LataA: f64,
    LataB: f64,
    LataC: f64,
    LataDecay: f64,
    LataUpsampleHighTweak: f64,
    LataDrySample: f64,
    LataDiffSample: f64,
    LataPrevDiffSample: f64,
    RataLast3Sample: f64,
    RataLast2Sample: f64,
    RataLast1Sample: f64,
    RataHalfwaySample: f64,
    RataHalfDrySample: f64,
    RataHalfDiffSample: f64,
    RataA: f64,
    RataB: f64,
    RataC: f64,
    RataDecay: f64,
    RataUpsampleHighTweak: f64,
    RataDrySample: f64,
    RataDiffSample: f64,
    RataPrevDiffSample: f64,
    LataFlip: bool,
    RataFlip: bool,
    lastSampleL: f64,
    lastSampleR: f64,
    A: f32,
}

impl Slew2 {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Slew2 {
            base: AwBase::new(1),
            LataLast3Sample: 0.0,
            LataLast2Sample: 0.0,
            LataLast1Sample: 0.0,
            LataHalfwaySample: 0.0,
            LataHalfDrySample: 0.0,
            LataHalfDiffSample: 0.0,
            LataA: 0.0,
            LataB: 0.0,
            LataC: 0.0,
            LataDecay: 0.0,
            LataUpsampleHighTweak: 0.0,
            LataDrySample: 0.0,
            LataDiffSample: 0.0,
            LataPrevDiffSample: 0.0,
            RataLast3Sample: 0.0,
            RataLast2Sample: 0.0,
            RataLast1Sample: 0.0,
            RataHalfwaySample: 0.0,
            RataHalfDrySample: 0.0,
            RataHalfDiffSample: 0.0,
            RataA: 0.0,
            RataB: 0.0,
            RataC: 0.0,
            RataDecay: 0.0,
            RataUpsampleHighTweak: 0.0,
            RataDrySample: 0.0,
            RataDiffSample: 0.0,
            RataPrevDiffSample: 0.0,
            LataFlip: false,
            RataFlip: false,
            lastSampleL: 0.0,
            lastSampleR: 0.0,
            A: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0_f64) as f32);
        self.LataLast3Sample = {
            let __t = {
                let __t = 0_f64;
                self.LataLast1Sample = __t;
                __t
            };
            self.LataLast2Sample = __t;
            __t
        };
        self.LataHalfwaySample = {
            let __t = {
                let __t = 0_f64;
                self.LataHalfDiffSample = __t;
                __t
            };
            self.LataHalfDrySample = __t;
            __t
        };
        self.LataA = {
            let __t = {
                let __t = {
                    let __t = {
                        let __t = {
                            let __t = 0_f64;
                            self.LataPrevDiffSample = __t;
                            __t
                        };
                        self.LataDiffSample = __t;
                        __t
                    };
                    self.LataDrySample = __t;
                    __t
                };
                self.LataC = __t;
                __t
            };
            self.LataB = __t;
            __t
        };
        self.LataUpsampleHighTweak = 0.041421356237309505_f64;
        self.LataDecay = 0.91596559417721901_f64;
        self.lastSampleL = 0_f64;
        self.RataLast3Sample = {
            let __t = {
                let __t = 0_f64;
                self.RataLast1Sample = __t;
                __t
            };
            self.RataLast2Sample = __t;
            __t
        };
        self.RataHalfwaySample = {
            let __t = {
                let __t = 0_f64;
                self.RataHalfDiffSample = __t;
                __t
            };
            self.RataHalfDrySample = __t;
            __t
        };
        self.RataA = {
            let __t = {
                let __t = {
                    let __t = {
                        let __t = {
                            let __t = 0_f64;
                            self.RataPrevDiffSample = __t;
                            __t
                        };
                        self.RataDiffSample = __t;
                        __t
                    };
                    self.RataDrySample = __t;
                    __t
                };
                self.RataC = __t;
                __t
            };
            self.RataB = __t;
            __t
        };
        self.RataUpsampleHighTweak = 0.041421356237309505_f64;
        self.RataDecay = 0.91596559417721901_f64;
        self.LataFlip = false;
        self.RataFlip = false;
        self.lastSampleR = 0_f64;
    }
}

impl AirWin for Slew2 {
    fn base(&self) -> &AwBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut AwBase {
        &mut self.base
    }

    fn set_parameter(&mut self, mut index: i32, mut value: f32) {
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    self.A = value;
                    break 'sw1;
                }
                _ => {}
            }
        }
    }

    fn get_parameter(&mut self, mut index: i32) -> f32 {
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    return self.A;
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
        return ((0_f64) as f32);
    }

    fn get_parameter_name(&mut self, mut index: i32, text: &mut String) {
        vst_strncpy(text, "Clamping");
    }

    fn get_parameter_display(
        &mut self,
        mut index: i32,
        text: &mut String,
        mut extVal: f32,
        mut isExternal: bool,
    ) {
        self.base.float2string(
            ((((if isExternal { extVal } else { self.A }) as f64) * 100_f64) as f32),
            text,
        );
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        vst_strncpy(text, "%");
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        (*f) = ((v / 100_f64) as f32);
        return true;
    }

    fn process_replacing(
        &mut self,
        inputs: [&[f32]; 2],
        outputs: [&mut [f32]; 2],
        mut sampleFrames: i32,
    ) {
        let [inputs0, inputs1] = inputs;
        let [outputs0, outputs1] = outputs;
        let mut in1: usize = 0;
        let mut in2: usize = 0;
        let mut out1: usize = 0;
        let mut out2: usize = 0;
        let mut overallscale: f64 = 2_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut clamp: f64 = 0.0;
        let mut threshold: f64 =
            (pow(((((1) as f32) - self.A) as f64), ((4) as f64)) / overallscale);
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            self.LataDrySample = inputSampleL;
            self.RataDrySample = inputSampleR;
            self.LataHalfDrySample = {
                let __t = (((inputSampleL + self.LataLast1Sample)
                    + (((-self.LataLast2Sample) + self.LataLast3Sample)
                        * self.LataUpsampleHighTweak))
                    / 2_f64);
                self.LataHalfwaySample = __t;
                __t
            };
            self.LataLast3Sample = self.LataLast2Sample;
            self.LataLast2Sample = self.LataLast1Sample;
            self.LataLast1Sample = inputSampleL;
            clamp = (self.LataHalfwaySample - self.LataHalfDrySample);
            if (clamp > threshold) {
                self.LataHalfwaySample = (self.lastSampleL + threshold);
            }
            if ((-clamp) > threshold) {
                self.LataHalfwaySample = (self.lastSampleL - threshold);
            }
            self.lastSampleL = self.LataHalfwaySample;
            self.LataC = (self.LataHalfwaySample - self.LataHalfDrySample);
            if self.LataFlip {
                self.LataA *= self.LataDecay;
                self.LataB *= self.LataDecay;
                self.LataA += self.LataC;
                self.LataB -= self.LataC;
                self.LataC = self.LataA;
            } else {
                self.LataB *= self.LataDecay;
                self.LataA *= self.LataDecay;
                self.LataB += self.LataC;
                self.LataA -= self.LataC;
                self.LataC = self.LataB;
            }
            self.LataHalfDiffSample = (self.LataC * self.LataDecay);
            self.LataFlip = (!self.LataFlip);
            clamp = (inputSampleL - self.lastSampleL);
            if (clamp > threshold) {
                inputSampleL = (self.lastSampleL + threshold);
            }
            if ((-clamp) > threshold) {
                inputSampleL = (self.lastSampleL - threshold);
            }
            self.lastSampleL = inputSampleL;
            self.LataC = (inputSampleL - self.LataDrySample);
            if self.LataFlip {
                self.LataA *= self.LataDecay;
                self.LataB *= self.LataDecay;
                self.LataA += self.LataC;
                self.LataB -= self.LataC;
                self.LataC = self.LataA;
            } else {
                self.LataB *= self.LataDecay;
                self.LataA *= self.LataDecay;
                self.LataB += self.LataC;
                self.LataA -= self.LataC;
                self.LataC = self.LataB;
            }
            self.LataDiffSample = (self.LataC * self.LataDecay);
            self.LataFlip = (!self.LataFlip);
            inputSampleL = self.LataDrySample;
            inputSampleL += (((self.LataDiffSample + self.LataHalfDiffSample)
                + self.LataPrevDiffSample)
                / 0.73399999999999999_f64);
            self.LataPrevDiffSample = (self.LataDiffSample / 2_f64);
            self.RataHalfDrySample = {
                let __t = (((inputSampleR + self.RataLast1Sample)
                    + (((-self.RataLast2Sample) + self.RataLast3Sample)
                        * self.RataUpsampleHighTweak))
                    / 2_f64);
                self.RataHalfwaySample = __t;
                __t
            };
            self.RataLast3Sample = self.RataLast2Sample;
            self.RataLast2Sample = self.RataLast1Sample;
            self.RataLast1Sample = inputSampleR;
            clamp = (self.RataHalfwaySample - self.RataHalfDrySample);
            if (clamp > threshold) {
                self.RataHalfwaySample = (self.lastSampleR + threshold);
            }
            if ((-clamp) > threshold) {
                self.RataHalfwaySample = (self.lastSampleR - threshold);
            }
            self.lastSampleR = self.RataHalfwaySample;
            self.RataC = (self.RataHalfwaySample - self.RataHalfDrySample);
            if self.RataFlip {
                self.RataA *= self.RataDecay;
                self.RataB *= self.RataDecay;
                self.RataA += self.RataC;
                self.RataB -= self.RataC;
                self.RataC = self.RataA;
            } else {
                self.RataB *= self.RataDecay;
                self.RataA *= self.RataDecay;
                self.RataB += self.RataC;
                self.RataA -= self.RataC;
                self.RataC = self.RataB;
            }
            self.RataHalfDiffSample = (self.RataC * self.RataDecay);
            self.RataFlip = (!self.RataFlip);
            clamp = (inputSampleR - self.lastSampleR);
            if (clamp > threshold) {
                inputSampleR = (self.lastSampleR + threshold);
            }
            if ((-clamp) > threshold) {
                inputSampleR = (self.lastSampleR - threshold);
            }
            self.lastSampleR = inputSampleR;
            self.RataC = (inputSampleR - self.RataDrySample);
            if self.RataFlip {
                self.RataA *= self.RataDecay;
                self.RataB *= self.RataDecay;
                self.RataA += self.RataC;
                self.RataB -= self.RataC;
                self.RataC = self.RataA;
            } else {
                self.RataB *= self.RataDecay;
                self.RataA *= self.RataDecay;
                self.RataB += self.RataC;
                self.RataA -= self.RataC;
                self.RataC = self.RataB;
            }
            self.RataDiffSample = (self.RataC * self.RataDecay);
            self.RataFlip = (!self.RataFlip);
            inputSampleR = self.RataDrySample;
            inputSampleR += (((self.RataDiffSample + self.RataHalfDiffSample)
                + self.RataPrevDiffSample)
                / 0.73399999999999999_f64);
            self.RataPrevDiffSample = (self.RataDiffSample / 2_f64);
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
