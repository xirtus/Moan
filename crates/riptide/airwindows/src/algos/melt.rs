// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Melt: port of `libs/airwindows/src/{Melt.h, Melt.cpp, MeltProc.cpp}` as shipped in Surge XT.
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

pub struct Melt {
    pub base: AwBase,
    dL: Vec<f32>,
    dR: Vec<f32>,
    combineL: f32,
    combineR: f32,
    scalefactorL: f32,
    scalefactorR: f32,
    minTap: [i32; 32],
    maxTap: [i32; 32],
    position: [i32; 32],
    stepTap: [i32; 32],
    stepCount: i32,
    slowCount: i32,
    gcount: i32,
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl Melt {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Melt {
            base: AwBase::new(4),
            dL: vec![0.0; 32002],
            dR: vec![0.0; 32002],
            combineL: 0.0,
            combineR: 0.0,
            scalefactorL: 0.0,
            scalefactorR: 0.0,
            minTap: [0; 32],
            maxTap: [0; 32],
            position: [0; 32],
            stepTap: [0; 32],
            stepCount: 0,
            slowCount: 0,
            gcount: 0,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.25_f64) as f32);
        self.B = ((0.75_f64) as f32);
        self.C = ((1_f64) as f32);
        self.D = ((1_f64) as f32);
        {
            let mut count: i32 = 0;
            while (count < 32001) {
                self.dL[(count) as usize] = ((0) as f32);
                self.dR[(count) as usize] = ((0) as f32);
                count = count.wrapping_add(1);
            }
        }
        self.combineL = ((0) as f32);
        self.combineR = ((0) as f32);
        self.scalefactorL = ((0.99899999999999999_f64) as f32);
        self.scalefactorR = ((0.99899999999999999_f64) as f32);
        {
            let mut count: i32 = 0;
            while (count < 31) {
                self.minTap[(count) as usize] = 0;
                self.maxTap[(count) as usize] = 0;
                self.position[(count) as usize] = 1;
                self.stepTap[(count) as usize] = 1;
                count = count.wrapping_add(1);
            }
        }
        self.stepCount = 0;
        self.slowCount = 0;
        self.gcount = 0;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for Melt {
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
                    vst_strncpy(text, "Depth");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Range");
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

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        if (index == 2) {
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
        if (index == 2) {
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
        let mut rate: f64 = (((1) as f64) / (pow(((self.A) as f64), ((2) as f64)) + 0.001_f64));
        let mut depthB: f64 = ((((self.B) as f64) * 139.5_f64) + ((2) as f64));
        let mut depthA: f64 = (depthB * (1_f64 - ((self.A) as f64)));
        let mut output: f64 = (((self.C) as f64) * 0.050000000000000003_f64);
        let mut wet: f64 = ((self.D) as f64);
        let mut dry: f64 = (1_f64 - wet);
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        self.minTap[0] = ((floor((((2) as f64) * depthA))) as i32);
        self.maxTap[0] = ((floor((((2) as f64) * depthB))) as i32);
        self.minTap[1] = ((floor((((3) as f64) * depthA))) as i32);
        self.maxTap[1] = ((floor((((3) as f64) * depthB))) as i32);
        self.minTap[2] = ((floor((((5) as f64) * depthA))) as i32);
        self.maxTap[2] = ((floor((((5) as f64) * depthB))) as i32);
        self.minTap[3] = ((floor((((7) as f64) * depthA))) as i32);
        self.maxTap[3] = ((floor((((7) as f64) * depthB))) as i32);
        self.minTap[4] = ((floor((((11) as f64) * depthA))) as i32);
        self.maxTap[4] = ((floor((((11) as f64) * depthB))) as i32);
        self.minTap[5] = ((floor((((13) as f64) * depthA))) as i32);
        self.maxTap[5] = ((floor((((13) as f64) * depthB))) as i32);
        self.minTap[6] = ((floor((((17) as f64) * depthA))) as i32);
        self.maxTap[6] = ((floor((((17) as f64) * depthB))) as i32);
        self.minTap[7] = ((floor((((19) as f64) * depthA))) as i32);
        self.maxTap[7] = ((floor((((19) as f64) * depthB))) as i32);
        self.minTap[8] = ((floor((((23) as f64) * depthA))) as i32);
        self.maxTap[8] = ((floor((((23) as f64) * depthB))) as i32);
        self.minTap[9] = ((floor((((29) as f64) * depthA))) as i32);
        self.maxTap[9] = ((floor((((29) as f64) * depthB))) as i32);
        self.minTap[10] = ((floor((((31) as f64) * depthA))) as i32);
        self.maxTap[10] = ((floor((((31) as f64) * depthB))) as i32);
        self.minTap[11] = ((floor((((37) as f64) * depthA))) as i32);
        self.maxTap[11] = ((floor((((37) as f64) * depthB))) as i32);
        self.minTap[12] = ((floor((((41) as f64) * depthA))) as i32);
        self.maxTap[12] = ((floor((((41) as f64) * depthB))) as i32);
        self.minTap[13] = ((floor((((43) as f64) * depthA))) as i32);
        self.maxTap[13] = ((floor((((43) as f64) * depthB))) as i32);
        self.minTap[14] = ((floor((((47) as f64) * depthA))) as i32);
        self.maxTap[14] = ((floor((((47) as f64) * depthB))) as i32);
        self.minTap[15] = ((floor((((53) as f64) * depthA))) as i32);
        self.maxTap[15] = ((floor((((53) as f64) * depthB))) as i32);
        self.minTap[16] = ((floor((((59) as f64) * depthA))) as i32);
        self.maxTap[16] = ((floor((((59) as f64) * depthB))) as i32);
        self.minTap[17] = ((floor((((61) as f64) * depthA))) as i32);
        self.maxTap[17] = ((floor((((61) as f64) * depthB))) as i32);
        self.minTap[18] = ((floor((((67) as f64) * depthA))) as i32);
        self.maxTap[18] = ((floor((((67) as f64) * depthB))) as i32);
        self.minTap[19] = ((floor((((71) as f64) * depthA))) as i32);
        self.maxTap[19] = ((floor((((71) as f64) * depthB))) as i32);
        self.minTap[20] = ((floor((((73) as f64) * depthA))) as i32);
        self.maxTap[20] = ((floor((((73) as f64) * depthB))) as i32);
        self.minTap[21] = ((floor((((79) as f64) * depthA))) as i32);
        self.maxTap[21] = ((floor((((79) as f64) * depthB))) as i32);
        self.minTap[22] = ((floor((((83) as f64) * depthA))) as i32);
        self.maxTap[22] = ((floor((((83) as f64) * depthB))) as i32);
        self.minTap[23] = ((floor((((89) as f64) * depthA))) as i32);
        self.maxTap[23] = ((floor((((89) as f64) * depthB))) as i32);
        self.minTap[24] = ((floor((((97) as f64) * depthA))) as i32);
        self.maxTap[24] = ((floor((((97) as f64) * depthB))) as i32);
        self.minTap[25] = ((floor((((101) as f64) * depthA))) as i32);
        self.maxTap[25] = ((floor((((101) as f64) * depthB))) as i32);
        self.minTap[26] = ((floor((((103) as f64) * depthA))) as i32);
        self.maxTap[26] = ((floor((((103) as f64) * depthB))) as i32);
        self.minTap[27] = ((floor((((107) as f64) * depthA))) as i32);
        self.maxTap[27] = ((floor((((107) as f64) * depthB))) as i32);
        self.minTap[28] = ((floor((((109) as f64) * depthA))) as i32);
        self.maxTap[28] = ((floor((((109) as f64) * depthB))) as i32);
        self.minTap[29] = ((floor((((113) as f64) * depthA))) as i32);
        self.maxTap[29] = ((floor((((113) as f64) * depthB))) as i32);
        self.minTap[30] = ((floor((((117) as f64) * depthA))) as i32);
        self.maxTap[30] = ((floor((((117) as f64) * depthB))) as i32);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            if ((self.gcount < 0) || (self.gcount > 16000)) {
                self.gcount = 16000;
            }
            self.dL[((self.gcount).wrapping_add(16000)) as usize] = {
                let __t = ((inputSampleL) as f32);
                self.dL[(self.gcount) as usize] = __t;
                __t
            };
            self.dR[((self.gcount).wrapping_add(16000)) as usize] = {
                let __t = ((inputSampleR) as f32);
                self.dR[(self.gcount) as usize] = __t;
                __t
            };
            if ((((self.slowCount) as f64) > rate) || (self.slowCount < 0)) {
                self.slowCount = 0;
                self.stepCount = self.stepCount.wrapping_add(1);
                if ((self.stepCount > 29) || (self.stepCount < 0)) {
                    self.stepCount = 0;
                }
                self.position[(self.stepCount) as usize] = (self.position
                    [(self.stepCount) as usize])
                    .wrapping_add(self.stepTap[(self.stepCount) as usize]);
                if (self.position[(self.stepCount) as usize]
                    < self.minTap[(self.stepCount) as usize])
                {
                    self.position[(self.stepCount) as usize] =
                        self.minTap[(self.stepCount) as usize];
                    self.stepTap[(self.stepCount) as usize] = 1;
                }
                if (self.position[(self.stepCount) as usize]
                    > self.maxTap[(self.stepCount) as usize])
                {
                    self.position[(self.stepCount) as usize] =
                        self.maxTap[(self.stepCount) as usize];
                    self.stepTap[(self.stepCount) as usize] = (-1);
                }
            }
            self.scalefactorL = ((((self.scalefactorL) as f64) * 0.99990000000000001_f64) as f32);
            self.scalefactorL = ((((self.scalefactorL) as f64)
                + ((100_f64 - ((fabsf(self.combineL)) as f64)) * 9.9999999999999995E-7_f64))
                as f32);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[29])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[28])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[27])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[26])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[25])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[24])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[23])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[22])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[21])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[20])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[19])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[18])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[17])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[16])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[15])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[14])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[13])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[12])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[11])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[10])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[9])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[8])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[7])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[6])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[5])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[4])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[3])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[2])) as usize]);
            self.combineL *= self.scalefactorL;
            self.combineL -= (self.dL[((self.gcount).wrapping_add(self.position[1])) as usize]);
            self.combineL += (self.dL[((self.gcount).wrapping_add(self.position[0])) as usize]);
            inputSampleL = ((self.combineL) as f64);
            self.scalefactorR = ((((self.scalefactorR) as f64) * 0.99990000000000001_f64) as f32);
            self.scalefactorR = ((((self.scalefactorR) as f64)
                + ((100_f64 - ((fabsf(self.combineR)) as f64)) * 9.9999999999999995E-7_f64))
                as f32);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[29])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[28])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[27])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[26])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[25])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[24])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[23])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[22])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[21])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[20])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[19])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[18])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[17])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[16])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[15])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[14])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[13])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[12])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[11])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[10])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[9])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[8])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[7])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[6])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[5])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[4])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[3])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[2])) as usize]);
            self.combineR *= self.scalefactorR;
            self.combineR -= (self.dR[((self.gcount).wrapping_add(self.position[1])) as usize]);
            self.combineR += (self.dR[((self.gcount).wrapping_add(self.position[0])) as usize]);
            inputSampleR = ((self.combineR) as f64);
            self.gcount = self.gcount.wrapping_sub(1);
            self.slowCount = self.slowCount.wrapping_add(1);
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
