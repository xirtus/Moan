// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows BassDrive: port of `libs/airwindows/src/{BassDrive.h, BassDrive.cpp, BassDriveProc.cpp}` as shipped in Surge XT.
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

pub struct BassDrive {
    pub base: AwBase,
    fpd: u32,
    presenceInAL: [f64; 7],
    presenceOutAL: [f64; 7],
    highInAL: [f64; 7],
    highOutAL: [f64; 7],
    midInAL: [f64; 7],
    midOutAL: [f64; 7],
    lowInAL: [f64; 7],
    lowOutAL: [f64; 7],
    presenceInBL: [f64; 7],
    presenceOutBL: [f64; 7],
    highInBL: [f64; 7],
    highOutBL: [f64; 7],
    midInBL: [f64; 7],
    midOutBL: [f64; 7],
    lowInBL: [f64; 7],
    lowOutBL: [f64; 7],
    presenceInAR: [f64; 7],
    presenceOutAR: [f64; 7],
    highInAR: [f64; 7],
    highOutAR: [f64; 7],
    midInAR: [f64; 7],
    midOutAR: [f64; 7],
    lowInAR: [f64; 7],
    lowOutAR: [f64; 7],
    presenceInBR: [f64; 7],
    presenceOutBR: [f64; 7],
    highInBR: [f64; 7],
    highOutBR: [f64; 7],
    midInBR: [f64; 7],
    midOutBR: [f64; 7],
    lowInBR: [f64; 7],
    lowOutBR: [f64; 7],
    flip: bool,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl BassDrive {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(BassDrive {
            base: AwBase::new(5),
            fpd: 0,
            presenceInAL: [0.0; 7],
            presenceOutAL: [0.0; 7],
            highInAL: [0.0; 7],
            highOutAL: [0.0; 7],
            midInAL: [0.0; 7],
            midOutAL: [0.0; 7],
            lowInAL: [0.0; 7],
            lowOutAL: [0.0; 7],
            presenceInBL: [0.0; 7],
            presenceOutBL: [0.0; 7],
            highInBL: [0.0; 7],
            highOutBL: [0.0; 7],
            midInBL: [0.0; 7],
            midOutBL: [0.0; 7],
            lowInBL: [0.0; 7],
            lowOutBL: [0.0; 7],
            presenceInAR: [0.0; 7],
            presenceOutAR: [0.0; 7],
            highInAR: [0.0; 7],
            highOutAR: [0.0; 7],
            midInAR: [0.0; 7],
            midOutAR: [0.0; 7],
            lowInAR: [0.0; 7],
            lowOutAR: [0.0; 7],
            presenceInBR: [0.0; 7],
            presenceOutBR: [0.0; 7],
            highInBR: [0.0; 7],
            highOutBR: [0.0; 7],
            midInBR: [0.0; 7],
            midOutBR: [0.0; 7],
            lowInBR: [0.0; 7],
            lowOutBR: [0.0; 7],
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
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((0.5_f64) as f32);
        self.E = ((0.5_f64) as f32);
        {
            let mut fcount: i32 = 0;
            while (fcount < 7) {
                self.presenceInAL[(fcount) as usize] = 0_f64;
                self.presenceOutAL[(fcount) as usize] = 0_f64;
                self.highInAL[(fcount) as usize] = 0_f64;
                self.highOutAL[(fcount) as usize] = 0_f64;
                self.midInAL[(fcount) as usize] = 0_f64;
                self.midOutAL[(fcount) as usize] = 0_f64;
                self.lowInAL[(fcount) as usize] = 0_f64;
                self.lowOutAL[(fcount) as usize] = 0_f64;
                self.presenceInBL[(fcount) as usize] = 0_f64;
                self.presenceOutBL[(fcount) as usize] = 0_f64;
                self.highInBL[(fcount) as usize] = 0_f64;
                self.highOutBL[(fcount) as usize] = 0_f64;
                self.midInBL[(fcount) as usize] = 0_f64;
                self.midOutBL[(fcount) as usize] = 0_f64;
                self.lowInBL[(fcount) as usize] = 0_f64;
                self.lowOutBL[(fcount) as usize] = 0_f64;
                self.presenceInAR[(fcount) as usize] = 0_f64;
                self.presenceOutAR[(fcount) as usize] = 0_f64;
                self.highInAR[(fcount) as usize] = 0_f64;
                self.highOutAR[(fcount) as usize] = 0_f64;
                self.midInAR[(fcount) as usize] = 0_f64;
                self.midOutAR[(fcount) as usize] = 0_f64;
                self.lowInAR[(fcount) as usize] = 0_f64;
                self.lowOutAR[(fcount) as usize] = 0_f64;
                self.presenceInBR[(fcount) as usize] = 0_f64;
                self.presenceOutBR[(fcount) as usize] = 0_f64;
                self.highInBR[(fcount) as usize] = 0_f64;
                self.highOutBR[(fcount) as usize] = 0_f64;
                self.midInBR[(fcount) as usize] = 0_f64;
                self.midOutBR[(fcount) as usize] = 0_f64;
                self.lowInBR[(fcount) as usize] = 0_f64;
                self.lowOutBR[(fcount) as usize] = 0_f64;
                fcount = fcount.wrapping_add(1);
            }
        }
        self.flip = false;
        self.fpd = ((17) as u32);
    }
}

impl AirWin for BassDrive {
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
                    vst_strncpy(text, "Presence");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "High");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Mid");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Low");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Drive");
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
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.C }) as f64) * 100_f64) as f32),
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

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        vst_strncpy(text, "%");
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f32 = ((atof(str)) as f32);
        (*f) = ((((v) as f64) / 100_f64) as f32);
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
        let mut sumL: f64 = 0.0;
        let mut sumR: f64 = 0.0;
        let mut presence: f64 = (pow(((self.A) as f64), ((5) as f64)) * 8_f64);
        let mut high: f64 = (pow(((self.B) as f64), ((3) as f64)) * 4_f64);
        let mut mid: f64 = pow(((self.C) as f64), ((2) as f64));
        let mut low: f64 = (((self.D) as f64) / 4_f64);
        let mut drive: f64 = (((self.E) as f64) * 2_f64);
        let mut bridgerectifier: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            sumL = 0_f64;
            sumR = 0_f64;
            if self.flip {
                self.presenceInAL[0] = self.presenceInAL[1];
                self.presenceInAL[1] = self.presenceInAL[2];
                self.presenceInAL[2] = self.presenceInAL[3];
                self.presenceInAL[3] = self.presenceInAL[4];
                self.presenceInAL[4] = self.presenceInAL[5];
                self.presenceInAL[5] = self.presenceInAL[6];
                self.presenceInAL[6] = (inputSampleL * presence);
                self.presenceOutAL[2] = self.presenceOutAL[3];
                self.presenceOutAL[3] = self.presenceOutAL[4];
                self.presenceOutAL[4] = self.presenceOutAL[5];
                self.presenceOutAL[5] = self.presenceOutAL[6];
                self.presenceOutAL[6] = ((((((((self.presenceInAL[0] + self.presenceInAL[6])
                    + (1.9152966321_f64 * (self.presenceInAL[1] + self.presenceInAL[5])))
                    - (self.presenceInAL[2] + self.presenceInAL[4]))
                    - (3.8305932641_f64 * self.presenceInAL[3]))
                    + ((-0.28282146149999998_f64) * self.presenceOutAL[2]))
                    + (0.26130699629999998_f64 * self.presenceOutAL[3]))
                    + ((-0.86281938520000001_f64) * self.presenceOutAL[4]))
                    + (0.53871643889999998_f64 * self.presenceOutAL[5]));
                bridgerectifier = fabs(self.presenceOutAL[6]);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (self.presenceOutAL[6] > 0_f64) {
                    sumL += bridgerectifier;
                } else {
                    sumL -= bridgerectifier;
                }
                self.presenceInAR[0] = self.presenceInAR[1];
                self.presenceInAR[1] = self.presenceInAR[2];
                self.presenceInAR[2] = self.presenceInAR[3];
                self.presenceInAR[3] = self.presenceInAR[4];
                self.presenceInAR[4] = self.presenceInAR[5];
                self.presenceInAR[5] = self.presenceInAR[6];
                self.presenceInAR[6] = (inputSampleR * presence);
                self.presenceOutAR[2] = self.presenceOutAR[3];
                self.presenceOutAR[3] = self.presenceOutAR[4];
                self.presenceOutAR[4] = self.presenceOutAR[5];
                self.presenceOutAR[5] = self.presenceOutAR[6];
                self.presenceOutAR[6] = ((((((((self.presenceInAR[0] + self.presenceInAR[6])
                    + (1.9152966321_f64 * (self.presenceInAR[1] + self.presenceInAR[5])))
                    - (self.presenceInAR[2] + self.presenceInAR[4]))
                    - (3.8305932641_f64 * self.presenceInAR[3]))
                    + ((-0.28282146149999998_f64) * self.presenceOutAR[2]))
                    + (0.26130699629999998_f64 * self.presenceOutAR[3]))
                    + ((-0.86281938520000001_f64) * self.presenceOutAR[4]))
                    + (0.53871643889999998_f64 * self.presenceOutAR[5]));
                bridgerectifier = fabs(self.presenceOutAR[6]);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (self.presenceOutAR[6] > 0_f64) {
                    sumR += bridgerectifier;
                } else {
                    sumR -= bridgerectifier;
                }
                self.highInAL[0] = self.highInAL[1];
                self.highInAL[1] = self.highInAL[2];
                self.highInAL[2] = self.highInAL[3];
                self.highInAL[3] = self.highInAL[4];
                self.highInAL[4] = self.highInAL[5];
                self.highInAL[5] = self.highInAL[6];
                bridgerectifier = (fabs(inputSampleL) * high);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleL > 0_f64) {
                    self.highInAL[6] = bridgerectifier;
                } else {
                    self.highInAL[6] = (-bridgerectifier);
                }
                self.highInAL[6] *= high;
                self.highOutAL[2] = self.highOutAL[3];
                self.highOutAL[3] = self.highOutAL[4];
                self.highOutAL[4] = self.highOutAL[5];
                self.highOutAL[5] = self.highOutAL[6];
                self.highOutAL[6] = ((((((((self.highInAL[0] + self.highInAL[6])
                    - (0.51419674329999998_f64 * (self.highInAL[1] + self.highInAL[5])))
                    - (self.highInAL[2] + self.highInAL[4]))
                    + (1.0283934866_f64 * self.highInAL[3]))
                    + ((-0.28282146149999998_f64) * self.highOutAL[2]))
                    + (1.0195930908999999_f64 * self.highOutAL[3]))
                    + ((-1.9633013869_f64) * self.highOutAL[4]))
                    + (2.1020162751_f64 * self.highOutAL[5]));
                bridgerectifier = fabs(self.highOutAL[6]);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (self.highOutAL[6] > 0_f64) {
                    sumL += bridgerectifier;
                } else {
                    sumL -= bridgerectifier;
                }
                self.highInAR[0] = self.highInAR[1];
                self.highInAR[1] = self.highInAR[2];
                self.highInAR[2] = self.highInAR[3];
                self.highInAR[3] = self.highInAR[4];
                self.highInAR[4] = self.highInAR[5];
                self.highInAR[5] = self.highInAR[6];
                bridgerectifier = (fabs(inputSampleR) * high);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleR > 0_f64) {
                    self.highInAR[6] = bridgerectifier;
                } else {
                    self.highInAR[6] = (-bridgerectifier);
                }
                self.highInAR[6] *= high;
                self.highOutAR[2] = self.highOutAR[3];
                self.highOutAR[3] = self.highOutAR[4];
                self.highOutAR[4] = self.highOutAR[5];
                self.highOutAR[5] = self.highOutAR[6];
                self.highOutAR[6] = ((((((((self.highInAR[0] + self.highInAR[6])
                    - (0.51419674329999998_f64 * (self.highInAR[1] + self.highInAR[5])))
                    - (self.highInAR[2] + self.highInAR[4]))
                    + (1.0283934866_f64 * self.highInAR[3]))
                    + ((-0.28282146149999998_f64) * self.highOutAR[2]))
                    + (1.0195930908999999_f64 * self.highOutAR[3]))
                    + ((-1.9633013869_f64) * self.highOutAR[4]))
                    + (2.1020162751_f64 * self.highOutAR[5]));
                bridgerectifier = fabs(self.highOutAR[6]);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (self.highOutAR[6] > 0_f64) {
                    sumR += bridgerectifier;
                } else {
                    sumR -= bridgerectifier;
                }
                self.midInAL[0] = self.midInAL[1];
                self.midInAL[1] = self.midInAL[2];
                self.midInAL[2] = self.midInAL[3];
                self.midInAL[3] = self.midInAL[4];
                self.midInAL[4] = self.midInAL[5];
                self.midInAL[5] = self.midInAL[6];
                bridgerectifier = (fabs(inputSampleL) * mid);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleL > 0_f64) {
                    self.midInAL[6] = bridgerectifier;
                } else {
                    self.midInAL[6] = (-bridgerectifier);
                }
                self.midInAL[6] *= mid;
                self.midOutAL[2] = self.midOutAL[3];
                self.midOutAL[3] = self.midOutAL[4];
                self.midOutAL[4] = self.midOutAL[5];
                self.midOutAL[5] = self.midOutAL[6];
                self.midOutAL[6] = ((((((((self.midInAL[0] + self.midInAL[6])
                    - (1.1790257790000001_f64 * (self.midInAL[1] + self.midInAL[5])))
                    - (self.midInAL[2] + self.midInAL[4]))
                    + (2.3580515580000001_f64 * self.midInAL[3]))
                    + ((-0.62920828279999996_f64) * self.midOutAL[2]))
                    + (2.7785843605_f64 * self.midOutAL[3]))
                    + ((-4.6638295235999996_f64) * self.midOutAL[4]))
                    + (3.5142515801999998_f64 * self.midOutAL[5]));
                sumL += self.midOutAL[6];
                self.midInAR[0] = self.midInAR[1];
                self.midInAR[1] = self.midInAR[2];
                self.midInAR[2] = self.midInAR[3];
                self.midInAR[3] = self.midInAR[4];
                self.midInAR[4] = self.midInAR[5];
                self.midInAR[5] = self.midInAR[6];
                bridgerectifier = (fabs(inputSampleR) * mid);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleR > 0_f64) {
                    self.midInAR[6] = bridgerectifier;
                } else {
                    self.midInAR[6] = (-bridgerectifier);
                }
                self.midInAR[6] *= mid;
                self.midOutAR[2] = self.midOutAR[3];
                self.midOutAR[3] = self.midOutAR[4];
                self.midOutAR[4] = self.midOutAR[5];
                self.midOutAR[5] = self.midOutAR[6];
                self.midOutAR[6] = ((((((((self.midInAR[0] + self.midInAR[6])
                    - (1.1790257790000001_f64 * (self.midInAR[1] + self.midInAR[5])))
                    - (self.midInAR[2] + self.midInAR[4]))
                    + (2.3580515580000001_f64 * self.midInAR[3]))
                    + ((-0.62920828279999996_f64) * self.midOutAR[2]))
                    + (2.7785843605_f64 * self.midOutAR[3]))
                    + ((-4.6638295235999996_f64) * self.midOutAR[4]))
                    + (3.5142515801999998_f64 * self.midOutAR[5]));
                sumR += self.midOutAR[6];
                self.lowInAL[0] = self.lowInAL[1];
                self.lowInAL[1] = self.lowInAL[2];
                self.lowInAL[2] = self.lowInAL[3];
                self.lowInAL[3] = self.lowInAL[4];
                self.lowInAL[4] = self.lowInAL[5];
                self.lowInAL[5] = self.lowInAL[6];
                bridgerectifier = (fabs(inputSampleL) * low);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleL > 0_f64) {
                    self.lowInAL[6] = bridgerectifier;
                } else {
                    self.lowInAL[6] = (-bridgerectifier);
                }
                self.lowInAL[6] *= low;
                self.lowOutAL[2] = self.lowOutAL[3];
                self.lowOutAL[3] = self.lowOutAL[4];
                self.lowOutAL[4] = self.lowOutAL[5];
                self.lowOutAL[5] = self.lowOutAL[6];
                self.lowOutAL[6] = ((((((((self.lowInAL[0] + self.lowInAL[6])
                    - (1.9193504547_f64 * (self.lowInAL[1] + self.lowInAL[5])))
                    - (self.lowInAL[2] + self.lowInAL[4]))
                    + (3.8387009093_f64 * self.lowInAL[3]))
                    + ((-0.91959644620000003_f64) * self.lowOutAL[2]))
                    + (3.7538173832999999_f64 * self.lowOutAL[3]))
                    + ((-5.7487775602999998_f64) * self.lowOutAL[4]))
                    + (3.9145559257999998_f64 * self.lowOutAL[5]));
                sumL += self.lowOutAL[6];
                self.lowInAR[0] = self.lowInAR[1];
                self.lowInAR[1] = self.lowInAR[2];
                self.lowInAR[2] = self.lowInAR[3];
                self.lowInAR[3] = self.lowInAR[4];
                self.lowInAR[4] = self.lowInAR[5];
                self.lowInAR[5] = self.lowInAR[6];
                bridgerectifier = (fabs(inputSampleR) * low);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleR > 0_f64) {
                    self.lowInAR[6] = bridgerectifier;
                } else {
                    self.lowInAR[6] = (-bridgerectifier);
                }
                self.lowInAR[6] *= low;
                self.lowOutAR[2] = self.lowOutAR[3];
                self.lowOutAR[3] = self.lowOutAR[4];
                self.lowOutAR[4] = self.lowOutAR[5];
                self.lowOutAR[5] = self.lowOutAR[6];
                self.lowOutAR[6] = ((((((((self.lowInAR[0] + self.lowInAR[6])
                    - (1.9193504547_f64 * (self.lowInAR[1] + self.lowInAR[5])))
                    - (self.lowInAR[2] + self.lowInAR[4]))
                    + (3.8387009093_f64 * self.lowInAR[3]))
                    + ((-0.91959644620000003_f64) * self.lowOutAR[2]))
                    + (3.7538173832999999_f64 * self.lowOutAR[3]))
                    + ((-5.7487775602999998_f64) * self.lowOutAR[4]))
                    + (3.9145559257999998_f64 * self.lowOutAR[5]));
                sumR += self.lowOutAR[6];
            } else {
                self.presenceInBL[0] = self.presenceInBL[1];
                self.presenceInBL[1] = self.presenceInBL[2];
                self.presenceInBL[2] = self.presenceInBL[3];
                self.presenceInBL[3] = self.presenceInBL[4];
                self.presenceInBL[4] = self.presenceInBL[5];
                self.presenceInBL[5] = self.presenceInBL[6];
                self.presenceInBL[6] = (inputSampleL * presence);
                self.presenceOutBL[2] = self.presenceOutBL[3];
                self.presenceOutBL[3] = self.presenceOutBL[4];
                self.presenceOutBL[4] = self.presenceOutBL[5];
                self.presenceOutBL[5] = self.presenceOutBL[6];
                self.presenceOutBL[6] = ((((((((self.presenceInBL[0] + self.presenceInBL[6])
                    + (1.9152966321_f64 * (self.presenceInBL[1] + self.presenceInBL[5])))
                    - (self.presenceInBL[2] + self.presenceInBL[4]))
                    - (3.8305932641_f64 * self.presenceInBL[3]))
                    + ((-0.28282146149999998_f64) * self.presenceOutBL[2]))
                    + (0.26130699629999998_f64 * self.presenceOutBL[3]))
                    + ((-0.86281938520000001_f64) * self.presenceOutBL[4]))
                    + (0.53871643889999998_f64 * self.presenceOutBL[5]));
                bridgerectifier = fabs(self.presenceOutBL[6]);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (self.presenceOutBL[6] > 0_f64) {
                    sumL += bridgerectifier;
                } else {
                    sumL -= bridgerectifier;
                }
                self.presenceInBR[0] = self.presenceInBR[1];
                self.presenceInBR[1] = self.presenceInBR[2];
                self.presenceInBR[2] = self.presenceInBR[3];
                self.presenceInBR[3] = self.presenceInBR[4];
                self.presenceInBR[4] = self.presenceInBR[5];
                self.presenceInBR[5] = self.presenceInBR[6];
                self.presenceInBR[6] = (inputSampleR * presence);
                self.presenceOutBR[2] = self.presenceOutBR[3];
                self.presenceOutBR[3] = self.presenceOutBR[4];
                self.presenceOutBR[4] = self.presenceOutBR[5];
                self.presenceOutBR[5] = self.presenceOutBR[6];
                self.presenceOutBR[6] = ((((((((self.presenceInBR[0] + self.presenceInBR[6])
                    + (1.9152966321_f64 * (self.presenceInBR[1] + self.presenceInBR[5])))
                    - (self.presenceInBR[2] + self.presenceInBR[4]))
                    - (3.8305932641_f64 * self.presenceInBR[3]))
                    + ((-0.28282146149999998_f64) * self.presenceOutBR[2]))
                    + (0.26130699629999998_f64 * self.presenceOutBR[3]))
                    + ((-0.86281938520000001_f64) * self.presenceOutBR[4]))
                    + (0.53871643889999998_f64 * self.presenceOutBR[5]));
                bridgerectifier = fabs(self.presenceOutBR[6]);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (self.presenceOutBR[6] > 0_f64) {
                    sumR += bridgerectifier;
                } else {
                    sumR -= bridgerectifier;
                }
                self.highInBL[0] = self.highInBL[1];
                self.highInBL[1] = self.highInBL[2];
                self.highInBL[2] = self.highInBL[3];
                self.highInBL[3] = self.highInBL[4];
                self.highInBL[4] = self.highInBL[5];
                self.highInBL[5] = self.highInBL[6];
                bridgerectifier = (fabs(inputSampleL) * high);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleL > 0_f64) {
                    self.highInBL[6] = bridgerectifier;
                } else {
                    self.highInBL[6] = (-bridgerectifier);
                }
                self.highInBL[6] *= high;
                self.highOutBL[2] = self.highOutBL[3];
                self.highOutBL[3] = self.highOutBL[4];
                self.highOutBL[4] = self.highOutBL[5];
                self.highOutBL[5] = self.highOutBL[6];
                self.highOutBL[6] = ((((((((self.highInBL[0] + self.highInBL[6])
                    - (0.51419674329999998_f64 * (self.highInBL[1] + self.highInBL[5])))
                    - (self.highInBL[2] + self.highInBL[4]))
                    + (1.0283934866_f64 * self.highInBL[3]))
                    + ((-0.28282146149999998_f64) * self.highOutBL[2]))
                    + (1.0195930908999999_f64 * self.highOutBL[3]))
                    + ((-1.9633013869_f64) * self.highOutBL[4]))
                    + (2.1020162751_f64 * self.highOutBL[5]));
                bridgerectifier = fabs(self.highOutBL[6]);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (self.highOutBL[6] > 0_f64) {
                    sumL += bridgerectifier;
                } else {
                    sumL -= bridgerectifier;
                }
                self.highInBR[0] = self.highInBR[1];
                self.highInBR[1] = self.highInBR[2];
                self.highInBR[2] = self.highInBR[3];
                self.highInBR[3] = self.highInBR[4];
                self.highInBR[4] = self.highInBR[5];
                self.highInBR[5] = self.highInBR[6];
                bridgerectifier = (fabs(inputSampleR) * high);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleR > 0_f64) {
                    self.highInBR[6] = bridgerectifier;
                } else {
                    self.highInBR[6] = (-bridgerectifier);
                }
                self.highInBR[6] *= high;
                self.highOutBR[2] = self.highOutBR[3];
                self.highOutBR[3] = self.highOutBR[4];
                self.highOutBR[4] = self.highOutBR[5];
                self.highOutBR[5] = self.highOutBR[6];
                self.highOutBR[6] = ((((((((self.highInBR[0] + self.highInBR[6])
                    - (0.51419674329999998_f64 * (self.highInBR[1] + self.highInBR[5])))
                    - (self.highInBR[2] + self.highInBR[4]))
                    + (1.0283934866_f64 * self.highInBR[3]))
                    + ((-0.28282146149999998_f64) * self.highOutBR[2]))
                    + (1.0195930908999999_f64 * self.highOutBR[3]))
                    + ((-1.9633013869_f64) * self.highOutBR[4]))
                    + (2.1020162751_f64 * self.highOutBR[5]));
                bridgerectifier = fabs(self.highOutBR[6]);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (self.highOutBR[6] > 0_f64) {
                    sumR += bridgerectifier;
                } else {
                    sumR -= bridgerectifier;
                }
                self.midInBL[0] = self.midInBL[1];
                self.midInBL[1] = self.midInBL[2];
                self.midInBL[2] = self.midInBL[3];
                self.midInBL[3] = self.midInBL[4];
                self.midInBL[4] = self.midInBL[5];
                self.midInBL[5] = self.midInBL[6];
                bridgerectifier = (fabs(inputSampleL) * mid);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleL > 0_f64) {
                    self.midInBL[6] = bridgerectifier;
                } else {
                    self.midInBL[6] = (-bridgerectifier);
                }
                self.midInBL[6] *= mid;
                self.midOutBL[2] = self.midOutBL[3];
                self.midOutBL[3] = self.midOutBL[4];
                self.midOutBL[4] = self.midOutBL[5];
                self.midOutBL[5] = self.midOutBL[6];
                self.midOutBL[6] = ((((((((self.midInBL[0] + self.midInBL[6])
                    - (1.1790257790000001_f64 * (self.midInBL[1] + self.midInBL[5])))
                    - (self.midInBL[2] + self.midInBL[4]))
                    + (2.3580515580000001_f64 * self.midInBL[3]))
                    + ((-0.62920828279999996_f64) * self.midOutBL[2]))
                    + (2.7785843605_f64 * self.midOutBL[3]))
                    + ((-4.6638295235999996_f64) * self.midOutBL[4]))
                    + (3.5142515801999998_f64 * self.midOutBL[5]));
                sumL += self.midOutBL[6];
                self.midInBR[0] = self.midInBR[1];
                self.midInBR[1] = self.midInBR[2];
                self.midInBR[2] = self.midInBR[3];
                self.midInBR[3] = self.midInBR[4];
                self.midInBR[4] = self.midInBR[5];
                self.midInBR[5] = self.midInBR[6];
                bridgerectifier = (fabs(inputSampleR) * mid);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleR > 0_f64) {
                    self.midInBR[6] = bridgerectifier;
                } else {
                    self.midInBR[6] = (-bridgerectifier);
                }
                self.midInBR[6] *= mid;
                self.midOutBR[2] = self.midOutBR[3];
                self.midOutBR[3] = self.midOutBR[4];
                self.midOutBR[4] = self.midOutBR[5];
                self.midOutBR[5] = self.midOutBR[6];
                self.midOutBR[6] = ((((((((self.midInBR[0] + self.midInBR[6])
                    - (1.1790257790000001_f64 * (self.midInBR[1] + self.midInBR[5])))
                    - (self.midInBR[2] + self.midInBR[4]))
                    + (2.3580515580000001_f64 * self.midInBR[3]))
                    + ((-0.62920828279999996_f64) * self.midOutBR[2]))
                    + (2.7785843605_f64 * self.midOutBR[3]))
                    + ((-4.6638295235999996_f64) * self.midOutBR[4]))
                    + (3.5142515801999998_f64 * self.midOutBR[5]));
                sumR += self.midOutBR[6];
                self.lowInBL[0] = self.lowInBL[1];
                self.lowInBL[1] = self.lowInBL[2];
                self.lowInBL[2] = self.lowInBL[3];
                self.lowInBL[3] = self.lowInBL[4];
                self.lowInBL[4] = self.lowInBL[5];
                self.lowInBL[5] = self.lowInBL[6];
                bridgerectifier = (fabs(inputSampleL) * low);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleL > 0_f64) {
                    self.lowInBL[6] = bridgerectifier;
                } else {
                    self.lowInBL[6] = (-bridgerectifier);
                }
                self.lowInBL[6] *= low;
                self.lowOutBL[2] = self.lowOutBL[3];
                self.lowOutBL[3] = self.lowOutBL[4];
                self.lowOutBL[4] = self.lowOutBL[5];
                self.lowOutBL[5] = self.lowOutBL[6];
                self.lowOutBL[6] = ((((((((self.lowInBL[0] + self.lowInBL[6])
                    - (1.9193504547_f64 * (self.lowInBL[1] + self.lowInBL[5])))
                    - (self.lowInBL[2] + self.lowInBL[4]))
                    + (3.8387009093_f64 * self.lowInBL[3]))
                    + ((-0.91959644620000003_f64) * self.lowOutBL[2]))
                    + (3.7538173832999999_f64 * self.lowOutBL[3]))
                    + ((-5.7487775602999998_f64) * self.lowOutBL[4]))
                    + (3.9145559257999998_f64 * self.lowOutBL[5]));
                sumL += self.lowOutBL[6];
                self.lowInBR[0] = self.lowInBR[1];
                self.lowInBR[1] = self.lowInBR[2];
                self.lowInBR[2] = self.lowInBR[3];
                self.lowInBR[3] = self.lowInBR[4];
                self.lowInBR[4] = self.lowInBR[5];
                self.lowInBR[5] = self.lowInBR[6];
                bridgerectifier = (fabs(inputSampleR) * low);
                if (bridgerectifier > 1.5707963300000001_f64) {
                    bridgerectifier = 1.5707963300000001_f64;
                }
                bridgerectifier = sin(bridgerectifier);
                if (inputSampleR > 0_f64) {
                    self.lowInBR[6] = bridgerectifier;
                } else {
                    self.lowInBR[6] = (-bridgerectifier);
                }
                self.lowInBR[6] *= low;
                self.lowOutBR[2] = self.lowOutBR[3];
                self.lowOutBR[3] = self.lowOutBR[4];
                self.lowOutBR[4] = self.lowOutBR[5];
                self.lowOutBR[5] = self.lowOutBR[6];
                self.lowOutBR[6] = ((((((((self.lowInBR[0] + self.lowInBR[6])
                    - (1.9193504547_f64 * (self.lowInBR[1] + self.lowInBR[5])))
                    - (self.lowInBR[2] + self.lowInBR[4]))
                    + (3.8387009093_f64 * self.lowInBR[3]))
                    + ((-0.91959644620000003_f64) * self.lowOutBR[2]))
                    + (3.7538173832999999_f64 * self.lowOutBR[3]))
                    + ((-5.7487775602999998_f64) * self.lowOutBR[4]))
                    + (3.9145559257999998_f64 * self.lowOutBR[5]));
                sumR += self.lowOutBR[6];
            }
            inputSampleL = (fabs(sumL) * drive);
            if (inputSampleL > 1.5707963300000001_f64) {
                inputSampleL = 1.5707963300000001_f64;
            }
            inputSampleL = sin(inputSampleL);
            if (sumL < ((0) as f64)) {
                inputSampleL = (-inputSampleL);
            }
            inputSampleR = (fabs(sumR) * drive);
            if (inputSampleR > 1.5707963300000001_f64) {
                inputSampleR = 1.5707963300000001_f64;
            }
            inputSampleR = sin(inputSampleR);
            if (sumR < ((0) as f64)) {
                inputSampleR = (-inputSampleR);
            }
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
