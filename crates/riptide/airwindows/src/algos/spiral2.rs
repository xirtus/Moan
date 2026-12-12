// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Spiral2: port of `libs/airwindows/src/{Spiral2.h, Spiral2.cpp, Spiral2Proc.cpp}` as shipped in Surge XT.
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

pub struct Spiral2 {
    pub base: AwBase,
    iirSampleAL: f64,
    iirSampleBL: f64,
    prevSampleL: f64,
    fpNShapeL: f64,
    iirSampleAR: f64,
    iirSampleBR: f64,
    prevSampleR: f64,
    fpNShapeR: f64,
    flip: bool,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl Spiral2 {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Spiral2 {
            base: AwBase::new(5),
            iirSampleAL: 0.0,
            iirSampleBL: 0.0,
            prevSampleL: 0.0,
            fpNShapeL: 0.0,
            iirSampleAR: 0.0,
            iirSampleBR: 0.0,
            prevSampleR: 0.0,
            fpNShapeR: 0.0,
            flip: false,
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
        self.B = ((0_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((1_f64) as f32);
        self.E = ((1_f64) as f32);
        self.iirSampleAL = 0_f64;
        self.iirSampleBL = 0_f64;
        self.prevSampleL = 0_f64;
        self.fpNShapeL = 0_f64;
        self.iirSampleAR = 0_f64;
        self.iirSampleBR = 0_f64;
        self.prevSampleR = 0_f64;
        self.fpNShapeR = 0_f64;
        self.flip = true;
    }
}

impl AirWin for Spiral2 {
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
                    vst_strncpy(text, "Input");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Highpass");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Presence");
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
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 1 | 2 | 3 | 4);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                {
                    let mut v: f32 =
                        ((((if isExternal { extVal } else { self.A }) as f64) * 2_f64) as f32);
                    if (((v) as f64) > 1.996_f64) {
                        v = ((1.996_f64) as f32);
                    }
                    self.base.db2string(v, text);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 1) {
                __ft = true;
                self.base.float2string(
                    ((((if isExternal { extVal } else { self.B }) as f64) * 100_f64) as f32),
                    text,
                );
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
            if __ft || matches!(__sw, 3) {
                __ft = true;
                self.base
                    .db2string((if isExternal { extVal } else { self.D }), text);
                break 'sw1;
            }
            if __ft || matches!(__sw, 4) {
                __ft = true;
                self.base.float2string(
                    ((((if isExternal { extVal } else { self.E }) as f64) * 100_f64) as f32),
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
        if ((index == 0) || (index == 3)) {
            vst_strncpy(text, "dB");
        } else {
            vst_strncpy(text, "%");
        }
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        if (index == 0) {
            (*f) = ((((string2db(str, ((v) as f32))) as f64) * 0.5_f64) as f32);
        } else if (index == 3) {
            (*f) = string2db(str, ((v) as f32));
        } else {
            (*f) = ((v / 100_f64) as f32);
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
        let mut gain: f64 = pow((((self.A) as f64) * 2_f64), 2_f64);
        let mut iirAmount: f64 = (pow(((self.B) as f64), 3_f64) / overallscale);
        let mut presence: f64 = ((self.C) as f64);
        let mut output: f64 = ((self.D) as f64);
        let mut wet: f64 = ((self.E) as f64);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            if (gain != 1_f64) {
                inputSampleL *= gain;
                inputSampleR *= gain;
                self.prevSampleL *= gain;
                self.prevSampleR *= gain;
            }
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
            let mut presenceSampleL: f64 = (sin((inputSampleL * fabs(self.prevSampleL)))
                / (if (self.prevSampleL == 0_f64) {
                    ((1) as f64)
                } else {
                    fabs(self.prevSampleL)
                }));
            let mut presenceSampleR: f64 = (sin((inputSampleR * fabs(self.prevSampleR)))
                / (if (self.prevSampleR == 0_f64) {
                    ((1) as f64)
                } else {
                    fabs(self.prevSampleR)
                }));
            inputSampleL = (sin((inputSampleL * fabs(inputSampleL)))
                / (if (inputSampleL == 0_f64) {
                    ((1) as f64)
                } else {
                    fabs(inputSampleL)
                }));
            inputSampleR = (sin((inputSampleR * fabs(inputSampleR)))
                / (if (inputSampleR == 0_f64) {
                    ((1) as f64)
                } else {
                    fabs(inputSampleR)
                }));
            if (output < 1_f64) {
                inputSampleL *= output;
                inputSampleR *= output;
                presenceSampleL *= output;
                presenceSampleR *= output;
            }
            if (presence > 0_f64) {
                inputSampleL = ((inputSampleL * (1_f64 - presence)) + (presenceSampleL * presence));
                inputSampleR = ((inputSampleR * (1_f64 - presence)) + (presenceSampleR * presence));
            }
            if (wet < 1_f64) {
                inputSampleL = ((drySampleL * (1_f64 - wet)) + (inputSampleL * wet));
                inputSampleR = ((drySampleR * (1_f64 - wet)) + (inputSampleR * wet));
            }
            self.prevSampleL = drySampleL;
            self.prevSampleR = drySampleR;
            self.flip = (!self.flip);
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
