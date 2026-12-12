// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows PowerSag: port of `libs/airwindows/src/{PowerSag.h, PowerSag.cpp, PowerSagProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 2;

pub struct PowerSag {
    pub base: AwBase,
    fpdL: u32,
    fpdR: u32,
    dL: Vec<f64>,
    dR: Vec<f64>,
    controlL: f64,
    controlR: f64,
    gcount: i32,
    A: f32,
    B: f32,
}

impl PowerSag {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(PowerSag {
            base: AwBase::new(2),
            fpdL: 0,
            fpdR: 0,
            dL: vec![0.0; 9000],
            dR: vec![0.0; 9000],
            controlL: 0.0,
            controlR: 0.0,
            gcount: 0,
            A: 0.0,
            B: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        {
            let mut count: i32 = 0;
            while (count < 8999) {
                self.dL[(count) as usize] = ((0) as f64);
                self.dR[(count) as usize] = ((0) as f64);
                count = count.wrapping_add(1);
            }
        }
        self.controlL = ((0) as f64);
        self.controlR = ((0) as f64);
        self.gcount = 0;
        self.A = ((0.5_f64) as f32);
        self.B = ((0.25_f64) as f32);
        self.fpdL = ((1_f64) as u32);
        while (self.fpdL < ((16386) as u32)) {
            self.fpdL = ((self.base.rand()) as u32).wrapping_mul(4294967295_u32);
        }
        self.fpdR = ((1_f64) as u32);
        while (self.fpdR < ((16386) as u32)) {
            self.fpdR = ((self.base.rand()) as u32).wrapping_mul(4294967295_u32);
        }
    }
}

impl AirWin for PowerSag {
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
                    vst_strncpy(text, "Speed");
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
                        ((if isExternal { extVal } else { self.A }) * ((100) as f32)),
                        text,
                    );
                    break 'sw1;
                }
                1 => {
                    self.base.float2string(
                        ((if isExternal { extVal } else { self.B }) * ((100) as f32)),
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
        'sw1: {
            let __sw = index;
            match __sw {
                0 | 1 => {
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
        let mut intensity: f64 = (pow(((self.A) as f64), ((5) as f64)) * 80_f64);
        let mut depthA: f64 = pow(((self.B) as f64), ((2) as f64));
        let mut offsetA: i32 = ((depthA * ((3900) as f64)) as i32).wrapping_add(1);
        let mut clamp: f64 = 0.0;
        let mut thickness: f64 = 0.0;
        let mut out: f64 = 0.0;
        let mut bridgerectifier: f64 = 0.0;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            if (fabs(inputSampleL) < 1.18E-23_f64) {
                inputSampleL = (((self.fpdL) as f64) * 1.18E-17_f64);
            }
            if (fabs(inputSampleR) < 1.18E-23_f64) {
                inputSampleR = (((self.fpdR) as f64) * 1.18E-17_f64);
            }
            if ((self.gcount < 0) || (self.gcount > 4000)) {
                self.gcount = 4000;
            }
            self.dL[((self.gcount).wrapping_add(4000)) as usize] = {
                let __t = (fabs(inputSampleL) * intensity);
                self.dL[(self.gcount) as usize] = __t;
                __t
            };
            self.controlL += (self.dL[(self.gcount) as usize] / ((offsetA) as f64));
            self.controlL -=
                (self.dL[((self.gcount).wrapping_add(offsetA)) as usize] / ((offsetA) as f64));
            self.controlL -= 9.9999999999999995E-7_f64;
            clamp = ((1) as f64);
            if (self.controlL < ((0) as f64)) {
                self.controlL = ((0) as f64);
            }
            if (self.controlL > ((1) as f64)) {
                clamp -= (self.controlL - ((1) as f64));
                self.controlL = ((1) as f64);
            }
            if (clamp < 0.5_f64) {
                clamp = 0.5_f64;
            }
            thickness = (((1_f64 - self.controlL) * 2_f64) - 1_f64);
            out = fabs(thickness);
            bridgerectifier = fabs(inputSampleL);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            if (thickness > ((0) as f64)) {
                bridgerectifier = sin(bridgerectifier);
            } else {
                bridgerectifier = (((1) as f64) - cos(bridgerectifier));
            }
            if (inputSampleL > ((0) as f64)) {
                inputSampleL = ((inputSampleL * (((1) as f64) - out)) + (bridgerectifier * out));
            } else {
                inputSampleL = ((inputSampleL * (((1) as f64) - out)) - (bridgerectifier * out));
            }
            inputSampleL *= clamp;
            self.dR[((self.gcount).wrapping_add(4000)) as usize] = {
                let __t = (fabs(inputSampleR) * intensity);
                self.dR[(self.gcount) as usize] = __t;
                __t
            };
            self.controlR += (self.dR[(self.gcount) as usize] / ((offsetA) as f64));
            self.controlR -=
                (self.dR[((self.gcount).wrapping_add(offsetA)) as usize] / ((offsetA) as f64));
            self.controlR -= 9.9999999999999995E-7_f64;
            clamp = ((1) as f64);
            if (self.controlR < ((0) as f64)) {
                self.controlR = ((0) as f64);
            }
            if (self.controlR > ((1) as f64)) {
                clamp -= (self.controlR - ((1) as f64));
                self.controlR = ((1) as f64);
            }
            if (clamp < 0.5_f64) {
                clamp = 0.5_f64;
            }
            thickness = (((1_f64 - self.controlR) * 2_f64) - 1_f64);
            out = fabs(thickness);
            bridgerectifier = fabs(inputSampleR);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            if (thickness > ((0) as f64)) {
                bridgerectifier = sin(bridgerectifier);
            } else {
                bridgerectifier = (((1) as f64) - cos(bridgerectifier));
            }
            if (inputSampleR > ((0) as f64)) {
                inputSampleR = ((inputSampleR * (((1) as f64) - out)) + (bridgerectifier * out));
            } else {
                inputSampleR = ((inputSampleR * (((1) as f64) - out)) - (bridgerectifier * out));
            }
            inputSampleR *= clamp;
            self.gcount = self.gcount.wrapping_sub(1);
            let mut expon: i32 = 0;
            let _ = frexpf(((inputSampleL) as f32), &mut expon);
            self.fpdL ^= (self.fpdL << 13);
            self.fpdL ^= (self.fpdL >> 17);
            self.fpdL ^= (self.fpdL << 5);
            inputSampleL += (((((self.fpdL) as f64) - (((2147483647) as u32) as f64))
                * 5.4999999999999998E-36_f64)
                * pow(((2) as f64), (((expon).wrapping_add(62)) as f64)));
            let _ = frexpf(((inputSampleR) as f32), &mut expon);
            self.fpdR ^= (self.fpdR << 13);
            self.fpdR ^= (self.fpdR >> 17);
            self.fpdR ^= (self.fpdR << 5);
            inputSampleR += (((((self.fpdR) as f64) - (((2147483647) as u32) as f64))
                * 5.4999999999999998E-36_f64)
                * pow(((2) as f64), (((expon).wrapping_add(62)) as f64)));
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
