// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows HardVacuum: port of `libs/airwindows/src/{HardVacuum.h, HardVacuum.cpp, HardVacuumProc.cpp}` as shipped in Surge XT.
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

pub struct HardVacuum {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    lastSampleL: f64,
    lastSampleR: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl HardVacuum {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(HardVacuum {
            base: AwBase::new(5),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            lastSampleL: 0.0,
            lastSampleR: 0.0,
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
        self.B = ((0_f64) as f32);
        self.C = ((0_f64) as f32);
        self.D = ((1_f64) as f32);
        self.E = ((1_f64) as f32);
        self.lastSampleL = 0_f64;
        self.lastSampleR = 0_f64;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for HardVacuum {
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
                    vst_strncpy(text, "Drive");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Warmth");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Aura");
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
                    self.base.db2string(
                        ((((if isExternal { extVal } else { self.A }) as f64) * 2_f64) as f32),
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
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.C }) as f64) * 100_f64) as f32),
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
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        'sw1: {
            let __sw = index;
            let mut __ft = false;
            let __any = matches!(__sw, 0 | 3);
            if __ft || matches!(__sw, 0) {
                __ft = true;
                {
                    (*f) = ((((string2db(str, ((v) as f32))) as f64) * 0.5_f64) as f32);
                    break 'sw1;
                }
            }
            if __ft || matches!(__sw, 3) {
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
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    vst_strncpy(text, "dB");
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
        let mut multistage: f64 = (((self.A) as f64) * 2_f64);
        if (multistage > ((1) as f64)) {
            multistage *= multistage;
        }
        let mut countdown: f64 = 0.0;
        let mut warmth: f64 = ((self.B) as f64);
        let mut invwarmth: f64 = (1_f64 - warmth);
        warmth /= 1.5707963300000001_f64;
        let mut aura: f64 = (((self.C) as f64) * 3.1415926000000001_f64);
        let mut out: f64 = ((self.D) as f64);
        let mut wet: f64 = ((self.E) as f64);
        let mut dry: f64 = (1_f64 - wet);
        let mut drive: f64 = 0.0;
        let mut positive: f64 = 0.0;
        let mut negative: f64 = 0.0;
        let mut bridgerectifierL: f64 = 0.0;
        let mut bridgerectifierR: f64 = 0.0;
        let mut skewL: f64 = 0.0;
        let mut skewR: f64 = 0.0;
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
            skewL = (inputSampleL - self.lastSampleL);
            skewR = (inputSampleR - self.lastSampleR);
            self.lastSampleL = inputSampleL;
            self.lastSampleR = inputSampleR;
            bridgerectifierL = fabs(skewL);
            bridgerectifierR = fabs(skewR);
            if (bridgerectifierL > 3.1415926000000001_f64) {
                bridgerectifierL = 3.1415926000000001_f64;
            }
            if (bridgerectifierR > 3.1415926000000001_f64) {
                bridgerectifierR = 3.1415926000000001_f64;
            }
            bridgerectifierL = sin(bridgerectifierL);
            bridgerectifierR = sin(bridgerectifierR);
            if (skewL > ((0) as f64)) {
                skewL = (bridgerectifierL * aura);
            } else {
                skewL = ((-bridgerectifierL) * aura);
            }
            if (skewR > ((0) as f64)) {
                skewR = (bridgerectifierR * aura);
            } else {
                skewR = ((-bridgerectifierR) * aura);
            }
            skewL *= inputSampleL;
            skewR *= inputSampleR;
            skewL *= 1.5570796330000001_f64;
            skewR *= 1.5570796330000001_f64;
            countdown = multistage;
            while (countdown > ((0) as f64)) {
                if (countdown > 1_f64) {
                    drive = 1.5570796330000001_f64;
                } else {
                    drive = (countdown * (1_f64 + (0.55707963299999996_f64 * invwarmth)));
                }
                positive = (drive - warmth);
                negative = (drive + warmth);
                bridgerectifierL = fabs(inputSampleL);
                bridgerectifierR = fabs(inputSampleR);
                bridgerectifierL += skewL;
                bridgerectifierR += skewR;
                if (bridgerectifierL > 1.5707963300000001_f64) {
                    bridgerectifierL = 1.5707963300000001_f64;
                }
                if (bridgerectifierR > 1.5707963300000001_f64) {
                    bridgerectifierR = 1.5707963300000001_f64;
                }
                bridgerectifierL = sin(bridgerectifierL);
                bridgerectifierR = sin(bridgerectifierR);
                bridgerectifierL *= drive;
                bridgerectifierR *= drive;
                bridgerectifierL += skewL;
                bridgerectifierR += skewR;
                if (bridgerectifierL > 1.5707963300000001_f64) {
                    bridgerectifierL = 1.5707963300000001_f64;
                }
                if (bridgerectifierR > 1.5707963300000001_f64) {
                    bridgerectifierR = 1.5707963300000001_f64;
                }
                bridgerectifierL = sin(bridgerectifierL);
                bridgerectifierR = sin(bridgerectifierR);
                if (inputSampleL > ((0) as f64)) {
                    inputSampleL = ((inputSampleL * ((((1) as f64) - positive) + skewL))
                        + (bridgerectifierL * (positive + skewL)));
                } else {
                    inputSampleL = ((inputSampleL * ((((1) as f64) - negative) + skewL))
                        - (bridgerectifierL * (negative + skewL)));
                }
                if (inputSampleR > ((0) as f64)) {
                    inputSampleR = ((inputSampleR * ((((1) as f64) - positive) + skewR))
                        + (bridgerectifierR * (positive + skewR)));
                } else {
                    inputSampleR = ((inputSampleR * ((((1) as f64) - negative) + skewR))
                        - (bridgerectifierR * (negative + skewR)));
                }
                countdown -= 1_f64;
            }
            if (out != 1_f64) {
                inputSampleL *= out;
                inputSampleR *= out;
            }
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
