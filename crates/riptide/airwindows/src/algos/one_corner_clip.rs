// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows OneCornerClip: port of `libs/airwindows/src/{OneCornerClip.h, OneCornerClip.cpp, OneCornerClipProc.cpp}` as shipped in Surge XT.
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

pub struct OneCornerClip {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    lastSampleL: f64,
    limitPosL: f64,
    limitNegL: f64,
    lastSampleR: f64,
    limitPosR: f64,
    limitNegR: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl OneCornerClip {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(OneCornerClip {
            base: AwBase::new(5),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            lastSampleL: 0.0,
            limitPosL: 0.0,
            limitNegL: 0.0,
            lastSampleR: 0.0,
            limitPosR: 0.0,
            limitNegR: 0.0,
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
        self.A = ((0.33333333333333331_f64) as f32);
        self.B = ((0.96599999999999997_f64) as f32);
        self.C = ((0.96599999999999997_f64) as f32);
        self.D = ((0.61799999999999999_f64) as f32);
        self.E = ((1_f64) as f32);
        self.lastSampleL = 0_f64;
        self.limitPosL = 0_f64;
        self.limitNegL = 0_f64;
        self.lastSampleR = 0_f64;
        self.limitPosR = 0_f64;
        self.limitNegR = 0_f64;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for OneCornerClip {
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
                    vst_strncpy(text, "+ Threshold");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "- Threshold");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Voicing");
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
                        (((((if isExternal { extVal } else { self.A }) as f64) * 36_f64) - 12_f64)
                            as f32),
                        text,
                    );
                    break 'sw1;
                }
                1 => {
                    self.base
                        .db2string((if isExternal { extVal } else { self.B }), text);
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
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        'sw1: {
            let __sw = index;
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 1 | 2);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                {
                    (*f) = (((v + 12_f64) / 36_f64) as f32);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 1 | 2) {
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

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        if (index <= 2) {
            vst_strncpy(text, "dB");
        } else {
            vst_strncpy(text, "%");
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
        let mut inputGain: f64 = pow(10_f64, (((((self.A) as f64) * 36_f64) - 12_f64) / 20_f64));
        let mut posThreshold: f64 = ((self.B) as f64);
        let mut posTargetL: f64 = posThreshold;
        let mut posTargetR: f64 = posThreshold;
        let mut negThreshold: f64 = ((-self.C) as f64);
        let mut negTargetL: f64 = negThreshold;
        let mut negTargetR: f64 = negThreshold;
        let mut voicing: f64 = ((self.D) as f64);
        if (voicing == 0.61799999999999999_f64) {
            voicing = 0.6180339887498949_f64;
        }
        if (overallscale > 0_f64) {
            voicing /= overallscale;
        }
        if (voicing < 0_f64) {
            voicing = 0_f64;
        }
        if (voicing > 1_f64) {
            voicing = 1_f64;
        }
        let mut inverseHardness: f64 = (1_f64 - voicing);
        let mut clipEngage: bool = false;
        let mut wet: f64 = ((self.E) as f64);
        let mut dry: f64 = (1_f64 - wet);
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            if (inputGain != 1_f64) {
                inputSampleL *= inputGain;
                inputSampleR *= inputGain;
                clipEngage = true;
            } else {
                clipEngage = false;
            }
            if (inputSampleL > posTargetL) {
                inputSampleL = ((self.lastSampleL * voicing) + (posThreshold * inverseHardness));
                posTargetL = inputSampleL;
                clipEngage = true;
            } else {
                posTargetL = posThreshold;
            }
            if (inputSampleR > posTargetR) {
                inputSampleR = ((self.lastSampleR * voicing) + (posThreshold * inverseHardness));
                posTargetR = inputSampleR;
                clipEngage = true;
            } else {
                posTargetR = posThreshold;
            }
            if (inputSampleL < negTargetL) {
                inputSampleL = ((self.lastSampleL * voicing) + (negThreshold * inverseHardness));
                negTargetL = inputSampleL;
                clipEngage = true;
            } else {
                negTargetL = negThreshold;
            }
            if (inputSampleR < negTargetR) {
                inputSampleR = ((self.lastSampleR * voicing) + (negThreshold * inverseHardness));
                negTargetR = inputSampleR;
                clipEngage = true;
            } else {
                negTargetR = negThreshold;
            }
            self.lastSampleL = inputSampleL;
            self.lastSampleR = inputSampleR;
            if (wet != 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * dry));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * dry));
            }
            if (((clipEngage) as i32) == ((false) as i32)) {
                inputSampleL = ((inputs0[in1]) as f64);
                inputSampleR = ((inputs1[in2]) as f64);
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
