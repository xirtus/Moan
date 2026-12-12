// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Cojones: port of `libs/airwindows/src/{Cojones.h, Cojones.cpp, CojonesProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 5;

pub struct Cojones {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    storedL: [f64; 2],
    diffL: [f64; 6],
    storedR: [f64; 2],
    diffR: [f64; 6],
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl Cojones {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Cojones {
            base: AwBase::new(5),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            storedL: [0.0; 2],
            diffL: [0.0; 6],
            storedR: [0.0; 2],
            diffR: [0.0; 6],
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
            E: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.5_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((1_f64) as f32);
        self.E = ((1_f64) as f32);
        self.storedL[0] = {
            let __t = 0_f64;
            self.storedL[1] = __t;
            __t
        };
        self.diffL[0] = {
            let __t = {
                let __t = {
                    let __t = {
                        let __t = {
                            let __t = 0_f64;
                            self.diffL[5] = __t;
                            __t
                        };
                        self.diffL[4] = __t;
                        __t
                    };
                    self.diffL[3] = __t;
                    __t
                };
                self.diffL[2] = __t;
                __t
            };
            self.diffL[1] = __t;
            __t
        };
        self.storedR[0] = {
            let __t = 0_f64;
            self.storedR[1] = __t;
            __t
        };
        self.diffR[0] = {
            let __t = {
                let __t = {
                    let __t = {
                        let __t = {
                            let __t = 0_f64;
                            self.diffR[5] = __t;
                            __t
                        };
                        self.diffR[4] = __t;
                        __t
                    };
                    self.diffR[3] = __t;
                    __t
                };
                self.diffR[2] = __t;
                __t
            };
            self.diffR[1] = __t;
            __t
        };
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for Cojones {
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
                1 => {
                    self.B = value;
                    break 'sw1;
                }
                2 => {
                    self.C = value;
                    break 'sw1;
                }
                3 => {
                    self.D = value;
                    break 'sw1;
                }
                4 => {
                    self.E = value;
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
                1 => {
                    return self.B;
                    break 'sw1;
                }
                2 => {
                    return self.C;
                    break 'sw1;
                }
                3 => {
                    return self.D;
                    break 'sw1;
                }
                4 => {
                    return self.E;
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
                    vst_strncpy(text, "Breathy");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Cojones");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Body");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Output");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Mix");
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
                        ((((((if isExternal { extVal } else { self.A }) as f64) * 2_f64) - 1_f64)
                            * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                1 => {
                    self.base.float2string(
                        ((((((if isExternal { extVal } else { self.B }) as f64) * 2_f64) - 1_f64)
                            * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                2 => {
                    self.base.float2string(
                        ((((((if isExternal { extVal } else { self.C }) as f64) * 2_f64) - 1_f64)
                            * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                3 => {
                    self.base
                        .db2string((if isExternal { extVal } else { self.D }), text);
                    break 'sw1;
                }
                4 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.E }) as f64) * 100_f64) as f32),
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

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        txt: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(txt);
        'sw1: {
            let __sw = index;
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 1 | 2 | 3);
            if __ft || matches!(__sw, 0 | 1 | 2) {
                __ft = true;
                (*f) = (((v + 100_f64) / 200_f64) as f32);
                break 'sw1;
            }
            if __ft || matches!(__sw, 3) {
                __ft = true;
                {
                    (*f) = string2db(txt, ((v) as f32));
                    break 'sw1;
                }
            }
            if __ft || !__any {
                __ft = true;
                {
                    (*f) = ((v / 100_f64) as f32);
                    break 'sw1;
                }
            }
        }
        return true;
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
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
        let mut breathy: f64 = (((self.A) as f64) * 2_f64);
        let mut cojones: f64 = (((self.B) as f64) * 2_f64);
        let mut body: f64 = (((self.C) as f64) * 2_f64);
        let mut output: f64 = ((self.D) as f64);
        let mut wet: f64 = ((self.E) as f64);
        let mut averageL: [f64; 5] = [0.0; 5];
        let mut averageR: [f64; 5] = [0.0; 5];
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            self.storedL[1] = self.storedL[0];
            self.storedL[0] = inputSampleL;
            self.diffL[5] = self.diffL[4];
            self.diffL[4] = self.diffL[3];
            self.diffL[3] = self.diffL[2];
            self.diffL[2] = self.diffL[1];
            self.diffL[1] = self.diffL[0];
            self.diffL[0] = (self.storedL[0] - self.storedL[1]);
            averageL[0] = (self.diffL[0] + self.diffL[1]);
            averageL[1] = (averageL[0] + self.diffL[2]);
            averageL[2] = (averageL[1] + self.diffL[3]);
            averageL[3] = (averageL[2] + self.diffL[4]);
            averageL[4] = (averageL[3] + self.diffL[5]);
            averageL[0] /= 2_f64;
            averageL[1] /= 3_f64;
            averageL[2] /= 4_f64;
            averageL[3] /= 5_f64;
            averageL[4] /= 6_f64;
            let mut meanA: f64 = self.diffL[0];
            let mut meanB: f64 = self.diffL[0];
            if (fabs(averageL[4]) < fabs(meanB)) {
                meanA = meanB;
                meanB = averageL[4];
            }
            if (fabs(averageL[3]) < fabs(meanB)) {
                meanA = meanB;
                meanB = averageL[3];
            }
            if (fabs(averageL[2]) < fabs(meanB)) {
                meanA = meanB;
                meanB = averageL[2];
            }
            if (fabs(averageL[1]) < fabs(meanB)) {
                meanA = meanB;
                meanB = averageL[1];
            }
            if (fabs(averageL[0]) < fabs(meanB)) {
                meanA = meanB;
                meanB = averageL[0];
            }
            let mut meanOut: f64 = ((meanA + meanB) / 2_f64);
            self.storedL[0] = (self.storedL[1] + meanOut);
            let mut outputSample: f64 = (self.storedL[0] * body);
            outputSample += (((inputSampleL - self.storedL[0]) - averageL[1]) * cojones);
            outputSample += (averageL[1] * breathy);
            inputSampleL = outputSample;
            self.storedR[1] = self.storedR[0];
            self.storedR[0] = inputSampleR;
            self.diffR[5] = self.diffR[4];
            self.diffR[4] = self.diffR[3];
            self.diffR[3] = self.diffR[2];
            self.diffR[2] = self.diffR[1];
            self.diffR[1] = self.diffR[0];
            self.diffR[0] = (self.storedR[0] - self.storedR[1]);
            averageR[0] = (self.diffR[0] + self.diffR[1]);
            averageR[1] = (averageR[0] + self.diffR[2]);
            averageR[2] = (averageR[1] + self.diffR[3]);
            averageR[3] = (averageR[2] + self.diffR[4]);
            averageR[4] = (averageR[3] + self.diffR[5]);
            averageR[0] /= 2_f64;
            averageR[1] /= 3_f64;
            averageR[2] /= 4_f64;
            averageR[3] /= 5_f64;
            averageR[4] /= 6_f64;
            meanA = self.diffR[0];
            meanB = self.diffR[0];
            if (fabs(averageR[4]) < fabs(meanB)) {
                meanA = meanB;
                meanB = averageR[4];
            }
            if (fabs(averageR[3]) < fabs(meanB)) {
                meanA = meanB;
                meanB = averageR[3];
            }
            if (fabs(averageR[2]) < fabs(meanB)) {
                meanA = meanB;
                meanB = averageR[2];
            }
            if (fabs(averageR[1]) < fabs(meanB)) {
                meanA = meanB;
                meanB = averageR[1];
            }
            if (fabs(averageR[0]) < fabs(meanB)) {
                meanA = meanB;
                meanB = averageR[0];
            }
            meanOut = ((meanA + meanB) / 2_f64);
            self.storedR[0] = (self.storedR[1] + meanOut);
            outputSample = (self.storedR[0] * body);
            outputSample += (((inputSampleR - self.storedR[0]) - averageR[1]) * cojones);
            outputSample += (averageR[1] * breathy);
            inputSampleR = outputSample;
            if (output < 1_f64) {
                inputSampleL *= output;
                inputSampleR *= output;
            }
            if (wet < 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * (1_f64 - wet)));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * (1_f64 - wet)));
            }
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
