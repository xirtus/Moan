// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Apicolypse: port of `libs/airwindows/src/{Apicolypse.h, Apicolypse.cpp, ApicolypseProc.cpp}` as shipped in Surge XT.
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

pub struct Apicolypse {
    pub base: AwBase,
    bR: [f64; 35],
    lastSampleR: f64,
    bL: [f64; 35],
    lastSampleL: f64,
    fpd: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl Apicolypse {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Apicolypse {
            base: AwBase::new(4),
            bR: [0.0; 35],
            lastSampleR: 0.0,
            bL: [0.0; 35],
            lastSampleL: 0.0,
            fpd: 0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.69999999999999996_f64) as f32);
        self.B = ((0.3333333_f64) as f32);
        self.C = ((0.3333333_f64) as f32);
        self.D = ((1_f64) as f32);
        {
            let mut count: i32 = 0;
            while (count < 34) {
                self.bR[(count) as usize] = ((0) as f64);
                self.bL[(count) as usize] = ((0) as f64);
                count = count.wrapping_add(1);
            }
        }
        self.lastSampleR = 0_f64;
        self.lastSampleL = 0_f64;
        self.fpd = ((17) as u32);
    }
}

impl AirWin for Apicolypse {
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
                    vst_strncpy(text, "Hardness");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Personality");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Drive");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Output");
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
                    self.base
                        .db2string((if isExternal { extVal } else { self.D }), text);
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        if (index == 3) {
            vst_strncpy(text, "dB");
        } else {
            vst_strncpy(text, "%");
        }
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        txt: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f32 = ((atof(txt)) as f32);
        if (index == 3) {
            (*f) = string2db(txt, v);
        } else {
            (*f) = ((((v) as f64) / 100_f64) as f32);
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
        let mut threshold: f64 = ((self.A) as f64);
        let mut hardness: f64 = 0.0;
        let mut breakup: f64 = ((1_f64 - (threshold / 2_f64)) * 3.14159265358979_f64);
        let mut bridgerectifier: f64 = 0.0;
        let mut sqdrive: f64 = (((self.B) as f64) * 3_f64);
        if (sqdrive > 1_f64) {
            sqdrive *= sqdrive;
        }
        sqdrive = sqrt(sqdrive);
        let mut indrive: f64 = (((self.C) as f64) * 3_f64);
        if (indrive > 1_f64) {
            indrive *= indrive;
        }
        indrive *= (1_f64 - (0.0080000000000000002_f64 * sqdrive));
        let mut randy: f64 = 0.0;
        let mut outlevel: f64 = ((self.D) as f64);
        if (threshold < ((1) as f64)) {
            hardness = (1_f64 / (1_f64 - threshold));
        } else {
            hardness = 1.0E+21_f64;
        }
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            inputSampleL *= indrive;
            inputSampleR *= indrive;
            if (sqdrive > 0_f64) {
                self.bL[33] = self.bL[32];
                self.bL[32] = self.bL[31];
                self.bL[31] = self.bL[30];
                self.bL[30] = self.bL[29];
                self.bL[29] = self.bL[28];
                self.bL[28] = self.bL[27];
                self.bL[27] = self.bL[26];
                self.bL[26] = self.bL[25];
                self.bL[25] = self.bL[24];
                self.bL[24] = self.bL[23];
                self.bL[23] = self.bL[22];
                self.bL[22] = self.bL[21];
                self.bL[21] = self.bL[20];
                self.bL[20] = self.bL[19];
                self.bL[19] = self.bL[18];
                self.bL[18] = self.bL[17];
                self.bL[17] = self.bL[16];
                self.bL[16] = self.bL[15];
                self.bL[15] = self.bL[14];
                self.bL[14] = self.bL[13];
                self.bL[13] = self.bL[12];
                self.bL[12] = self.bL[11];
                self.bL[11] = self.bL[10];
                self.bL[10] = self.bL[9];
                self.bL[9] = self.bL[8];
                self.bL[8] = self.bL[7];
                self.bL[7] = self.bL[6];
                self.bL[6] = self.bL[5];
                self.bL[5] = self.bL[4];
                self.bL[4] = self.bL[3];
                self.bL[3] = self.bL[2];
                self.bL[2] = self.bL[1];
                self.bL[1] = self.bL[0];
                self.bL[0] = (inputSampleL * sqdrive);
                inputSampleL += (self.bL[1]
                    * (0.09299870608542582_f64 - (9.5823623688729996E-5_f64 * fabs(self.bL[1]))));
                inputSampleL -= (self.bL[2]
                    * (0.11947847710741009_f64 - (4.5008916027700003E-5_f64 * fabs(self.bL[2]))));
                inputSampleL += (self.bL[3]
                    * (0.090716062647617945_f64 + (5.639498984741E-5_f64 * fabs(self.bL[3]))));
                inputSampleL -= (self.bL[4]
                    * (0.085619827708369803_f64 - (4.964855606916E-5_f64 * fabs(self.bL[4]))));
                inputSampleL += (self.bL[5]
                    * (0.06440549220820363_f64 + (2.428052139507E-5_f64 * fabs(self.bL[5]))));
                inputSampleL -= (self.bL[6]
                    * (0.059879918128407462_f64 + (1.0186708228999999E-6_f64 * fabs(self.bL[6]))));
                inputSampleL += (self.bL[7]
                    * (0.039802331358393818_f64 + (3.3124300490409997E-5_f64 * fabs(self.bL[7]))));
                inputSampleL -= (self.bL[8]
                    * (0.036484026308969249_f64 - (2.1161863811419999E-5_f64 * fabs(self.bL[8]))));
                inputSampleL += (self.bL[9]
                    * (0.018268608695252479_f64 + (3.1151100253960001E-5_f64 * fabs(self.bL[9]))));
                inputSampleL -= (self.bL[10]
                    * (0.01723968622495364_f64 - (2.4506341217180002E-5_f64 * fabs(self.bL[10]))));
                inputSampleL += (self.bL[11]
                    * (0.0018758881231672399_f64
                        + (2.8382061989680001E-5_f64 * fabs(self.bL[11]))));
                inputSampleL -= (self.bL[12]
                    * (0.0038179642395723698_f64
                        - (3.1558154994620002E-5_f64 * fabs(self.bL[12]))));
                inputSampleL -= (self.bL[13]
                    * (0.00852092214496733_f64 - (1.702651162392E-5_f64 * fabs(self.bL[13]))));
                inputSampleL += (self.bL[14]
                    * (0.00315560292270588_f64 + (2.5478616760469999E-5_f64 * fabs(self.bL[14]))));
                inputSampleL -= (self.bL[15]
                    * (0.01258630914496868_f64 - (4.555319243213E-5_f64 * fabs(self.bL[15]))));
                inputSampleL += (self.bL[16]
                    * (0.0053643564896357502_f64
                        + (1.8123936571009998E-5_f64 * fabs(self.bL[16]))));
                inputSampleL -= (self.bL[17]
                    * (0.01272975658159178_f64 - (4.1037753061210003E-5_f64 * fabs(self.bL[17]))));
                inputSampleL += (self.bL[18]
                    * (0.0040381897517275502_f64
                        + (3.7646154928710003E-5_f64 * fabs(self.bL[18]))));
                inputSampleL -= (self.bL[19]
                    * (0.010426173668974831_f64 - (3.6052104260409998E-5_f64 * fabs(self.bL[19]))));
                inputSampleL += (self.bL[20]
                    * (0.0012659958339005699_f64
                        + (4.3054586688520002E-5_f64 * fabs(self.bL[20]))));
                inputSampleL -= (self.bL[21]
                    * (0.0074787620768833902_f64
                        - (3.7312070189770003E-5_f64 * fabs(self.bL[21]))));
                inputSampleL -= (self.bL[22]
                    * (0.0014987368917532399_f64 - (5.086601800791E-5_f64 * fabs(self.bL[22]))));
                inputSampleL -= (self.bL[23]
                    * (0.0050322130948803299_f64
                        - (3.6360867827830001E-5_f64 * fabs(self.bL[23]))));
                inputSampleL -= (self.bL[24]
                    * (0.0034299822465582099_f64
                        - (4.1030911805060002E-5_f64 * fabs(self.bL[24]))));
                inputSampleL -= (self.bL[25]
                    * (0.0035558597790311701_f64
                        - (3.6989821453999997E-5_f64 * fabs(self.bL[25]))));
                inputSampleL -= (self.bL[26]
                    * (0.0043720179293481702_f64
                        - (2.7202356669390001E-5_f64 * fabs(self.bL[26]))));
                inputSampleL -= (self.bL[27]
                    * (0.0029921787445155602_f64
                        - (4.4469547279559999E-5_f64 * fabs(self.bL[27]))));
                inputSampleL -= (self.bL[28]
                    * (0.0045792465248724896_f64
                        - (3.8590657788599999E-5_f64 * fabs(self.bL[28]))));
                inputSampleL -= (self.bL[29]
                    * (0.0029818293489202699_f64 - (2.064710931733E-5_f64 * fabs(self.bL[29]))));
                inputSampleL -= (self.bL[30]
                    * (0.0043883844154058403_f64
                        - (5.2230084248660003E-5_f64 * fabs(self.bL[30]))));
                inputSampleL -= (self.bL[31]
                    * (0.00323984218794705_f64 - (3.3979875358869999E-5_f64 * fabs(self.bL[31]))));
                inputSampleL -= (self.bL[32]
                    * (0.00407693981307314_f64 - (3.9357724368940003E-5_f64 * fabs(self.bL[32]))));
                inputSampleL -= (self.bL[33]
                    * (0.00350435348467321_f64 - (5.5254639353380002E-5_f64 * fabs(self.bL[33]))));
                self.bR[33] = self.bR[32];
                self.bR[32] = self.bR[31];
                self.bR[31] = self.bR[30];
                self.bR[30] = self.bR[29];
                self.bR[29] = self.bR[28];
                self.bR[28] = self.bR[27];
                self.bR[27] = self.bR[26];
                self.bR[26] = self.bR[25];
                self.bR[25] = self.bR[24];
                self.bR[24] = self.bR[23];
                self.bR[23] = self.bR[22];
                self.bR[22] = self.bR[21];
                self.bR[21] = self.bR[20];
                self.bR[20] = self.bR[19];
                self.bR[19] = self.bR[18];
                self.bR[18] = self.bR[17];
                self.bR[17] = self.bR[16];
                self.bR[16] = self.bR[15];
                self.bR[15] = self.bR[14];
                self.bR[14] = self.bR[13];
                self.bR[13] = self.bR[12];
                self.bR[12] = self.bR[11];
                self.bR[11] = self.bR[10];
                self.bR[10] = self.bR[9];
                self.bR[9] = self.bR[8];
                self.bR[8] = self.bR[7];
                self.bR[7] = self.bR[6];
                self.bR[6] = self.bR[5];
                self.bR[5] = self.bR[4];
                self.bR[4] = self.bR[3];
                self.bR[3] = self.bR[2];
                self.bR[2] = self.bR[1];
                self.bR[1] = self.bR[0];
                self.bR[0] = (inputSampleR * sqdrive);
                inputSampleR += (self.bR[1]
                    * (0.09299870608542582_f64 - (9.5823623688729996E-5_f64 * fabs(self.bR[1]))));
                inputSampleR -= (self.bR[2]
                    * (0.11947847710741009_f64 - (4.5008916027700003E-5_f64 * fabs(self.bR[2]))));
                inputSampleR += (self.bR[3]
                    * (0.090716062647617945_f64 + (5.639498984741E-5_f64 * fabs(self.bR[3]))));
                inputSampleR -= (self.bR[4]
                    * (0.085619827708369803_f64 - (4.964855606916E-5_f64 * fabs(self.bR[4]))));
                inputSampleR += (self.bR[5]
                    * (0.06440549220820363_f64 + (2.428052139507E-5_f64 * fabs(self.bR[5]))));
                inputSampleR -= (self.bR[6]
                    * (0.059879918128407462_f64 + (1.0186708228999999E-6_f64 * fabs(self.bR[6]))));
                inputSampleR += (self.bR[7]
                    * (0.039802331358393818_f64 + (3.3124300490409997E-5_f64 * fabs(self.bR[7]))));
                inputSampleR -= (self.bR[8]
                    * (0.036484026308969249_f64 - (2.1161863811419999E-5_f64 * fabs(self.bR[8]))));
                inputSampleR += (self.bR[9]
                    * (0.018268608695252479_f64 + (3.1151100253960001E-5_f64 * fabs(self.bR[9]))));
                inputSampleR -= (self.bR[10]
                    * (0.01723968622495364_f64 - (2.4506341217180002E-5_f64 * fabs(self.bR[10]))));
                inputSampleR += (self.bR[11]
                    * (0.0018758881231672399_f64
                        + (2.8382061989680001E-5_f64 * fabs(self.bR[11]))));
                inputSampleR -= (self.bR[12]
                    * (0.0038179642395723698_f64
                        - (3.1558154994620002E-5_f64 * fabs(self.bR[12]))));
                inputSampleR -= (self.bR[13]
                    * (0.00852092214496733_f64 - (1.702651162392E-5_f64 * fabs(self.bR[13]))));
                inputSampleR += (self.bR[14]
                    * (0.00315560292270588_f64 + (2.5478616760469999E-5_f64 * fabs(self.bR[14]))));
                inputSampleR -= (self.bR[15]
                    * (0.01258630914496868_f64 - (4.555319243213E-5_f64 * fabs(self.bR[15]))));
                inputSampleR += (self.bR[16]
                    * (0.0053643564896357502_f64
                        + (1.8123936571009998E-5_f64 * fabs(self.bR[16]))));
                inputSampleR -= (self.bR[17]
                    * (0.01272975658159178_f64 - (4.1037753061210003E-5_f64 * fabs(self.bR[17]))));
                inputSampleR += (self.bR[18]
                    * (0.0040381897517275502_f64
                        + (3.7646154928710003E-5_f64 * fabs(self.bR[18]))));
                inputSampleR -= (self.bR[19]
                    * (0.010426173668974831_f64 - (3.6052104260409998E-5_f64 * fabs(self.bR[19]))));
                inputSampleR += (self.bR[20]
                    * (0.0012659958339005699_f64
                        + (4.3054586688520002E-5_f64 * fabs(self.bR[20]))));
                inputSampleR -= (self.bR[21]
                    * (0.0074787620768833902_f64
                        - (3.7312070189770003E-5_f64 * fabs(self.bR[21]))));
                inputSampleR -= (self.bR[22]
                    * (0.0014987368917532399_f64 - (5.086601800791E-5_f64 * fabs(self.bR[22]))));
                inputSampleR -= (self.bR[23]
                    * (0.0050322130948803299_f64
                        - (3.6360867827830001E-5_f64 * fabs(self.bR[23]))));
                inputSampleR -= (self.bR[24]
                    * (0.0034299822465582099_f64
                        - (4.1030911805060002E-5_f64 * fabs(self.bR[24]))));
                inputSampleR -= (self.bR[25]
                    * (0.0035558597790311701_f64
                        - (3.6989821453999997E-5_f64 * fabs(self.bR[25]))));
                inputSampleR -= (self.bR[26]
                    * (0.0043720179293481702_f64
                        - (2.7202356669390001E-5_f64 * fabs(self.bR[26]))));
                inputSampleR -= (self.bR[27]
                    * (0.0029921787445155602_f64
                        - (4.4469547279559999E-5_f64 * fabs(self.bR[27]))));
                inputSampleR -= (self.bR[28]
                    * (0.0045792465248724896_f64
                        - (3.8590657788599999E-5_f64 * fabs(self.bR[28]))));
                inputSampleR -= (self.bR[29]
                    * (0.0029818293489202699_f64 - (2.064710931733E-5_f64 * fabs(self.bR[29]))));
                inputSampleR -= (self.bR[30]
                    * (0.0043883844154058403_f64
                        - (5.2230084248660003E-5_f64 * fabs(self.bR[30]))));
                inputSampleR -= (self.bR[31]
                    * (0.00323984218794705_f64 - (3.3979875358869999E-5_f64 * fabs(self.bR[31]))));
                inputSampleR -= (self.bR[32]
                    * (0.00407693981307314_f64 - (3.9357724368940003E-5_f64 * fabs(self.bR[32]))));
                inputSampleR -= (self.bR[33]
                    * (0.00350435348467321_f64 - (5.5254639353380002E-5_f64 * fabs(self.bR[33]))));
            }
            if (fabs(inputSampleL) > threshold) {
                bridgerectifier = ((fabs(inputSampleL) - threshold) * hardness);
                if (bridgerectifier > breakup) {
                    bridgerectifier = breakup;
                }
                bridgerectifier = (sin(bridgerectifier) / hardness);
                if (inputSampleL > ((0) as f64)) {
                    inputSampleL = (bridgerectifier + threshold);
                } else {
                    inputSampleL = (-(bridgerectifier + threshold));
                }
            }
            if (fabs(inputSampleR) > threshold) {
                bridgerectifier = ((fabs(inputSampleR) - threshold) * hardness);
                if (bridgerectifier > breakup) {
                    bridgerectifier = breakup;
                }
                bridgerectifier = (sin(bridgerectifier) / hardness);
                if (inputSampleR > ((0) as f64)) {
                    inputSampleR = (bridgerectifier + threshold);
                } else {
                    inputSampleR = (-(bridgerectifier + threshold));
                }
            }
            randy =
                ((((self.base.rand()) as f64) / ((2147483647) as f64)) * 0.033000000000000002_f64);
            inputSampleL =
                (((inputSampleL * (((1) as f64) - randy)) + (self.lastSampleL * randy)) * outlevel);
            self.lastSampleL = inputSampleL;
            randy =
                ((((self.base.rand()) as f64) / ((2147483647) as f64)) * 0.033000000000000002_f64);
            inputSampleR =
                (((inputSampleR * (((1) as f64) - randy)) + (self.lastSampleR * randy)) * outlevel);
            self.lastSampleR = inputSampleR;
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
