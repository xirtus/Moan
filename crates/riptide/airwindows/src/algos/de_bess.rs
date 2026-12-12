// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows DeBess: port of `libs/airwindows/src/{DeBess.h, DeBess.cpp, DeBessProc.cpp}` as shipped in Surge XT.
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

pub struct DeBess {
    pub base: AwBase,
    sL: [f64; 41],
    mL: [f64; 41],
    cL: [f64; 41],
    ratioAL: f64,
    ratioBL: f64,
    iirSampleAL: f64,
    iirSampleBL: f64,
    sR: [f64; 41],
    mR: [f64; 41],
    cR: [f64; 41],
    ratioAR: f64,
    ratioBR: f64,
    iirSampleAR: f64,
    iirSampleBR: f64,
    flip: bool,
    fpd: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl DeBess {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(DeBess {
            base: AwBase::new(5),
            sL: [0.0; 41],
            mL: [0.0; 41],
            cL: [0.0; 41],
            ratioAL: 0.0,
            ratioBL: 0.0,
            iirSampleAL: 0.0,
            iirSampleBL: 0.0,
            sR: [0.0; 41],
            mR: [0.0; 41],
            cR: [0.0; 41],
            ratioAR: 0.0,
            ratioBR: 0.0,
            iirSampleAR: 0.0,
            iirSampleBR: 0.0,
            flip: false,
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
        self.C = ((0.5_f64) as f32);
        self.D = ((0.5_f64) as f32);
        self.E = ((0_f64) as f32);
        {
            let mut x: i32 = 0;
            while (x < 41) {
                self.sL[(x) as usize] = 0_f64;
                self.mL[(x) as usize] = 0_f64;
                self.cL[(x) as usize] = 0_f64;
                self.sR[(x) as usize] = 0_f64;
                self.mR[(x) as usize] = 0_f64;
                self.cR[(x) as usize] = 0_f64;
                x = x.wrapping_add(1);
            }
        }
        self.ratioAL = {
            let __t = 1_f64;
            self.ratioBL = __t;
            __t
        };
        self.iirSampleAL = 0_f64;
        self.iirSampleBL = 0_f64;
        self.ratioAR = {
            let __t = 1_f64;
            self.ratioBR = __t;
            __t
        };
        self.iirSampleAR = 0_f64;
        self.iirSampleBR = 0_f64;
        self.flip = false;
        self.fpd = ((17) as u32);
    }
}

impl AirWin for DeBess {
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
                    vst_strncpy(text, "Intensity");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Sharpness");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Depth");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Filter");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Monitor");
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
                    'sw2: {
                        let __sw = ((((if isExternal { extVal } else { self.E }) as f64)
                            * 1.9990000000000001_f64) as i32);
                        match __sw {
                            0 => {
                                vst_strncpy(text, "Normal");
                                break 'sw2;
                            }
                            1 => {
                                vst_strncpy(text, "Esses Only");
                                break 'sw2;
                            }
                            _ => {
                                break 'sw2;
                            }
                        }
                    }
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

    fn get_integral_display_for_value(
        &mut self,
        mut index: i32,
        mut value: f32,
        text: &mut String,
    ) {
        let mut iv: i32 = ((((value) as f64) * 1.9990000000000001_f64) as i32);
        'sw1: {
            let __sw = ((((value) as f64) * 1.9990000000000001_f64) as i32);
            match __sw {
                0 => {
                    vst_strncpy(text, "Normal");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Esses Only");
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
    }

    fn is_parameter_integral(&mut self, mut index: i32) -> bool {
        return (index == 4);
    }

    fn parameter_integral_upper_bound(&mut self, mut index: i32) -> i32 {
        return 1;
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        (*f) = ((v / 100_f64) as f32);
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
        let mut intensity: f64 =
            (pow(((self.A) as f64), ((5) as f64)) * (((8192) as f64) / overallscale));
        let mut sharpness: f64 = (((self.B) as f64) * 40_f64);
        if (sharpness < ((2) as f64)) {
            sharpness = ((2) as f64);
        }
        let mut speed: f64 = (0.10000000000000001_f64 / sharpness);
        let mut depth: f64 = (1_f64 / (((self.C) as f64) + 1.0E-4_f64));
        let mut iirAmount: f64 = ((self.D) as f64);
        let mut monitoring: f32 = self.E;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            self.sL[0] = inputSampleL;
            self.sR[0] = inputSampleR;
            {
                let mut x: i32 = ((sharpness) as i32);
                while (x > 0) {
                    self.sL[(x) as usize] = self.sL[((x).wrapping_sub(1)) as usize];
                    self.sR[(x) as usize] = self.sR[((x).wrapping_sub(1)) as usize];
                    x = x.wrapping_sub(1);
                }
            }
            self.mL[1] = ((self.sL[1] - self.sL[2]) * ((self.sL[1] - self.sL[2]) / 1.3_f64));
            self.mR[1] = ((self.sR[1] - self.sR[2]) * ((self.sR[1] - self.sR[2]) / 1.3_f64));
            {
                let mut x: i32 = ((sharpness - ((1) as f64)) as i32);
                while (x > 1) {
                    self.mL[(x) as usize] = ((self.sL[(x) as usize]
                        - self.sL[((x).wrapping_add(1)) as usize])
                        * ((self.sL[((x).wrapping_sub(1)) as usize] - self.sL[(x) as usize])
                            / 1.3_f64));
                    self.mR[(x) as usize] = ((self.sR[(x) as usize]
                        - self.sR[((x).wrapping_add(1)) as usize])
                        * ((self.sR[((x).wrapping_sub(1)) as usize] - self.sR[(x) as usize])
                            / 1.3_f64));
                    x = x.wrapping_sub(1);
                }
            }
            let mut senseL: f64 = ((fabs((self.mL[1] - self.mL[2])) * sharpness) * sharpness);
            let mut senseR: f64 = ((fabs((self.mR[1] - self.mR[2])) * sharpness) * sharpness);
            {
                let mut x: i32 = ((sharpness - ((1) as f64)) as i32);
                while (x > 0) {
                    let mut multL: f64 =
                        ((fabs((self.mL[(x) as usize] - self.mL[((x).wrapping_add(1)) as usize]))
                            * sharpness)
                            * sharpness);
                    if (multL < 1_f64) {
                        senseL *= multL;
                    }
                    let mut multR: f64 =
                        ((fabs((self.mR[(x) as usize] - self.mR[((x).wrapping_add(1)) as usize]))
                            * sharpness)
                            * sharpness);
                    if (multR < 1_f64) {
                        senseR *= multR;
                    }
                    x = x.wrapping_sub(1);
                }
            }
            senseL = (1_f64 + ((intensity * intensity) * senseL));
            if (senseL > intensity) {
                senseL = intensity;
            }
            senseR = (1_f64 + ((intensity * intensity) * senseR));
            if (senseR > intensity) {
                senseR = intensity;
            }
            if self.flip {
                self.iirSampleAL =
                    ((self.iirSampleAL * (((1) as f64) - iirAmount)) + (inputSampleL * iirAmount));
                self.iirSampleAR =
                    ((self.iirSampleAR * (((1) as f64) - iirAmount)) + (inputSampleR * iirAmount));
                self.ratioAL = ((self.ratioAL * (1_f64 - speed)) + (senseL * speed));
                self.ratioAR = ((self.ratioAR * (1_f64 - speed)) + (senseR * speed));
                if (self.ratioAL > depth) {
                    self.ratioAL = depth;
                }
                if (self.ratioAR > depth) {
                    self.ratioAR = depth;
                }
                if (self.ratioAL > 1_f64) {
                    inputSampleL =
                        (self.iirSampleAL + ((inputSampleL - self.iirSampleAL) / self.ratioAL));
                }
                if (self.ratioAR > 1_f64) {
                    inputSampleR =
                        (self.iirSampleAR + ((inputSampleR - self.iirSampleAR) / self.ratioAR));
                }
            } else {
                self.iirSampleBL =
                    ((self.iirSampleBL * (((1) as f64) - iirAmount)) + (inputSampleL * iirAmount));
                self.iirSampleBR =
                    ((self.iirSampleBR * (((1) as f64) - iirAmount)) + (inputSampleR * iirAmount));
                self.ratioBL = ((self.ratioBL * (1_f64 - speed)) + (senseL * speed));
                self.ratioBR = ((self.ratioBR * (1_f64 - speed)) + (senseR * speed));
                if (self.ratioBL > depth) {
                    self.ratioBL = depth;
                }
                if (self.ratioBR > depth) {
                    self.ratioBR = depth;
                }
                if (self.ratioAL > 1_f64) {
                    inputSampleL =
                        (self.iirSampleBL + ((inputSampleL - self.iirSampleBL) / self.ratioBL));
                }
                if (self.ratioAR > 1_f64) {
                    inputSampleR =
                        (self.iirSampleBR + ((inputSampleR - self.iirSampleBR) / self.ratioBR));
                }
            }
            self.flip = (!self.flip);
            if (((monitoring) as f64) > 0.49998999999999999_f64) {
                inputSampleL = (((inputs0[in1]) as f64) - inputSampleL);
                inputSampleR = (((inputs1[in2]) as f64) - inputSampleR);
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
