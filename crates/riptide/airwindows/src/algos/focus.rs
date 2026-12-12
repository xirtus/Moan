// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Focus: port of `libs/airwindows/src/{Focus.h, Focus.cpp, FocusProc.cpp}` as shipped in Surge XT.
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

pub struct Focus {
    pub base: AwBase,
    figureL: [f64; 9],
    figureR: [f64; 9],
    fpd: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl Focus {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Focus {
            base: AwBase::new(5),
            figureL: [0.0; 9],
            figureR: [0.0; 9],
            fpd: 0,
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
        self.B = ((0.5_f64) as f32);
        self.C = ((0_f64) as f32);
        self.D = ((1_f64) as f32);
        self.E = ((1_f64) as f32);
        {
            let mut x: i32 = 0;
            while (x < 9) {
                self.figureL[(x) as usize] = 0_f64;
                self.figureR[(x) as usize] = 0_f64;
                x = x.wrapping_add(1);
            }
        }
        self.fpd = ((17) as u32);
    }
}

impl AirWin for Focus {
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
                    vst_strncpy(text, "Boost");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Focus");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Mode");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Boost Output");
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
                        ((((if isExternal { extVal } else { self.A }) as f64) * 12_f64) as f32),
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
                    'sw2: {
                        let __sw = ((((if isExternal { extVal } else { self.C }) as f64)
                            * 4.9989999999999997_f64) as i32);
                        match __sw {
                            0 => {
                                vst_strncpy(text, "Density");
                                break 'sw2;
                            }
                            1 => {
                                vst_strncpy(text, "Drive");
                                break 'sw2;
                            }
                            2 => {
                                vst_strncpy(text, "Spiral");
                                break 'sw2;
                            }
                            3 => {
                                vst_strncpy(text, "Mojo");
                                break 'sw2;
                            }
                            4 => {
                                vst_strncpy(text, "Dyno");
                                break 'sw2;
                            }
                            _ => {
                                text.clear();
                                break 'sw2;
                            }
                        }
                    }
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
                    (*f) = ((v / ((12_f32) as f64)) as f32);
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
                }
            }
        }
        return true;
    }

    fn is_parameter_integral(&mut self, mut index: i32) -> bool {
        return (index == 2);
    }

    fn parameter_integral_upper_bound(&mut self, mut index: i32) -> i32 {
        return 4;
    }

    fn get_integral_display_for_value(
        &mut self,
        mut index: i32,
        mut value: f32,
        text: &mut String,
    ) {
        'sw1: {
            let __sw = ((((value) as f64) * 4.9989999999999997_f64) as i32);
            match __sw {
                0 => {
                    vst_strncpy(text, "Density");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Drive");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Spiral");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Mojo");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Dyno");
                    break 'sw1;
                }
                _ => {
                    text.clear();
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
                    vst_strncpy(text, "dB");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "");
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
        let mut boost: f64 = pow(10_f64, ((((self.A) as f64) * 12_f64) / 20_f64));
        self.figureL[0] = {
            let __t = (3515.7750000000001_f64 / self.base.sr);
            self.figureR[0] = __t;
            __t
        };
        self.figureL[1] = {
            let __t = (pow(
                (pow(((self.B) as f64), ((3) as f64)) * ((2) as f64)),
                ((2) as f64),
            ) + 1.0E-4_f64);
            self.figureR[1] = __t;
            __t
        };
        let mut mode: i32 = ((((self.C) as f64) * 4.9989999999999997_f64) as i32);
        let mut output: f64 = ((self.D) as f64);
        let mut wet: f64 = ((self.E) as f64);
        let mut K: f64 = tan((3.1415926535897931_f64 * self.figureR[0]));
        let mut norm: f64 = (1_f64 / ((1_f64 + (K / self.figureR[1])) + (K * K)));
        self.figureL[2] = {
            let __t = ((K / self.figureR[1]) * norm);
            self.figureR[2] = __t;
            __t
        };
        self.figureL[4] = {
            let __t = (-self.figureR[2]);
            self.figureR[4] = __t;
            __t
        };
        self.figureL[5] = {
            let __t = ((2_f64 * ((K * K) - 1_f64)) * norm);
            self.figureR[5] = __t;
            __t
        };
        self.figureL[6] = {
            let __t = (((1_f64 - (K / self.figureR[1])) + (K * K)) * norm);
            self.figureR[6] = __t;
            __t
        };
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            inputSampleL = sin(inputSampleL);
            inputSampleR = sin(inputSampleR);
            let mut tempSample: f64 = ((inputSampleL * self.figureL[2]) + self.figureL[7]);
            self.figureL[7] = ((-(tempSample * self.figureL[5])) + self.figureL[8]);
            self.figureL[8] = ((inputSampleL * self.figureL[4]) - (tempSample * self.figureL[6]));
            inputSampleL = tempSample;
            tempSample = ((inputSampleR * self.figureR[2]) + self.figureR[7]);
            self.figureR[7] = ((-(tempSample * self.figureR[5])) + self.figureR[8]);
            self.figureR[8] = ((inputSampleR * self.figureR[4]) - (tempSample * self.figureR[6]));
            inputSampleR = tempSample;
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
            inputSampleL = asin(inputSampleL);
            inputSampleR = asin(inputSampleR);
            let mut groundSampleL: f64 = (drySampleL - inputSampleL);
            let mut groundSampleR: f64 = (drySampleR - inputSampleR);
            inputSampleL *= boost;
            inputSampleR *= boost;
            'sw1: {
                let __sw = mode;
                match __sw {
                    0 => {
                        if (inputSampleL > 1.570796326794897_f64) {
                            inputSampleL = 1.570796326794897_f64;
                        }
                        if (inputSampleL < (-1.570796326794897_f64)) {
                            inputSampleL = (-1.570796326794897_f64);
                        }
                        if (inputSampleR > 1.570796326794897_f64) {
                            inputSampleR = 1.570796326794897_f64;
                        }
                        if (inputSampleR < (-1.570796326794897_f64)) {
                            inputSampleR = (-1.570796326794897_f64);
                        }
                        inputSampleL = sin(inputSampleL);
                        inputSampleR = sin(inputSampleR);
                        break 'sw1;
                    }
                    1 => {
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
                        inputSampleL -= ((inputSampleL
                            * (fabs(inputSampleL) * 0.59999999999999998_f64))
                            * (fabs(inputSampleL) * 0.59999999999999998_f64));
                        inputSampleR -= ((inputSampleR
                            * (fabs(inputSampleR) * 0.59999999999999998_f64))
                            * (fabs(inputSampleR) * 0.59999999999999998_f64));
                        inputSampleL *= 1.6000000000000001_f64;
                        inputSampleR *= 1.6000000000000001_f64;
                        break 'sw1;
                    }
                    2 => {
                        if (inputSampleL > 1.2533141373154999_f64) {
                            inputSampleL = 1.2533141373154999_f64;
                        }
                        if (inputSampleL < (-1.2533141373154999_f64)) {
                            inputSampleL = (-1.2533141373154999_f64);
                        }
                        if (inputSampleR > 1.2533141373154999_f64) {
                            inputSampleR = 1.2533141373154999_f64;
                        }
                        if (inputSampleR < (-1.2533141373154999_f64)) {
                            inputSampleR = (-1.2533141373154999_f64);
                        }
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
                        break 'sw1;
                    }
                    3 => {
                        let mut mojo: f64 = 0.0;
                        mojo = pow(fabs(inputSampleL), 0.25_f64);
                        if (mojo > 0_f64) {
                            inputSampleL = ((sin((((inputSampleL * mojo)
                                * 3.1415926535897931_f64)
                                * 0.5_f64))
                                / mojo)
                                * 0.98765432099999994_f64);
                        }
                        mojo = pow(fabs(inputSampleR), 0.25_f64);
                        if (mojo > 0_f64) {
                            inputSampleR = ((sin((((inputSampleR * mojo)
                                * 3.1415926535897931_f64)
                                * 0.5_f64))
                                / mojo)
                                * 0.98765432099999994_f64);
                        }
                        break 'sw1;
                    }
                    4 => {
                        let mut dyno: f64 = 0.0;
                        dyno = pow(fabs(inputSampleL), ((4) as f64));
                        if (dyno > 0_f64) {
                            inputSampleL =
                                ((sin((inputSampleL * dyno)) / dyno) * 1.1654321000000001_f64);
                        }
                        dyno = pow(fabs(inputSampleR), ((4) as f64));
                        if (dyno > 0_f64) {
                            inputSampleR =
                                ((sin((inputSampleR * dyno)) / dyno) * 1.1654321000000001_f64);
                        }
                        break 'sw1;
                    }
                    _ => {}
                }
            }
            if (output != 1_f64) {
                inputSampleL *= output;
                inputSampleR *= output;
            }
            inputSampleL += groundSampleL;
            inputSampleR += groundSampleR;
            if (wet != 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * (1_f64 - wet)));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * (1_f64 - wet)));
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
