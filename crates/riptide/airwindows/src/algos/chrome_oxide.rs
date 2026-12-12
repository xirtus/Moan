// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows ChromeOxide: port of `libs/airwindows/src/{ChromeOxide.h, ChromeOxide.cpp, ChromeOxideProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 2;

pub struct ChromeOxide {
    pub base: AwBase,
    iirSampleAL: f64,
    iirSampleBL: f64,
    iirSampleCL: f64,
    iirSampleDL: f64,
    secondSampleL: f64,
    thirdSampleL: f64,
    fourthSampleL: f64,
    fifthSampleL: f64,
    iirSampleAR: f64,
    iirSampleBR: f64,
    iirSampleCR: f64,
    iirSampleDR: f64,
    secondSampleR: f64,
    thirdSampleR: f64,
    fourthSampleR: f64,
    fifthSampleR: f64,
    flip: bool,
    fpd: u32,
    A: f32,
    B: f32,
}

impl ChromeOxide {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(ChromeOxide {
            base: AwBase::new(2),
            iirSampleAL: 0.0,
            iirSampleBL: 0.0,
            iirSampleCL: 0.0,
            iirSampleDL: 0.0,
            secondSampleL: 0.0,
            thirdSampleL: 0.0,
            fourthSampleL: 0.0,
            fifthSampleL: 0.0,
            iirSampleAR: 0.0,
            iirSampleBR: 0.0,
            iirSampleCR: 0.0,
            iirSampleDR: 0.0,
            secondSampleR: 0.0,
            thirdSampleR: 0.0,
            fourthSampleR: 0.0,
            fifthSampleR: 0.0,
            flip: false,
            fpd: 0,
            A: 0.0,
            B: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.iirSampleAL = 0_f64;
        self.iirSampleBL = 0_f64;
        self.iirSampleCL = 0_f64;
        self.iirSampleDL = 0_f64;
        self.secondSampleL = 0_f64;
        self.thirdSampleL = 0_f64;
        self.fourthSampleL = 0_f64;
        self.fifthSampleL = 0_f64;
        self.iirSampleAR = 0_f64;
        self.iirSampleBR = 0_f64;
        self.iirSampleCR = 0_f64;
        self.iirSampleDR = 0_f64;
        self.secondSampleR = 0_f64;
        self.thirdSampleR = 0_f64;
        self.fourthSampleR = 0_f64;
        self.fifthSampleR = 0_f64;
        self.flip = false;
        self.A = ((0.5_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.fpd = ((17) as u32);
    }
}

impl AirWin for ChromeOxide {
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
                    vst_strncpy(text, "Intensity");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Bias");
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
                        ((if isExternal { extVal } else { self.A }) * ((100) as f32)),
                        text,
                    );
                    break 'sw1;
                }
                1 => {
                    self.base.float2string(
                        ((if isExternal { extVal } else { self.B }) * ((100) as f32)),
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
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut bassSampleL: f64 = 0.0;
        let mut bassSampleR: f64 = 0.0;
        let mut randy: f64 = 0.0;
        let mut bias: f64 = (((self.B) as f64) / 1.31578947368421_f64);
        let mut intensity: f64 = (0.90000000000000002_f64 + pow(((self.A) as f64), ((2) as f64)));
        let mut iirAmount: f64 = (pow(
            (1_f64 - (intensity / (((10) as f64) + (bias * 4_f64)))),
            ((2) as f64),
        ) / overallscale);
        let mut bridgerectifier: f64 = 0.0;
        let mut trebleGainTrim: f64 = 1_f64;
        let mut indrive: f64 = 1_f64;
        let mut densityA: f64 = ((intensity * ((80) as f64)) + 1_f64);
        let mut noise: f64 = (intensity / (1_f64 + bias));
        let mut bassGainTrim: f64 = 1_f64;
        let mut glitch: f64 = 0_f64;
        bias *= overallscale;
        noise *= overallscale;
        if (intensity > 1_f64) {
            glitch = (intensity - 1_f64);
            indrive = (intensity * intensity);
            bassGainTrim /= (intensity * intensity);
            trebleGainTrim = ((intensity + 1_f64) / 2_f64);
        }
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            if (fabs(inputSampleL) < 1.18E-37_f64) {
                inputSampleL = (((self.fpd) as f64) * 1.18E-37_f64);
            }
            if (fabs(inputSampleR) < 1.18E-37_f64) {
                inputSampleR = (((self.fpd) as f64) * 1.18E-37_f64);
            }
            inputSampleL *= indrive;
            inputSampleR *= indrive;
            bassSampleL = inputSampleL;
            bassSampleR = inputSampleR;
            if self.flip {
                self.iirSampleAL =
                    ((self.iirSampleAL * (((1) as f64) - iirAmount)) + (inputSampleL * iirAmount));
                self.iirSampleAR =
                    ((self.iirSampleAR * (((1) as f64) - iirAmount)) + (inputSampleR * iirAmount));
                inputSampleL -= self.iirSampleAL;
                inputSampleR -= self.iirSampleAR;
            } else {
                self.iirSampleBL =
                    ((self.iirSampleBL * (((1) as f64) - iirAmount)) + (inputSampleL * iirAmount));
                self.iirSampleBR =
                    ((self.iirSampleBR * (((1) as f64) - iirAmount)) + (inputSampleR * iirAmount));
                inputSampleL -= self.iirSampleBL;
                inputSampleR -= self.iirSampleBR;
            }
            bassSampleL -=
                ((inputSampleL * (fabs(inputSampleL) * glitch)) * (fabs(inputSampleL) * glitch));
            bassSampleR -=
                ((inputSampleR * (fabs(inputSampleR) * glitch)) * (fabs(inputSampleR) * glitch));
            if self.flip {
                self.iirSampleCL =
                    ((self.iirSampleCL * (((1) as f64) - iirAmount)) + (bassSampleL * iirAmount));
                self.iirSampleCR =
                    ((self.iirSampleCR * (((1) as f64) - iirAmount)) + (bassSampleR * iirAmount));
                bassSampleL = self.iirSampleCL;
                bassSampleR = self.iirSampleCR;
            } else {
                self.iirSampleDL =
                    ((self.iirSampleDL * (((1) as f64) - iirAmount)) + (bassSampleL * iirAmount));
                self.iirSampleDR =
                    ((self.iirSampleDR * (((1) as f64) - iirAmount)) + (bassSampleR * iirAmount));
                bassSampleL = self.iirSampleDL;
                bassSampleR = self.iirSampleDR;
            }
            self.flip = (!self.flip);
            bridgerectifier = inputSampleL;
            randy = (bias + ((((self.base.rand()) as f64) / ((2147483647) as f64)) * noise));
            if ((randy >= 0_f64) && (randy < 1_f64)) {
                bridgerectifier = ((inputSampleL * randy) + (self.secondSampleL * (1_f64 - randy)));
            }
            if ((randy >= 1_f64) && (randy < 2_f64)) {
                bridgerectifier = ((self.secondSampleL * (randy - 1_f64))
                    + (self.thirdSampleL * (2_f64 - randy)));
            }
            if ((randy >= 2_f64) && (randy < 3_f64)) {
                bridgerectifier = ((self.thirdSampleL * (randy - 2_f64))
                    + (self.fourthSampleL * (3_f64 - randy)));
            }
            if ((randy >= 3_f64) && (randy < 4_f64)) {
                bridgerectifier = ((self.fourthSampleL * (randy - 3_f64))
                    + (self.fifthSampleL * (4_f64 - randy)));
            }
            self.fifthSampleL = self.fourthSampleL;
            self.fourthSampleL = self.thirdSampleL;
            self.thirdSampleL = self.secondSampleL;
            self.secondSampleL = inputSampleL;
            inputSampleL = bridgerectifier;
            bridgerectifier = inputSampleR;
            randy = (bias + ((((self.base.rand()) as f64) / ((2147483647) as f64)) * noise));
            if ((randy >= 0_f64) && (randy < 1_f64)) {
                bridgerectifier = ((inputSampleR * randy) + (self.secondSampleR * (1_f64 - randy)));
            }
            if ((randy >= 1_f64) && (randy < 2_f64)) {
                bridgerectifier = ((self.secondSampleR * (randy - 1_f64))
                    + (self.thirdSampleR * (2_f64 - randy)));
            }
            if ((randy >= 2_f64) && (randy < 3_f64)) {
                bridgerectifier = ((self.thirdSampleR * (randy - 2_f64))
                    + (self.fourthSampleR * (3_f64 - randy)));
            }
            if ((randy >= 3_f64) && (randy < 4_f64)) {
                bridgerectifier = ((self.fourthSampleR * (randy - 3_f64))
                    + (self.fifthSampleR * (4_f64 - randy)));
            }
            self.fifthSampleR = self.fourthSampleR;
            self.fourthSampleR = self.thirdSampleR;
            self.thirdSampleR = self.secondSampleR;
            self.secondSampleR = inputSampleR;
            inputSampleR = bridgerectifier;
            bridgerectifier = (fabs(inputSampleL) * densityA);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleL > ((0) as f64)) {
                inputSampleL = (bridgerectifier / densityA);
            } else {
                inputSampleL = ((-bridgerectifier) / densityA);
            }
            bridgerectifier = (fabs(inputSampleR) * densityA);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleR > ((0) as f64)) {
                inputSampleR = (bridgerectifier / densityA);
            } else {
                inputSampleR = ((-bridgerectifier) / densityA);
            }
            inputSampleL *= trebleGainTrim;
            inputSampleR *= trebleGainTrim;
            bassSampleL *= bassGainTrim;
            bassSampleR *= bassGainTrim;
            inputSampleL += bassSampleL;
            inputSampleR += bassSampleR;
            let mut expon: i32 = 0;
            let _ = frexpf(((inputSampleL) as f32), &mut expon);
            self.fpd ^= (self.fpd << 13);
            self.fpd ^= (self.fpd >> 17);
            self.fpd ^= (self.fpd << 5);
            inputSampleL += (((((self.fpd) as f64) - (((2147483647) as u32) as f64))
                * 5.4999999999999998E-36_f64)
                * pow(((2) as f64), (((expon).wrapping_add(62)) as f64)));
            let _ = frexpf(((inputSampleR) as f32), &mut expon);
            self.fpd ^= (self.fpd << 13);
            self.fpd ^= (self.fpd >> 17);
            self.fpd ^= (self.fpd << 5);
            inputSampleR += (((((self.fpd) as f64) - (((2147483647) as u32) as f64))
                * 5.4999999999999998E-36_f64)
                * pow(((2) as f64), (((expon).wrapping_add(62)) as f64)));
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
