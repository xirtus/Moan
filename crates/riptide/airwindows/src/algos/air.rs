// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Air: port of `libs/airwindows/src/{Air.h, Air.cpp, AirProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 6;

pub struct Air {
    pub base: AwBase,
    airPrevAL: f64,
    airEvenAL: f64,
    airOddAL: f64,
    airFactorAL: f64,
    airPrevBL: f64,
    airEvenBL: f64,
    airOddBL: f64,
    airFactorBL: f64,
    airPrevCL: f64,
    airEvenCL: f64,
    airOddCL: f64,
    airFactorCL: f64,
    tripletPrevL: f64,
    tripletMidL: f64,
    tripletAL: f64,
    tripletBL: f64,
    tripletCL: f64,
    tripletFactorL: f64,
    airPrevAR: f64,
    airEvenAR: f64,
    airOddAR: f64,
    airFactorAR: f64,
    airPrevBR: f64,
    airEvenBR: f64,
    airOddBR: f64,
    airFactorBR: f64,
    airPrevCR: f64,
    airEvenCR: f64,
    airOddCR: f64,
    airFactorCR: f64,
    tripletPrevR: f64,
    tripletMidR: f64,
    tripletAR: f64,
    tripletBR: f64,
    tripletCR: f64,
    tripletFactorR: f64,
    flipA: bool,
    flipB: bool,
    flop: bool,
    count: i32,
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
    F: f32,
}

