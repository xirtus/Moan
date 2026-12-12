// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows DrumSlam: port of `libs/airwindows/src/{DrumSlam.h, DrumSlam.cpp, DrumSlamProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 3;

pub struct DrumSlam {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    iirSampleAL: f64,
    iirSampleBL: f64,
    iirSampleCL: f64,
    iirSampleDL: f64,
    iirSampleEL: f64,
    iirSampleFL: f64,
    iirSampleGL: f64,
    iirSampleHL: f64,
    lastSampleL: f64,
    iirSampleAR: f64,
    iirSampleBR: f64,
    iirSampleCR: f64,
    iirSampleDR: f64,
    iirSampleER: f64,
    iirSampleFR: f64,
    iirSampleGR: f64,
    iirSampleHR: f64,
    lastSampleR: f64,
    fpFlip: bool,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl DrumSlam {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(DrumSlam {
            base: AwBase::new(3),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            iirSampleAL: 0.0,
            iirSampleBL: 0.0,
            iirSampleCL: 0.0,
            iirSampleDL: 0.0,
            iirSampleEL: 0.0,
            iirSampleFL: 0.0,
            iirSampleGL: 0.0,
            iirSampleHL: 0.0,
            lastSampleL: 0.0,
            iirSampleAR: 0.0,
            iirSampleBR: 0.0,
            iirSampleCR: 0.0,
            iirSampleDR: 0.0,
            iirSampleER: 0.0,
            iirSampleFR: 0.0,
            iirSampleGR: 0.0,
            iirSampleHR: 0.0,
            lastSampleR: 0.0,
            fpFlip: false,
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
        self.A = ((0_f64) as f32);
        self.B = ((1_f64) as f32);
        self.C = ((1_f64) as f32);
        self.iirSampleAL = 0_f64;
        self.iirSampleBL = 0_f64;
        self.iirSampleCL = 0_f64;
        self.iirSampleDL = 0_f64;
        self.iirSampleEL = 0_f64;
        self.iirSampleFL = 0_f64;
        self.iirSampleGL = 0_f64;
        self.iirSampleHL = 0_f64;
        self.lastSampleL = 0_f64;
        self.iirSampleAR = 0_f64;
        self.iirSampleBR = 0_f64;
        self.iirSampleCR = 0_f64;
        self.iirSampleDR = 0_f64;
        self.iirSampleER = 0_f64;
        self.iirSampleFR = 0_f64;
        self.iirSampleGR = 0_f64;
        self.iirSampleHR = 0_f64;
        self.lastSampleR = 0_f64;
        self.fpFlip = true;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for DrumSlam {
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
                    vst_strncpy(text, "Drive");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Output");
                    break 'sw1;
                }
                2 => {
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
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 1 | 2);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                {
                    let mut v: f32 = (((((if isExternal { extVal } else { self.A }) as f64)
                        * 3_f64)
                        + 1_f64) as f32);
                    if (((v) as f64) > 3.9830000000000001_f64) {
                        v = ((3.9830000000000001_f64) as f32);
                    }
                    self.base.db2string(v, text);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 1) {
                __ft = true;
                self.base
                    .db2string((if isExternal { extVal } else { self.B }), text);
                break 'sw1;
            }
            if __ft || matches!(__sw, 2) {
                __ft = true;
                self.base.float2string(
                    ((((if isExternal { extVal } else { self.C }) as f64) * 100_f64) as f32),
                    text,
                );
                break 'sw1;
            }
            if __ft || !__any {
                __ft = true;
                break 'sw1;
            }
        }
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        if (index == 2) {
            vst_strncpy(text, "%");
        } else {
            vst_strncpy(text, "dB");
        }
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        'sw1: {
            let __sw = index;
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 1);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                {
                    (*f) = (((((string2db(str, ((v) as f32))) as f64) - 1_f64) / 3_f64) as f32);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 1) {
                __ft = true;
                {
                    (*f) = string2db(str, ((v) as f32));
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
        let mut iirAmountL: f64 = 0.0819_f64;
        iirAmountL /= overallscale;
        let mut iirAmountH: f64 = 0.37793306700000001_f64;
        iirAmountH /= overallscale;
        let mut drive: f64 = ((((self.A) as f64) * 3_f64) + 1_f64);
        let mut out: f64 = ((self.B) as f64);
        let mut wet: f64 = ((self.C) as f64);
        let mut dry: f64 = (1_f64 - wet);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            let mut lowSampleL: f64 = 0.0;
            let mut lowSampleR: f64 = 0.0;
            let mut midSampleL: f64 = 0.0;
            let mut midSampleR: f64 = 0.0;
            let mut highSampleL: f64 = 0.0;
            let mut highSampleR: f64 = 0.0;
            inputSampleL *= drive;
            inputSampleR *= drive;
            if self.fpFlip {
                self.iirSampleAL = ((self.iirSampleAL * (((1) as f64) - iirAmountL))
                    + (inputSampleL * iirAmountL));
                self.iirSampleBL = ((self.iirSampleBL * (((1) as f64) - iirAmountL))
                    + (self.iirSampleAL * iirAmountL));
                lowSampleL = self.iirSampleBL;
                self.iirSampleAR = ((self.iirSampleAR * (((1) as f64) - iirAmountL))
                    + (inputSampleR * iirAmountL));
                self.iirSampleBR = ((self.iirSampleBR * (((1) as f64) - iirAmountL))
                    + (self.iirSampleAR * iirAmountL));
                lowSampleR = self.iirSampleBR;
                self.iirSampleEL = ((self.iirSampleEL * (((1) as f64) - iirAmountH))
                    + (inputSampleL * iirAmountH));
                self.iirSampleFL = ((self.iirSampleFL * (((1) as f64) - iirAmountH))
                    + (self.iirSampleEL * iirAmountH));
                midSampleL = (self.iirSampleFL - self.iirSampleBL);
                self.iirSampleER = ((self.iirSampleER * (((1) as f64) - iirAmountH))
                    + (inputSampleR * iirAmountH));
                self.iirSampleFR = ((self.iirSampleFR * (((1) as f64) - iirAmountH))
                    + (self.iirSampleER * iirAmountH));
                midSampleR = (self.iirSampleFR - self.iirSampleBR);
                highSampleL = (inputSampleL - self.iirSampleFL);
                highSampleR = (inputSampleR - self.iirSampleFR);
            } else {
                self.iirSampleCL = ((self.iirSampleCL * (((1) as f64) - iirAmountL))
                    + (inputSampleL * iirAmountL));
                self.iirSampleDL = ((self.iirSampleDL * (((1) as f64) - iirAmountL))
                    + (self.iirSampleCL * iirAmountL));
                lowSampleL = self.iirSampleDL;
                self.iirSampleCR = ((self.iirSampleCR * (((1) as f64) - iirAmountL))
                    + (inputSampleR * iirAmountL));
                self.iirSampleDR = ((self.iirSampleDR * (((1) as f64) - iirAmountL))
                    + (self.iirSampleCR * iirAmountL));
                lowSampleR = self.iirSampleDR;
                self.iirSampleGL = ((self.iirSampleGL * (((1) as f64) - iirAmountH))
                    + (inputSampleL * iirAmountH));
                self.iirSampleHL = ((self.iirSampleHL * (((1) as f64) - iirAmountH))
                    + (self.iirSampleGL * iirAmountH));
                midSampleL = (self.iirSampleHL - self.iirSampleDL);
                self.iirSampleGR = ((self.iirSampleGR * (((1) as f64) - iirAmountH))
                    + (inputSampleR * iirAmountH));
                self.iirSampleHR = ((self.iirSampleHR * (((1) as f64) - iirAmountH))
                    + (self.iirSampleGR * iirAmountH));
                midSampleR = (self.iirSampleHR - self.iirSampleDR);
                highSampleL = (inputSampleL - self.iirSampleHL);
                highSampleR = (inputSampleR - self.iirSampleHR);
            }
            self.fpFlip = (!self.fpFlip);
            if (lowSampleL > 1_f64) {
                lowSampleL = 1_f64;
            }
            if (lowSampleL < (-1_f64)) {
                lowSampleL = (-1_f64);
            }
            if (lowSampleR > 1_f64) {
                lowSampleR = 1_f64;
            }
            if (lowSampleR < (-1_f64)) {
                lowSampleR = (-1_f64);
            }
            lowSampleL -= ((lowSampleL * (fabs(lowSampleL) * 0.44800000000000001_f64))
                * (fabs(lowSampleL) * 0.44800000000000001_f64));
            lowSampleR -= ((lowSampleR * (fabs(lowSampleR) * 0.44800000000000001_f64))
                * (fabs(lowSampleR) * 0.44800000000000001_f64));
            lowSampleL *= drive;
            lowSampleR *= drive;
            if (highSampleL > 1_f64) {
                highSampleL = 1_f64;
            }
            if (highSampleL < (-1_f64)) {
                highSampleL = (-1_f64);
            }
            if (highSampleR > 1_f64) {
                highSampleR = 1_f64;
            }
            if (highSampleR < (-1_f64)) {
                highSampleR = (-1_f64);
            }
            highSampleL -= ((highSampleL * (fabs(highSampleL) * 0.59899999999999998_f64))
                * (fabs(highSampleL) * 0.59899999999999998_f64));
            highSampleR -= ((highSampleR * (fabs(highSampleR) * 0.59899999999999998_f64))
                * (fabs(highSampleR) * 0.59899999999999998_f64));
            highSampleL *= drive;
            highSampleR *= drive;
            midSampleL = (midSampleL * drive);
            midSampleR = (midSampleR * drive);
            let mut skew: f64 = (midSampleL - self.lastSampleL);
            self.lastSampleL = midSampleL;
            let mut bridgerectifier: f64 = fabs(skew);
            if (bridgerectifier > 3.1415926000000001_f64) {
                bridgerectifier = 3.1415926000000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (skew > ((0) as f64)) {
                skew = (bridgerectifier * 3.1415926000000001_f64);
            } else {
                skew = ((-bridgerectifier) * 3.1415926000000001_f64);
            }
            skew *= midSampleL;
            skew *= 1.5570796330000001_f64;
            bridgerectifier = fabs(midSampleL);
            bridgerectifier += skew;
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            bridgerectifier *= drive;
            bridgerectifier += skew;
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (midSampleL > ((0) as f64)) {
                midSampleL = bridgerectifier;
            } else {
                midSampleL = (-bridgerectifier);
            }
            skew = (midSampleR - self.lastSampleR);
            self.lastSampleR = midSampleR;
            bridgerectifier = fabs(skew);
            if (bridgerectifier > 3.1415926000000001_f64) {
                bridgerectifier = 3.1415926000000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (skew > ((0) as f64)) {
                skew = (bridgerectifier * 3.1415926000000001_f64);
            } else {
                skew = ((-bridgerectifier) * 3.1415926000000001_f64);
            }
            skew *= midSampleR;
            skew *= 1.5570796330000001_f64;
            bridgerectifier = fabs(midSampleR);
            bridgerectifier += skew;
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            bridgerectifier *= drive;
            bridgerectifier += skew;
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (midSampleR > ((0) as f64)) {
                midSampleR = bridgerectifier;
            } else {
                midSampleR = (-bridgerectifier);
            }
            inputSampleL = ((((lowSampleL + midSampleL) + highSampleL) / drive) * out);
            inputSampleR = ((((lowSampleR + midSampleR) + highSampleR) / drive) * out);
            if (wet != 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * dry));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * dry));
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
