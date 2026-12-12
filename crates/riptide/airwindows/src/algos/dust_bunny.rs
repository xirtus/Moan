// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows DustBunny: port of `libs/airwindows/src/{DustBunny.h, DustBunny.cpp, DustBunnyProc.cpp}` as shipped in Surge XT.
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

pub struct DustBunny {
    pub base: AwBase,
    LataLast3Sample: f32,
    LataLast2Sample: f32,
    LataLast1Sample: f32,
    LataHalfwaySample: f32,
    LataHalfDrySample: f32,
    LataHalfDiffSample: f32,
    LataA: f32,
    LataB: f32,
    LataC: f32,
    LataDecay: f32,
    LataUpsampleHighTweak: f32,
    LataDrySample: f32,
    LataDiffSample: f32,
    LataPrevDiffSample: f32,
    RataLast3Sample: f32,
    RataLast2Sample: f32,
    RataLast1Sample: f32,
    RataHalfwaySample: f32,
    RataHalfDrySample: f32,
    RataHalfDiffSample: f32,
    RataA: f32,
    RataB: f32,
    RataC: f32,
    RataDecay: f32,
    RataUpsampleHighTweak: f32,
    RataDrySample: f32,
    RataDiffSample: f32,
    RataPrevDiffSample: f32,
    LataFlip: bool,
    RataFlip: bool,
    A: f32,
}

impl DustBunny {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(DustBunny {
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
            A: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0_f64) as f32);
        self.LataLast3Sample = {
            let __t = {
                let __t = ((0_f64) as f32);
                self.LataLast1Sample = __t;
                __t
            };
            self.LataLast2Sample = __t;
            __t
        };
        self.LataHalfwaySample = {
            let __t = {
                let __t = ((0_f64) as f32);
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
                            let __t = ((0_f64) as f32);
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
        self.LataUpsampleHighTweak = ((0.041421356237309505_f64) as f32);
        self.LataDecay = ((0.91596559417721901_f64) as f32);
        self.RataLast3Sample = {
            let __t = {
                let __t = ((0_f64) as f32);
                self.RataLast1Sample = __t;
                __t
            };
            self.RataLast2Sample = __t;
            __t
        };
        self.RataHalfwaySample = {
            let __t = {
                let __t = ((0_f64) as f32);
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
                            let __t = ((0_f64) as f32);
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
        self.RataUpsampleHighTweak = ((0.041421356237309505_f64) as f32);
        self.RataDecay = ((0.91596559417721901_f64) as f32);
        self.LataFlip = false;
        self.RataFlip = false;
    }
}

impl AirWin for DustBunny {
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
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    vst_strncpy(text, "Amount");
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
    }

    fn get_parameter_display(
        &mut self,
        mut index: i32,
        text: &mut String,
        mut extVal: f32,
        mut isExternal: bool,
    ) {
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.A }) as f64) * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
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
        let mut bunny: u32 = ((pow((1.2549999999999999_f64 - ((self.A) as f64)), ((5) as f64))
            * ((1000) as f64)) as u32);
        bunny = ((bunny).wrapping_mul(bunny));
        let mut inputSampleL: f32 = 0.0;
        let mut inputSampleR: f32 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = inputs0[in1];
            inputSampleR = inputs1[in2];
            self.LataDrySample = inputSampleL;
            self.RataDrySample = inputSampleR;
            self.LataHalfDrySample = {
                let __t = (((((inputSampleL + self.LataLast1Sample)
                    + (((-self.LataLast2Sample) + self.LataLast3Sample)
                        * self.LataUpsampleHighTweak)) as f64)
                    / 2_f64) as f32);
                self.LataHalfwaySample = __t;
                __t
            };
            self.LataLast3Sample = self.LataLast2Sample;
            self.LataLast2Sample = self.LataLast1Sample;
            self.LataLast1Sample = inputSampleL;
            if ((((self.LataHalfwaySample).to_bits() as u32) & bunny) == ((0) as u32)) {
                self.LataHalfwaySample = ((0_f64) as f32);
            }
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
            if ((((inputSampleL).to_bits() as u32) & bunny) == ((0) as u32)) {
                inputSampleL = ((0_f64) as f32);
            }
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
            inputSampleL = ((((inputSampleL) as f64)
                + ((((self.LataDiffSample + self.LataHalfDiffSample) + self.LataPrevDiffSample)
                    as f64)
                    / 2.5_f64)) as f32);
            self.LataPrevDiffSample = ((((self.LataDiffSample) as f64) / 2_f64) as f32);
            self.RataHalfDrySample = {
                let __t = (((((inputSampleR + self.RataLast1Sample)
                    + (((-self.RataLast2Sample) + self.RataLast3Sample)
                        * self.RataUpsampleHighTweak)) as f64)
                    / 2_f64) as f32);
                self.RataHalfwaySample = __t;
                __t
            };
            self.RataLast3Sample = self.RataLast2Sample;
            self.RataLast2Sample = self.RataLast1Sample;
            self.RataLast1Sample = inputSampleR;
            if ((((self.RataHalfwaySample).to_bits() as u32) & bunny) == ((0) as u32)) {
                self.RataHalfwaySample = ((0_f64) as f32);
            }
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
            if ((((inputSampleR).to_bits() as u32) & bunny) == ((0) as u32)) {
                inputSampleR = ((0_f64) as f32);
            }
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
            inputSampleR = ((((inputSampleR) as f64)
                + ((((self.RataDiffSample + self.RataHalfDiffSample) + self.RataPrevDiffSample)
                    as f64)
                    / 2.5_f64)) as f32);
            self.RataPrevDiffSample = ((((self.RataDiffSample) as f64) / 2_f64) as f32);
            outputs0[out1] = inputSampleL;
            outputs1[out2] = inputSampleR;
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