impl Air {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Air {
            base: AwBase::new(6),
            airPrevAL: 0.0,
            airEvenAL: 0.0,
            airOddAL: 0.0,
            airFactorAL: 0.0,
            airPrevBL: 0.0,
            airEvenBL: 0.0,
            airOddBL: 0.0,
            airFactorBL: 0.0,
            airPrevCL: 0.0,
            airEvenCL: 0.0,
            airOddCL: 0.0,
            airFactorCL: 0.0,
            tripletPrevL: 0.0,
            tripletMidL: 0.0,
            tripletAL: 0.0,
            tripletBL: 0.0,
            tripletCL: 0.0,
            tripletFactorL: 0.0,
            airPrevAR: 0.0,
            airEvenAR: 0.0,
            airOddAR: 0.0,
            airFactorAR: 0.0,
            airPrevBR: 0.0,
            airEvenBR: 0.0,
            airOddBR: 0.0,
            airFactorBR: 0.0,
            airPrevCR: 0.0,
            airEvenCR: 0.0,
            airOddCR: 0.0,
            airFactorCR: 0.0,
            tripletPrevR: 0.0,
            tripletMidR: 0.0,
            tripletAR: 0.0,
            tripletBR: 0.0,
            tripletCR: 0.0,
            tripletFactorR: 0.0,
            flipA: false,
            flipB: false,
            flop: false,
            count: 0,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
            E: 0.0,
            F: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.airPrevAL = 0_f64;
        self.airEvenAL = 0_f64;
        self.airOddAL = 0_f64;
        self.airFactorAL = 0_f64;
        self.airPrevBL = 0_f64;
        self.airEvenBL = 0_f64;
        self.airOddBL = 0_f64;
        self.airFactorBL = 0_f64;
        self.airPrevCL = 0_f64;
        self.airEvenCL = 0_f64;
        self.airOddCL = 0_f64;
        self.airFactorCL = 0_f64;
        self.tripletPrevL = 0_f64;
        self.tripletMidL = 0_f64;
        self.tripletAL = 0_f64;
        self.tripletBL = 0_f64;
        self.tripletCL = 0_f64;
        self.tripletFactorL = 0_f64;
        self.airPrevAR = 0_f64;
        self.airEvenAR = 0_f64;
        self.airOddAR = 0_f64;
        self.airFactorAR = 0_f64;
        self.airPrevBR = 0_f64;
        self.airEvenBR = 0_f64;
        self.airOddBR = 0_f64;
        self.airFactorBR = 0_f64;
        self.airPrevCR = 0_f64;
        self.airEvenCR = 0_f64;
        self.airOddCR = 0_f64;
        self.airFactorCR = 0_f64;
        self.tripletPrevR = 0_f64;
        self.tripletMidR = 0_f64;
        self.tripletAR = 0_f64;
        self.tripletBR = 0_f64;
        self.tripletCR = 0_f64;
        self.tripletFactorR = 0_f64;
        self.flipA = false;
        self.flipB = false;
        self.flop = false;
        self.count = 1;
        self.A = ((0.5_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((0_f64) as f32);
        self.E = ((1_f64) as f32);
        self.F = ((1_f64) as f32);
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for Air {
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
                5 => {
                    self.F = value;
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
                5 => {
                    return self.F;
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
                    vst_strncpy(text, "22 kHz");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "15 kHz");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "11 kHz");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Resonance");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Output");
                    break 'sw1;
                }
                5 => {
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
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.D }) as f64) * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                4 => {
                    self.base
                        .db2string((if isExternal { extVal } else { self.E }), text);
                    break 'sw1;
                }
                5 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.F }) as f64) * 100_f64) as f32),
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
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                5 => {
                    vst_strncpy(text, "%");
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
        let mut v: f32 = ((atof(txt)) as f32);
        'sw1: {
            let __sw = index;
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 1 | 2 | 4);
            if __ft || matches!(__sw, 0 | 1 | 2) {
                __ft = true;
                {
                    (*f) = (((((v) as f64) + 100_f64) / 200_f64) as f32);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 4) {
                __ft = true;
                {
                    (*f) = string2db(txt, v);
                    break 'sw1;
                }
            }
            if __ft || !__any {
                __ft = true;
                {
                    (*f) = ((((v) as f64) / 100_f64) as f32);
                    break 'sw1;
                }
            }
        }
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
        let mut hiIntensity: f64 =
            ((-pow(((((self.A) as f64) * 2_f64) - 1_f64), ((3) as f64))) * ((2) as f64));
        let mut tripletintensity: f64 = (-pow(((((self.B) as f64) * 2_f64) - 1_f64), ((3) as f64)));
        let mut airIntensity: f64 =
            ((-pow(((((self.C) as f64) * 2_f64) - 1_f64), ((3) as f64))) / ((2) as f64));
        let mut filterQ: f64 = (2.1000000000000001_f64 - ((self.D) as f64));
        let mut output: f64 = ((self.E) as f64);
        let mut wet: f64 = ((self.F) as f64);
        let mut dry: f64 = (1_f64 - wet);
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        let mut correctionL: f64 = 0.0;
        let mut correctionR: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            correctionL = 0_f64;
            correctionR = 0_f64;
            if ((self.count < 1) || (self.count > 3)) {
                self.count = 1;
            }
            self.tripletFactorL = (self.tripletPrevL - inputSampleL);
            self.tripletFactorR = (self.tripletPrevR - inputSampleR);
            'sw1: {
                let __sw = self.count;
                match __sw {
                    1 => {
                        self.tripletAL += self.tripletFactorL;
                        self.tripletCL -= self.tripletFactorL;
                        self.tripletFactorL = (self.tripletAL * tripletintensity);
                        self.tripletPrevL = self.tripletMidL;
                        self.tripletMidL = inputSampleL;
                        self.tripletAR += self.tripletFactorR;
                        self.tripletCR -= self.tripletFactorR;
                        self.tripletFactorR = (self.tripletAR * tripletintensity);
                        self.tripletPrevR = self.tripletMidR;
                        self.tripletMidR = inputSampleR;
                        break 'sw1;
                    }
                    2 => {
                        self.tripletBL += self.tripletFactorL;
                        self.tripletAL -= self.tripletFactorL;
                        self.tripletFactorL = (self.tripletBL * tripletintensity);
                        self.tripletPrevL = self.tripletMidL;
                        self.tripletMidL = inputSampleL;
                        self.tripletBR += self.tripletFactorR;
                        self.tripletAR -= self.tripletFactorR;
                        self.tripletFactorR = (self.tripletBR * tripletintensity);
                        self.tripletPrevR = self.tripletMidR;
                        self.tripletMidR = inputSampleR;
                        break 'sw1;
                    }
                    3 => {
                        self.tripletCL += self.tripletFactorL;
                        self.tripletBL -= self.tripletFactorL;
                        self.tripletFactorL = (self.tripletCL * tripletintensity);
                        self.tripletPrevL = self.tripletMidL;
                        self.tripletMidL = inputSampleL;
                        self.tripletCR += self.tripletFactorR;
                        self.tripletBR -= self.tripletFactorR;
                        self.tripletFactorR = (self.tripletCR * tripletintensity);
                        self.tripletPrevR = self.tripletMidR;
                        self.tripletMidR = inputSampleR;
                        break 'sw1;
                    }
                    _ => {}
                }
            }
            self.tripletAL /= filterQ;
            self.tripletBL /= filterQ;
            self.tripletCL /= filterQ;
            correctionL = (correctionL + self.tripletFactorL);
            self.tripletAR /= filterQ;
            self.tripletBR /= filterQ;
            self.tripletCR /= filterQ;
            correctionR = (correctionR + self.tripletFactorR);
            self.count = self.count.wrapping_add(1);
            if self.flop {
                self.airFactorAL = (self.airPrevAL - inputSampleL);
                self.airFactorAR = (self.airPrevAR - inputSampleR);
                if self.flipA {
                    self.airEvenAL += self.airFactorAL;
                    self.airOddAL -= self.airFactorAL;
                    self.airFactorAL = (self.airEvenAL * airIntensity);
                    self.airEvenAR += self.airFactorAR;
                    self.airOddAR -= self.airFactorAR;
                    self.airFactorAR = (self.airEvenAR * airIntensity);
                } else {
                    self.airOddAL += self.airFactorAL;
                    self.airEvenAL -= self.airFactorAL;
                    self.airFactorAL = (self.airOddAL * airIntensity);
                    self.airOddAR += self.airFactorAR;
                    self.airEvenAR -= self.airFactorAR;
                    self.airFactorAR = (self.airOddAR * airIntensity);
                }
                self.airOddAL =
                    ((self.airOddAL - ((self.airOddAL - self.airEvenAL) / 256_f64)) / filterQ);
                self.airEvenAL =
                    ((self.airEvenAL - ((self.airEvenAL - self.airOddAL) / 256_f64)) / filterQ);
                self.airPrevAL = inputSampleL;
                correctionL = (correctionL + self.airFactorAL);
                self.airOddAR =
                    ((self.airOddAR - ((self.airOddAR - self.airEvenAR) / 256_f64)) / filterQ);
                self.airEvenAR =
                    ((self.airEvenAR - ((self.airEvenAR - self.airOddAR) / 256_f64)) / filterQ);
                self.airPrevAR = inputSampleR;
                correctionR = (correctionR + self.airFactorAR);
                self.flipA = (!self.flipA);
            } else {
                self.airFactorBL = (self.airPrevBL - inputSampleL);
                self.airFactorBR = (self.airPrevBR - inputSampleR);
                if self.flipB {
                    self.airEvenBL += self.airFactorBL;
                    self.airOddBL -= self.airFactorBL;
                    self.airFactorBL = (self.airEvenBL * airIntensity);
                    self.airEvenBR += self.airFactorBR;
                    self.airOddBR -= self.airFactorBR;
                    self.airFactorBR = (self.airEvenBR * airIntensity);
                } else {
                    self.airOddBL += self.airFactorBL;
                    self.airEvenBL -= self.airFactorBL;
                    self.airFactorBL = (self.airOddBL * airIntensity);
                    self.airOddBR += self.airFactorBR;
                    self.airEvenBR -= self.airFactorBR;
                    self.airFactorBR = (self.airOddBR * airIntensity);
                }
                self.airOddBL =
                    ((self.airOddBL - ((self.airOddBL - self.airEvenBL) / 256_f64)) / filterQ);
                self.airEvenBL =
                    ((self.airEvenBL - ((self.airEvenBL - self.airOddBL) / 256_f64)) / filterQ);
                self.airPrevBL = inputSampleL;
                correctionL = (correctionL + self.airFactorBL);
                self.airOddBR =
                    ((self.airOddBR - ((self.airOddBR - self.airEvenBR) / 256_f64)) / filterQ);
                self.airEvenBR =
                    ((self.airEvenBR - ((self.airEvenBR - self.airOddBR) / 256_f64)) / filterQ);
                self.airPrevBR = inputSampleR;
                correctionR = (correctionR + self.airFactorBR);
                self.flipB = (!self.flipB);
            }
            self.airFactorCL = (self.airPrevCL - inputSampleL);
            self.airFactorCR = (self.airPrevCR - inputSampleR);
            if self.flop {
                self.airEvenCL += self.airFactorCL;
                self.airOddCL -= self.airFactorCL;
                self.airFactorCL = (self.airEvenCL * hiIntensity);
                self.airEvenCR += self.airFactorCR;
                self.airOddCR -= self.airFactorCR;
                self.airFactorCR = (self.airEvenCR * hiIntensity);
            } else {
                self.airOddCL += self.airFactorCL;
                self.airEvenCL -= self.airFactorCL;
                self.airFactorCL = (self.airOddCL * hiIntensity);
                self.airOddCR += self.airFactorCR;
                self.airEvenCR -= self.airFactorCR;
                self.airFactorCR = (self.airOddCR * hiIntensity);
            }
            self.airOddCL =
                ((self.airOddCL - ((self.airOddCL - self.airEvenCL) / 256_f64)) / filterQ);
            self.airEvenCL =
                ((self.airEvenCL - ((self.airEvenCL - self.airOddCL) / 256_f64)) / filterQ);
            self.airPrevCL = inputSampleL;
            correctionL = (correctionL + self.airFactorCL);
            self.airOddCR =
                ((self.airOddCR - ((self.airOddCR - self.airEvenCR) / 256_f64)) / filterQ);
            self.airEvenCR =
                ((self.airEvenCR - ((self.airEvenCR - self.airOddCR) / 256_f64)) / filterQ);
            self.airPrevCR = inputSampleR;
            correctionR = (correctionR + self.airFactorCR);
            self.flop = (!self.flop);
            inputSampleL += correctionL;
            inputSampleR += correctionR;
            if (output < 1_f64) {
                inputSampleL *= output;
                inputSampleR *= output;
            }
            if (wet < 1_f64) {
                inputSampleL = ((drySampleL * dry) + (inputSampleL * wet));
                inputSampleR = ((drySampleR * dry) + (inputSampleR * wet));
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
