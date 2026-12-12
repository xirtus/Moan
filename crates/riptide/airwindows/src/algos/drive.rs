// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Drive: port of `libs/airwindows/src/{Drive.h, Drive.cpp, DriveProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 4;

pub struct Drive {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    iirSampleAL: f64,
    iirSampleBL: f64,
    iirSampleAR: f64,
    iirSampleBR: f64,
    fpFlip: bool,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl Drive {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Drive {
            base: AwBase::new(4),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            iirSampleAL: 0.0,
            iirSampleBL: 0.0,
            iirSampleAR: 0.0,
            iirSampleBR: 0.0,
            fpFlip: false,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0_f64) as f32);
        self.B = ((0_f64) as f32);
        self.C = ((1_f64) as f32);
        self.D = ((1_f64) as f32);
        self.iirSampleAL = 0_f64;
        self.iirSampleBL = 0_f64;
        self.iirSampleAR = 0_f64;
        self.iirSampleBR = 0_f64;
        self.fpFlip = true;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for Drive {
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
                    vst_strncpy(text, "Highpass");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Output");
                    break 'sw1;
                }
                3 => {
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
                        ((((if isExternal { extVal } else { self.A }) as f64) * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                1 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.B }) as f64) * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                2 => {
                    self.base
                        .db2string((if isExternal { extVal } else { self.C }), text);
                    break 'sw1;
                }
                3 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.D }) as f64) * 100_f64) as f32),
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
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        if (index == 2) {
            (*f) = string2db(str, ((v) as f32));
        } else {
            (*f) = ((v / 100_f64) as f32);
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
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                3 => {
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
        let mut driveone: f64 = pow((((self.A) as f64) * 2_f64), ((2) as f64));
        let mut iirAmount: f64 = (pow(((self.B) as f64), ((3) as f64)) / overallscale);
        let mut output: f64 = ((self.C) as f64);
        let mut wet: f64 = ((self.D) as f64);
        let mut dry: f64 = (1_f64 - wet);
        let mut glitch: f64 = 0.59999999999999998_f64;
        let mut out: f64 = 0.0;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            if self.fpFlip {
                self.iirSampleAL =
                    ((self.iirSampleAL * (1_f64 - iirAmount)) + (inputSampleL * iirAmount));
                inputSampleL -= self.iirSampleAL;
                self.iirSampleAR =
                    ((self.iirSampleAR * (1_f64 - iirAmount)) + (inputSampleR * iirAmount));
                inputSampleR -= self.iirSampleAR;
            } else {
                self.iirSampleBL =
                    ((self.iirSampleBL * (1_f64 - iirAmount)) + (inputSampleL * iirAmount));
                inputSampleL -= self.iirSampleBL;
                self.iirSampleBR =
                    ((self.iirSampleBR * (1_f64 - iirAmount)) + (inputSampleR * iirAmount));
                inputSampleR -= self.iirSampleBR;
            }
            self.fpFlip = (!self.fpFlip);
            if (inputSampleL > 1_f64) {
                inputSampleL = 1_f64;
            }
            if (inputSampleL < (-1_f64)) {
                inputSampleL = (-1_f64);
            }
            if (inputSampleR > 1_f64) {
                inputSampleR = 1_f64;
            }
            if (inputSampleR < (-1_f64)) {
                inputSampleR = (-1_f64);
            }
            out = driveone;
            while (out > glitch) {
                out -= glitch;
                inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * glitch))
                    * (fabs(inputSampleL) * glitch));
                inputSampleL *= (1_f64 + glitch);
                inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * glitch))
                    * (fabs(inputSampleR) * glitch));
                inputSampleR *= (1_f64 + glitch);
            }
            inputSampleL -=
                ((inputSampleL * (fabs(inputSampleL) * out)) * (fabs(inputSampleL) * out));
            inputSampleL *= (1_f64 + out);
            inputSampleR -=
                ((inputSampleR * (fabs(inputSampleR) * out)) * (fabs(inputSampleR) * out));
            inputSampleR *= (1_f64 + out);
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
