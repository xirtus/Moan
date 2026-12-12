// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Cabs: port of `libs/airwindows/src/{Cabs.h, Cabs.cpp, CabsProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 6;

pub struct Cabs {
    pub base: AwBase,
    ataLast3SampleL: f64,
    ataLast2SampleL: f64,
    ataLast1SampleL: f64,
    ataHalfwaySampleL: f64,
    ataHalfDrySampleL: f64,
    ataHalfDiffSampleL: f64,
    ataAL: f64,
    ataBL: f64,
    ataCL: f64,
    ataDrySampleL: f64,
    ataDiffSampleL: f64,
    ataPrevDiffSampleL: f64,
    bL: [f64; 90],
    lastSampleL: f64,
    lastHalfSampleL: f64,
    lastPostSampleL: f64,
    lastPostHalfSampleL: f64,
    postPostSampleL: f64,
    dL: [f64; 21],
    controlL: f64,
    iirHeadBumpAL: f64,
    iirHeadBumpBL: f64,
    iirHalfHeadBumpAL: f64,
    iirHalfHeadBumpBL: f64,
    lastRefL: [f64; 7],
    ataLast3SampleR: f64,
    ataLast2SampleR: f64,
    ataLast1SampleR: f64,
    ataHalfwaySampleR: f64,
    ataHalfDrySampleR: f64,
    ataHalfDiffSampleR: f64,
    ataAR: f64,
    ataBR: f64,
    ataCR: f64,
    ataDrySampleR: f64,
    ataDiffSampleR: f64,
    ataPrevDiffSampleR: f64,
    bR: [f64; 90],
    lastSampleR: f64,
    lastHalfSampleR: f64,
    lastPostSampleR: f64,
    lastPostHalfSampleR: f64,
    postPostSampleR: f64,
    dR: [f64; 21],
    controlR: f64,
    iirHeadBumpAR: f64,
    iirHeadBumpBR: f64,
    iirHalfHeadBumpAR: f64,
    iirHalfHeadBumpBR: f64,
    lastRefR: [f64; 7],
    flip: bool,
    ataFlip: bool,
    gcount: i32,
    cycle: i32,
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
    F: f32,
}

impl Cabs {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Cabs {
            base: AwBase::new(6),
            ataLast3SampleL: 0.0,
            ataLast2SampleL: 0.0,
            ataLast1SampleL: 0.0,
            ataHalfwaySampleL: 0.0,
            ataHalfDrySampleL: 0.0,
            ataHalfDiffSampleL: 0.0,
            ataAL: 0.0,
            ataBL: 0.0,
            ataCL: 0.0,
            ataDrySampleL: 0.0,
            ataDiffSampleL: 0.0,
            ataPrevDiffSampleL: 0.0,
            bL: [0.0; 90],
            lastSampleL: 0.0,
            lastHalfSampleL: 0.0,
            lastPostSampleL: 0.0,
            lastPostHalfSampleL: 0.0,
            postPostSampleL: 0.0,
            dL: [0.0; 21],
            controlL: 0.0,
            iirHeadBumpAL: 0.0,
            iirHeadBumpBL: 0.0,
            iirHalfHeadBumpAL: 0.0,
            iirHalfHeadBumpBL: 0.0,
            lastRefL: [0.0; 7],
            ataLast3SampleR: 0.0,
            ataLast2SampleR: 0.0,
            ataLast1SampleR: 0.0,
            ataHalfwaySampleR: 0.0,
            ataHalfDrySampleR: 0.0,
            ataHalfDiffSampleR: 0.0,
            ataAR: 0.0,
            ataBR: 0.0,
            ataCR: 0.0,
            ataDrySampleR: 0.0,
            ataDiffSampleR: 0.0,
            ataPrevDiffSampleR: 0.0,
            bR: [0.0; 90],
            lastSampleR: 0.0,
            lastHalfSampleR: 0.0,
            lastPostSampleR: 0.0,
            lastPostHalfSampleR: 0.0,
            postPostSampleR: 0.0,
            dR: [0.0; 21],
            controlR: 0.0,
            iirHeadBumpAR: 0.0,
            iirHeadBumpBR: 0.0,
            iirHalfHeadBumpAR: 0.0,
            iirHalfHeadBumpBR: 0.0,
            lastRefR: [0.0; 7],
            flip: false,
            ataFlip: false,
            gcount: 0,
            cycle: 0,
            fpdL: 0,
            fpdR: 0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
            E: 0.0,
            F: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0_f64) as f32);
        self.B = ((0.66000000000000003_f64) as f32);
        self.C = ((0.33000000000000002_f64) as f32);
        self.D = ((0.66000000000000003_f64) as f32);
        self.E = ((0.33000000000000002_f64) as f32);
        self.F = ((0.5_f64) as f32);
        self.ataLast3SampleL = {
            let __t = {
                let __t = 0_f64;
                self.ataLast1SampleL = __t;
                __t
            };
            self.ataLast2SampleL = __t;
            __t
        };
        self.ataHalfwaySampleL = {
            let __t = {
                let __t = 0_f64;
                self.ataHalfDiffSampleL = __t;
                __t
            };
            self.ataHalfDrySampleL = __t;
            __t
        };
        self.ataAL = {
            let __t = {
                let __t = {
                    let __t = {
                        let __t = {
                            let __t = 0_f64;
                            self.ataPrevDiffSampleL = __t;
                            __t
                        };
                        self.ataDiffSampleL = __t;
                        __t
                    };
                    self.ataDrySampleL = __t;
                    __t
                };
                self.ataCL = __t;
                __t
            };
            self.ataBL = __t;
            __t
        };
        {
            let mut count: i32 = 0;
            while (count < 90) {
                self.bL[(count) as usize] = ((0) as f64);
                count = count.wrapping_add(1);
            }
        }
        self.lastSampleL = 0_f64;
        self.lastHalfSampleL = 0_f64;
        self.lastPostSampleL = 0_f64;
        self.lastPostHalfSampleL = 0_f64;
        self.postPostSampleL = 0_f64;
        {
            let mut count: i32 = 0;
            while (count < 20) {
                self.dL[(count) as usize] = ((0) as f64);
                count = count.wrapping_add(1);
            }
        }
        self.controlL = ((0) as f64);
        self.iirHeadBumpAL = 0_f64;
        self.iirHeadBumpBL = 0_f64;
        self.iirHalfHeadBumpAL = 0_f64;
        self.iirHalfHeadBumpBL = 0_f64;
        {
            let mut count: i32 = 0;
            while (count < 6) {
                self.lastRefL[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        self.ataLast3SampleR = {
            let __t = {
                let __t = 0_f64;
                self.ataLast1SampleR = __t;
                __t
            };
            self.ataLast2SampleR = __t;
            __t
        };
        self.ataHalfwaySampleR = {
            let __t = {
                let __t = 0_f64;
                self.ataHalfDiffSampleR = __t;
                __t
            };
            self.ataHalfDrySampleR = __t;
            __t
        };
        self.ataAR = {
            let __t = {
                let __t = {
                    let __t = {
                        let __t = {
                            let __t = 0_f64;
                            self.ataPrevDiffSampleR = __t;
                            __t
                        };
                        self.ataDiffSampleR = __t;
                        __t
                    };
                    self.ataDrySampleR = __t;
                    __t
                };
                self.ataCR = __t;
                __t
            };
            self.ataBR = __t;
            __t
        };
        {
            let mut count: i32 = 0;
            while (count < 90) {
                self.bR[(count) as usize] = ((0) as f64);
                count = count.wrapping_add(1);
            }
        }
        self.lastSampleR = 0_f64;
        self.lastHalfSampleR = 0_f64;
        self.lastPostSampleR = 0_f64;
        self.lastPostHalfSampleR = 0_f64;
        self.postPostSampleR = 0_f64;
        {
            let mut count: i32 = 0;
            while (count < 20) {
                self.dR[(count) as usize] = ((0) as f64);
                count = count.wrapping_add(1);
            }
        }
        self.controlR = ((0) as f64);
        self.iirHeadBumpAR = 0_f64;
        self.iirHeadBumpBR = 0_f64;
        self.iirHalfHeadBumpAR = 0_f64;
        self.iirHalfHeadBumpBR = 0_f64;
        {
            let mut count: i32 = 0;
            while (count < 6) {
                self.lastRefR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        self.flip = false;
        self.ataFlip = false;
        self.gcount = 0;
        self.cycle = 0;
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

impl AirWin for Cabs {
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
                5 => {
                    self.F = value;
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
                5 => {
                    return self.F;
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
                    vst_strncpy(text, "Type");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Tone");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Room");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Size");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Off-Axis");
                    break 'sw1;
                }
                5 => {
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
                    'sw2: {
                        let __sw = ((((if isExternal { extVal } else { self.A }) as f64)
                            * 5.9989999999999997_f64) as i32);
                        match __sw {
                            0 => {
                                vst_strncpy(text, "Stack");
                                break 'sw2;
                            }
                            1 => {
                                vst_strncpy(text, "Vintage");
                                break 'sw2;
                            }
                            2 => {
                                vst_strncpy(text, "Boutique");
                                break 'sw2;
                            }
                            3 => {
                                vst_strncpy(text, "Large");
                                break 'sw2;
                            }
                            4 => {
                                vst_strncpy(text, "Small");
                                break 'sw2;
                            }
                            5 => {
                                vst_strncpy(text, "Bass Amp");
                                break 'sw2;
                            }
                            _ => {
                                break 'sw2;
                            }
                        }
                    }
                    break 'sw1;
                }
                1 => {
                    self.base
                        .float2string((if isExternal { extVal } else { self.B }), text);
                    break 'sw1;
                }
                2 => {
                    self.base
                        .float2string((if isExternal { extVal } else { self.C }), text);
                    break 'sw1;
                }
                3 => {
                    self.base
                        .float2string((if isExternal { extVal } else { self.D }), text);
                    break 'sw1;
                }
                4 => {
                    self.base
                        .float2string((if isExternal { extVal } else { self.E }), text);
                    break 'sw1;
                }
                5 => {
                    self.base
                        .float2string((if isExternal { extVal } else { self.F }), text);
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
                0 => {
                    vst_strncpy(text, "");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "");
                    break 'sw1;
                }
                5 => {
                    vst_strncpy(text, "");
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
        let mut cycleEnd: i32 = ((floor(overallscale)) as i32);
        if (cycleEnd < 1) {
            cycleEnd = 1;
        }
        if (cycleEnd > 4) {
            cycleEnd = 4;
        }
        if (self.cycle > (cycleEnd).wrapping_sub(1)) {
            self.cycle = (cycleEnd).wrapping_sub(1);
        }
        let mut speaker: i32 =
            ((floor((((self.A) as f64) * 5.9989999999999997_f64)) + ((1) as f64)) as i32);
        let mut colorIntensity: f64 = pow(((self.B) as f64), ((4) as f64));
        let mut correctboost: f64 = (1_f64 + (colorIntensity * ((4) as f64)));
        let mut correctdrygain: f64 = (1_f64 - colorIntensity);
        let mut threshold: f64 =
            (pow((1_f64 - ((self.C) as f64)), ((5) as f64)) + 0.021000000000000001_f64);
        let mut rarefaction: f64 = cbrt(threshold);
        let mut postThreshold: f64 = sqrt(rarefaction);
        let mut postRarefaction: f64 = cbrt(postThreshold);
        let mut postTrim: f64 = sqrt(postRarefaction);
        let mut HeadBumpFreq: f64 = (0.0298_f64 + ((1_f64 - ((self.D) as f64)) / 8_f64));
        let mut LowsPad: f64 = (0.12_f64 + (HeadBumpFreq * 12_f64));
        let mut dcblock: f64 = (pow(HeadBumpFreq, ((2) as f64)) / 8_f64);
        let mut heavy: f64 = pow(((self.E) as f64), ((3) as f64));
        let mut output: f64 = pow(((self.F) as f64), ((2) as f64));
        let mut dynamicconv: f64 = 5_f64;
        dynamicconv *= pow(((self.B) as f64), ((2) as f64));
        dynamicconv *= pow(((self.C) as f64), ((2) as f64));
        let mut offsetA: i32 = (4_i32).wrapping_add(((((self.D) as f64) * 5_f64) as i32));
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            if (fabs(inputSampleL) < 1.18E-23_f64) {
                inputSampleL = (((self.fpdL) as f64) * 1.18E-17_f64);
            }
            if (fabs(inputSampleR) < 1.18E-23_f64) {
                inputSampleR = (((self.fpdR) as f64) * 1.18E-17_f64);
            }
            self.cycle = self.cycle.wrapping_add(1);
            if (self.cycle == cycleEnd) {
                let mut ataDrySampleL: f64 = inputSampleL;
                let mut ataHalfwaySampleL: f64 = (((inputSampleL + self.ataLast1SampleL)
                    + (((-self.ataLast2SampleL) + self.ataLast3SampleL)
                        * 0.050000000000000003_f64))
                    / 2_f64);
                let mut ataHalfDrySampleL: f64 = ataHalfwaySampleL;
                self.ataLast3SampleL = self.ataLast2SampleL;
                self.ataLast2SampleL = self.ataLast1SampleL;
                self.ataLast1SampleL = inputSampleL;
                let mut ataDrySampleR: f64 = inputSampleR;
                let mut ataHalfwaySampleR: f64 = (((inputSampleR + self.ataLast1SampleR)
                    + (((-self.ataLast2SampleR) + self.ataLast3SampleR)
                        * 0.050000000000000003_f64))
                    / 2_f64);
                let mut ataHalfDrySampleR: f64 = ataHalfwaySampleR;
                self.ataLast3SampleR = self.ataLast2SampleR;
                self.ataLast2SampleR = self.ataLast1SampleR;
                self.ataLast1SampleR = inputSampleR;
                let mut clamp: f64 = (inputSampleL - self.lastSampleL);
                if (clamp > threshold) {
                    inputSampleL = (self.lastSampleL + threshold);
                }
                if ((-clamp) > rarefaction) {
                    inputSampleL = (self.lastSampleL - rarefaction);
                }
                self.lastSampleL = inputSampleL;
                clamp = (inputSampleR - self.lastSampleR);
                if (clamp > threshold) {
                    inputSampleR = (self.lastSampleR + threshold);
                }
                if ((-clamp) > rarefaction) {
                    inputSampleR = (self.lastSampleR - rarefaction);
                }
                self.lastSampleR = inputSampleR;
                clamp = (ataHalfwaySampleL - self.lastHalfSampleL);
                if (clamp > threshold) {
                    ataHalfwaySampleL = (self.lastHalfSampleL + threshold);
                }
                if ((-clamp) > rarefaction) {
                    ataHalfwaySampleL = (self.lastHalfSampleL - rarefaction);
                }
                self.lastHalfSampleL = ataHalfwaySampleL;
                clamp = (ataHalfwaySampleR - self.lastHalfSampleR);
                if (clamp > threshold) {
                    ataHalfwaySampleR = (self.lastHalfSampleR + threshold);
                }
                if ((-clamp) > rarefaction) {
                    ataHalfwaySampleR = (self.lastHalfSampleR - rarefaction);
                }
                self.lastHalfSampleR = ataHalfwaySampleR;
                ataHalfwaySampleL -= inputSampleL;
                ataHalfwaySampleR -= inputSampleR;
                if ((self.gcount < 0) || (self.gcount > 10)) {
                    self.gcount = 10;
                }
                self.dL[((self.gcount).wrapping_add(10)) as usize] = {
                    let __t = fabs(inputSampleL);
                    self.dL[(self.gcount) as usize] = __t;
                    __t
                };
                self.controlL += (self.dL[(self.gcount) as usize] / ((offsetA) as f64));
                self.controlL -=
                    (self.dL[((self.gcount).wrapping_add(offsetA)) as usize] / ((offsetA) as f64));
                self.controlL -= 1.0E-4_f64;
                if (self.controlL < ((0) as f64)) {
                    self.controlL = ((0) as f64);
                }
                if (self.controlL > ((13) as f64)) {
                    self.controlL = ((13) as f64);
                }
                self.dR[((self.gcount).wrapping_add(10)) as usize] = {
                    let __t = fabs(inputSampleR);
                    self.dR[(self.gcount) as usize] = __t;
                    __t
                };
                self.controlR += (self.dR[(self.gcount) as usize] / ((offsetA) as f64));
                self.controlR -=
                    (self.dR[((self.gcount).wrapping_add(offsetA)) as usize] / ((offsetA) as f64));
                self.controlR -= 1.0E-4_f64;
                if (self.controlR < ((0) as f64)) {
                    self.controlR = ((0) as f64);
                }
                if (self.controlR > ((13) as f64)) {
                    self.controlR = ((13) as f64);
                }
                self.gcount = self.gcount.wrapping_sub(1);
                let mut applyconvL: f64 = ((self.controlL / ((offsetA) as f64)) * dynamicconv);
                let mut applyconvR: f64 = ((self.controlR / ((offsetA) as f64)) * dynamicconv);
                self.bL[82] = self.bL[81];
                self.bL[81] = self.bL[80];
                self.bL[80] = self.bL[79];
                self.bL[79] = self.bL[78];
                self.bL[78] = self.bL[77];
                self.bL[77] = self.bL[76];
                self.bL[76] = self.bL[75];
                self.bL[75] = self.bL[74];
                self.bL[74] = self.bL[73];
                self.bL[73] = self.bL[72];
                self.bL[72] = self.bL[71];
                self.bL[71] = self.bL[70];
                self.bL[70] = self.bL[69];
                self.bL[69] = self.bL[68];
                self.bL[68] = self.bL[67];
                self.bL[67] = self.bL[66];
                self.bL[66] = self.bL[65];
                self.bL[65] = self.bL[64];
                self.bL[64] = self.bL[63];
                self.bL[63] = self.bL[62];
                self.bL[62] = self.bL[61];
                self.bL[61] = self.bL[60];
                self.bL[60] = self.bL[59];
                self.bL[59] = self.bL[58];
                self.bL[58] = self.bL[57];
                self.bL[57] = self.bL[56];
                self.bL[56] = self.bL[55];
                self.bL[55] = self.bL[54];
                self.bL[54] = self.bL[53];
                self.bL[53] = self.bL[52];
                self.bL[52] = self.bL[51];
                self.bL[51] = self.bL[50];
                self.bL[50] = self.bL[49];
                self.bL[49] = self.bL[48];
                self.bL[48] = self.bL[47];
                self.bL[47] = self.bL[46];
                self.bL[46] = self.bL[45];
                self.bL[45] = self.bL[44];
                self.bL[44] = self.bL[43];
                self.bL[43] = self.bL[42];
                self.bL[42] = self.bL[41];
                self.bL[41] = self.bL[40];
                self.bL[40] = self.bL[39];
                self.bL[39] = self.bL[38];
                self.bL[38] = self.bL[37];
                self.bL[37] = self.bL[36];
                self.bL[36] = self.bL[35];
                self.bL[35] = self.bL[34];
                self.bL[34] = self.bL[33];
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
                self.bL[0] = inputSampleL;
                self.bR[82] = self.bR[81];
                self.bR[81] = self.bR[80];
                self.bR[80] = self.bR[79];
                self.bR[79] = self.bR[78];
                self.bR[78] = self.bR[77];
                self.bR[77] = self.bR[76];
                self.bR[76] = self.bR[75];
                self.bR[75] = self.bR[74];
                self.bR[74] = self.bR[73];
                self.bR[73] = self.bR[72];
                self.bR[72] = self.bR[71];
                self.bR[71] = self.bR[70];
                self.bR[70] = self.bR[69];
                self.bR[69] = self.bR[68];
                self.bR[68] = self.bR[67];
                self.bR[67] = self.bR[66];
                self.bR[66] = self.bR[65];
                self.bR[65] = self.bR[64];
                self.bR[64] = self.bR[63];
                self.bR[63] = self.bR[62];
                self.bR[62] = self.bR[61];
                self.bR[61] = self.bR[60];
                self.bR[60] = self.bR[59];
                self.bR[59] = self.bR[58];
                self.bR[58] = self.bR[57];
                self.bR[57] = self.bR[56];
                self.bR[56] = self.bR[55];
                self.bR[55] = self.bR[54];
                self.bR[54] = self.bR[53];
                self.bR[53] = self.bR[52];
                self.bR[52] = self.bR[51];
                self.bR[51] = self.bR[50];
                self.bR[50] = self.bR[49];
                self.bR[49] = self.bR[48];
                self.bR[48] = self.bR[47];
                self.bR[47] = self.bR[46];
                self.bR[46] = self.bR[45];
                self.bR[45] = self.bR[44];
                self.bR[44] = self.bR[43];
                self.bR[43] = self.bR[42];
                self.bR[42] = self.bR[41];
                self.bR[41] = self.bR[40];
                self.bR[40] = self.bR[39];
                self.bR[39] = self.bR[38];
                self.bR[38] = self.bR[37];
                self.bR[37] = self.bR[36];
                self.bR[36] = self.bR[35];
                self.bR[35] = self.bR[34];
                self.bR[34] = self.bR[33];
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
                self.bR[0] = inputSampleR;
                let mut tempSampleL: f64 = 0_f64;
                let mut tempSampleR: f64 = 0_f64;
                'sw1: {
                    let __sw = speaker;
                    match __sw {
                        1 => {
                            tempSampleL += (self.bL[1]
                                * (1.2955048161047513_f64
                                    + (0.19713872057074355_f64 * applyconvL)));
                            tempSampleL += (self.bL[2]
                                * (1.4230256989546262_f64
                                    + (0.30599505521284787_f64 * applyconvL)));
                            tempSampleL += (self.bL[3]
                                * (1.2872819580419756_f64
                                    + (0.23168333460446133_f64 * applyconvL)));
                            tempSampleL += (self.bL[4]
                                * (0.8855378429082269_f64
                                    + (0.14263256172918892_f64 * applyconvL)));
                            tempSampleL += (self.bL[5]
                                * (0.37129054918432319_f64
                                    + (0.0015004094420592001_f64 * applyconvL)));
                            tempSampleL -= (self.bL[6]
                                * (0.1215095941255632_f64
                                    + (0.32776273620569107_f64 * applyconvL)));
                            tempSampleL -= (self.bL[7]
                                * (0.44900065463203775_f64
                                    + (0.74101214925298819_f64 * applyconvL)));
                            tempSampleL -= (self.bL[8]
                                * (0.54058781908186482_f64
                                    + (1.0782170745900839_f64 * applyconvL)));
                            tempSampleL -= (self.bL[9]
                                * (0.49361966401791391_f64
                                    + (1.2354010901485051_f64 * applyconvL)));
                            tempSampleL -= (self.bL[10]
                                * (0.39819495093078133_f64
                                    + (1.1124721373091775_f64 * applyconvL)));
                            tempSampleL -= (self.bL[11]
                                * (0.31379279985435521_f64
                                    + (0.80330360359638298_f64 * applyconvL)));
                            tempSampleL -= (self.bL[12]
                                * (0.30744359242808555_f64
                                    + (0.42132528876858205_f64 * applyconvL)));
                            tempSampleL -= (self.bL[13]
                                * (0.33943170284673974_f64
                                    + (0.091834183493899823_f64 * applyconvL)));
                            tempSampleL -= (self.bL[14]
                                * (0.33838775119286391_f64
                                    - (0.064530516585612707_f64 * applyconvL)));
                            tempSampleL -= (self.bL[15]
                                * (0.30682305697961665_f64
                                    - (0.095493802532492316_f64 * applyconvL)));
                            tempSampleL -= (self.bL[16]
                                * (0.23408741339295336_f64
                                    - (0.080834047323612768_f64 * applyconvL)));
                            tempSampleL -= (self.bL[17]
                                * (0.10411746814025019_f64
                                    + (0.0025365128124578001_f64 * applyconvL)));
                            tempSampleL += (self.bL[18]
                                * (0.00133623776084696_f64
                                    - (0.044472678708658203_f64 * applyconvL)));
                            tempSampleL += (self.bL[19]
                                * (0.02461903992114161_f64
                                    + (0.0753067173265555_f64 * applyconvL)));
                            tempSampleL += (self.bL[20]
                                * (0.020867158424753729_f64
                                    + (0.22795860236804899_f64 * applyconvL)));
                            tempSampleL += (self.bL[21]
                                * (0.027614336371009171_f64
                                    + (0.26108320417844094_f64 * applyconvL)));
                            tempSampleL += (self.bL[22]
                                * (0.044752853691625329_f64
                                    + (0.19160705011061663_f64 * applyconvL)));
                            tempSampleL += (self.bL[23]
                                * (0.094473383728623808_f64
                                    + (0.036815505087437993_f64 * applyconvL)));
                            tempSampleL += (self.bL[24]
                                * (0.1344589034372228_f64
                                    - (0.13713036462146147_f64 * applyconvL)));
                            tempSampleL += (self.bL[25]
                                * (0.13872868945088121_f64
                                    - (0.22401242373298191_f64 * applyconvL)));
                            tempSampleL += (self.bL[26]
                                * (0.14915650097434549_f64
                                    - (0.26718804981526367_f64 * applyconvL)));
                            tempSampleL += (self.bL[27]
                                * (0.12766643217091783_f64
                                    - (0.2774566479566043_f64 * applyconvL)));
                            tempSampleL += (self.bL[28]
                                * (0.036758497883931013_f64
                                    - (0.18338278173550679_f64 * applyconvL)));
                            tempSampleL -= (self.bL[29]
                                * (0.063073068642328353_f64
                                    + (0.060894808690407663_f64 * applyconvL)));
                            tempSampleL -= (self.bL[30]
                                * (0.14947389348962944_f64
                                    + (0.046421030547984798_f64 * applyconvL)));
                            tempSampleL -= (self.bL[31]
                                * (0.25235266566401526_f64
                                    + (0.084230625964605065_f64 * applyconvL)));
                            tempSampleL -= (self.bL[32]
                                * (0.33496344048679683_f64
                                    + (0.09808328256677995_f64 * applyconvL)));
                            tempSampleL -= (self.bL[33]
                                * (0.36590030482175445_f64
                                    + (0.10622650888958179_f64 * applyconvL)));
                            tempSampleL -= (self.bL[34]
                                * (0.35015197011464372_f64
                                    + (0.089820435160160472_f64 * applyconvL)));
                            tempSampleL -= (self.bL[35]
                                * (0.2680843758566509_f64
                                    + (0.0073556186022953303_f64 * applyconvL)));
                            tempSampleL -= (self.bL[36]
                                * (0.1162431854329122_f64
                                    - (0.071424843145104666_f64 * applyconvL)));
                            tempSampleL += (self.bL[37]
                                * (0.056170841653775512_f64
                                    + (0.11785854050350089_f64 * applyconvL)));
                            tempSampleL += (self.bL[38]
                                * (0.20540028692589385_f64
                                    + (0.20479174663329586_f64 * applyconvL)));
                            tempSampleL += (self.bL[39]
                                * (0.30455415003043818_f64
                                    + (0.29074864580096849_f64 * applyconvL)));
                            tempSampleL += (self.bL[40]
                                * (0.33810750937829476_f64
                                    + (0.29182307921316802_f64 * applyconvL)));
                            tempSampleL += (self.bL[41]
                                * (0.3193613336527743_f64
                                    + (0.26535537727394987_f64 * applyconvL)));
                            tempSampleL += (self.bL[42]
                                * (0.27388548321981876_f64
                                    + (0.1973504999053835_f64 * applyconvL)));
                            tempSampleL += (self.bL[43]
                                * (0.21454597517994098_f64
                                    + (0.064159092702472359_f64 * applyconvL)));
                            tempSampleL += (self.bL[44]
                                * (0.15001045817707717_f64
                                    - (0.038311185434045728_f64 * applyconvL)));
                            tempSampleL += (self.bL[45]
                                * (0.072834372846531381_f64
                                    - (0.092819524295437772_f64 * applyconvL)));
                            tempSampleL -= (self.bL[46]
                                * (0.039178721842413583_f64
                                    + (0.1430629146139881_f64 * applyconvL)));
                            tempSampleL -= (self.bL[47]
                                * (0.16695932032148642_f64
                                    + (0.19138995946950504_f64 * applyconvL)));
                            tempSampleL -= (self.bL[48]
                                * (0.27055854466909462_f64
                                    + (0.22531296466343192_f64 * applyconvL)));
                            tempSampleL -= (self.bL[49]
                                * (0.33256357307578271_f64
                                    + (0.23305840475692102_f64 * applyconvL)));
                            tempSampleL -= (self.bL[50]
                                * (0.33459770116834442_f64
                                    + (0.24091822618917569_f64 * applyconvL)));
                            tempSampleL -= (self.bL[51]
                                * (0.2715668723633809_f64
                                    + (0.24062938573512443_f64 * applyconvL)));
                            tempSampleL -= (self.bL[52]
                                * (0.17197093288412094_f64
                                    + (0.19083085091993421_f64 * applyconvL)));
                            tempSampleL -= (self.bL[53]
                                * (0.067386281959105426_f64
                                    + (0.10268609751019808_f64 * applyconvL)));
                            tempSampleL += (self.bL[54]
                                * (0.0022242921820429_f64
                                    + (0.014396644357205481_f64 * applyconvL)));
                            tempSampleL += (self.bL[55]
                                * (0.01346992803494091_f64
                                    + (0.15947137113534526_f64 * applyconvL)));
                            tempSampleL -= (self.bL[56]
                                * (0.02038911881377448_f64
                                    - (0.2676317075241616_f64 * applyconvL)));
                            tempSampleL -= (self.bL[57]
                                * (0.082335791781896872_f64
                                    - (0.29415931086406055_f64 * applyconvL)));
                            tempSampleL -= (self.bL[58]
                                * (0.15447855089824883_f64
                                    - (0.26489186990840807_f64 * applyconvL)));
                            tempSampleL -= (self.bL[59]
                                * (0.20518281113362655_f64
                                    - (0.16135382257522859_f64 * applyconvL)));
                            tempSampleL -= (self.bL[60]
                                * (0.22244686050232007_f64
                                    + (0.0084718039024743192_f64 * applyconvL)));
                            tempSampleL -= (self.bL[61]
                                * (0.21849243134998034_f64
                                    + (0.14460595245753741_f64 * applyconvL)));
                            tempSampleL -= (self.bL[62]
                                * (0.20256105734574054_f64
                                    + (0.18932793221831667_f64 * applyconvL)));
                            tempSampleL -= (self.bL[63]
                                * (0.18604070054295399_f64
                                    + (0.17250665610927965_f64 * applyconvL)));
                            tempSampleL -= (self.bL[64]
                                * (0.17222844322058231_f64
                                    + (0.12992472027850357_f64 * applyconvL)));
                            tempSampleL -= (self.bL[65]
                                * (0.14447856616566443_f64
                                    + (0.090892190021473085_f64 * applyconvL)));
                            tempSampleL -= (self.bL[66]
                                * (0.10385520794251019_f64
                                    + (0.086004658345705587_f64 * applyconvL)));
                            tempSampleL -= (self.bL[67]
                                * (0.071244356782650634_f64
                                    + (0.090715322105494281_f64 * applyconvL)));
                            tempSampleL -= (self.bL[68]
                                * (0.052168574611975722_f64
                                    + (0.067940617060702618_f64 * applyconvL)));
                            tempSampleL -= (self.bL[69]
                                * (0.052353819201841227_f64
                                    + (0.028181017179093461_f64 * applyconvL)));
                            tempSampleL -= (self.bL[70]
                                * (0.075697012455535256_f64
                                    - (0.0063422854476494596_f64 * applyconvL)));
                            tempSampleL -= (self.bL[71]
                                * (0.10320125382718826_f64
                                    - (0.027514869066441409_f64 * applyconvL)));
                            tempSampleL -= (self.bL[72]
                                * (0.12122120969079088_f64
                                    - (0.054340073121789331_f64 * applyconvL)));
                            tempSampleL -= (self.bL[73]
                                * (0.13438969117200902_f64
                                    - (0.091352185597138744_f64 * applyconvL)));
                            tempSampleL -= (self.bL[74]
                                * (0.13534390437529981_f64
                                    - (0.10437672041458675_f64 * applyconvL)));
                            tempSampleL -= (self.bL[75]
                                * (0.11424128854188388_f64
                                    - (0.086934507264625982_f64 * applyconvL)));
                            tempSampleL -= (self.bL[76]
                                * (0.081668945185961586_f64
                                    - (0.069499894314751204_f64 * applyconvL)));
                            tempSampleL -= (self.bL[77]
                                * (0.042939763785553052_f64
                                    - (0.057186251374218428_f64 * applyconvL)));
                            tempSampleL += (self.bL[78]
                                * (0.0093307632064440898_f64
                                    + (0.017282852115201381_f64 * applyconvL)));
                            tempSampleL += (self.bL[79]
                                * (0.064504303629181525_f64
                                    - (0.024929948336910219_f64 * applyconvL)));
                            tempSampleL += (self.bL[80]
                                * (0.10187400687649277_f64
                                    - (0.035784559405324032_f64 * applyconvL)));
                            tempSampleL += (self.bL[81]
                                * (0.11039763294094571_f64
                                    - (0.039955235175735078_f64 * applyconvL)));
                            tempSampleL += (self.bL[82]
                                * (0.085579607760245466_f64
                                    - (0.034825143094925272_f64 * applyconvL)));
                            tempSampleL += (self.bL[83]
                                * (0.02730881850805332_f64
                                    - (0.0051475010841112697_f64 * applyconvL)));
                            tempSampleR += (self.bR[1]
                                * (1.2955048161047513_f64
                                    + (0.19713872057074355_f64 * applyconvR)));
                            tempSampleR += (self.bR[2]
                                * (1.4230256989546262_f64
                                    + (0.30599505521284787_f64 * applyconvR)));
                            tempSampleR += (self.bR[3]
                                * (1.2872819580419756_f64
                                    + (0.23168333460446133_f64 * applyconvR)));
                            tempSampleR += (self.bR[4]
                                * (0.8855378429082269_f64
                                    + (0.14263256172918892_f64 * applyconvR)));
                            tempSampleR += (self.bR[5]
                                * (0.37129054918432319_f64
                                    + (0.0015004094420592001_f64 * applyconvR)));
                            tempSampleR -= (self.bR[6]
                                * (0.1215095941255632_f64
                                    + (0.32776273620569107_f64 * applyconvR)));
                            tempSampleR -= (self.bR[7]
                                * (0.44900065463203775_f64
                                    + (0.74101214925298819_f64 * applyconvR)));
                            tempSampleR -= (self.bR[8]
                                * (0.54058781908186482_f64
                                    + (1.0782170745900839_f64 * applyconvR)));
                            tempSampleR -= (self.bR[9]
                                * (0.49361966401791391_f64
                                    + (1.2354010901485051_f64 * applyconvR)));
                            tempSampleR -= (self.bR[10]
                                * (0.39819495093078133_f64
                                    + (1.1124721373091775_f64 * applyconvR)));
                            tempSampleR -= (self.bR[11]
                                * (0.31379279985435521_f64
                                    + (0.80330360359638298_f64 * applyconvR)));
                            tempSampleR -= (self.bR[12]
                                * (0.30744359242808555_f64
                                    + (0.42132528876858205_f64 * applyconvR)));
                            tempSampleR -= (self.bR[13]
                                * (0.33943170284673974_f64
                                    + (0.091834183493899823_f64 * applyconvR)));
                            tempSampleR -= (self.bR[14]
                                * (0.33838775119286391_f64
                                    - (0.064530516585612707_f64 * applyconvR)));
                            tempSampleR -= (self.bR[15]
                                * (0.30682305697961665_f64
                                    - (0.095493802532492316_f64 * applyconvR)));
                            tempSampleR -= (self.bR[16]
                                * (0.23408741339295336_f64
                                    - (0.080834047323612768_f64 * applyconvR)));
                            tempSampleR -= (self.bR[17]
                                * (0.10411746814025019_f64
                                    + (0.0025365128124578001_f64 * applyconvR)));
                            tempSampleR += (self.bR[18]
                                * (0.00133623776084696_f64
                                    - (0.044472678708658203_f64 * applyconvR)));
                            tempSampleR += (self.bR[19]
                                * (0.02461903992114161_f64
                                    + (0.0753067173265555_f64 * applyconvR)));
                            tempSampleR += (self.bR[20]
                                * (0.020867158424753729_f64
                                    + (0.22795860236804899_f64 * applyconvR)));
                            tempSampleR += (self.bR[21]
                                * (0.027614336371009171_f64
                                    + (0.26108320417844094_f64 * applyconvR)));
                            tempSampleR += (self.bR[22]
                                * (0.044752853691625329_f64
                                    + (0.19160705011061663_f64 * applyconvR)));
                            tempSampleR += (self.bR[23]
                                * (0.094473383728623808_f64
                                    + (0.036815505087437993_f64 * applyconvR)));
                            tempSampleR += (self.bR[24]
                                * (0.1344589034372228_f64
                                    - (0.13713036462146147_f64 * applyconvR)));
                            tempSampleR += (self.bR[25]
                                * (0.13872868945088121_f64
                                    - (0.22401242373298191_f64 * applyconvR)));
                            tempSampleR += (self.bR[26]
                                * (0.14915650097434549_f64
                                    - (0.26718804981526367_f64 * applyconvR)));
                            tempSampleR += (self.bR[27]
                                * (0.12766643217091783_f64
                                    - (0.2774566479566043_f64 * applyconvR)));
                            tempSampleR += (self.bR[28]
                                * (0.036758497883931013_f64
                                    - (0.18338278173550679_f64 * applyconvR)));
                            tempSampleR -= (self.bR[29]
                                * (0.063073068642328353_f64
                                    + (0.060894808690407663_f64 * applyconvR)));
                            tempSampleR -= (self.bR[30]
                                * (0.14947389348962944_f64
                                    + (0.046421030547984798_f64 * applyconvR)));
                            tempSampleR -= (self.bR[31]
                                * (0.25235266566401526_f64
                                    + (0.084230625964605065_f64 * applyconvR)));
                            tempSampleR -= (self.bR[32]
                                * (0.33496344048679683_f64
                                    + (0.09808328256677995_f64 * applyconvR)));
                            tempSampleR -= (self.bR[33]
                                * (0.36590030482175445_f64
                                    + (0.10622650888958179_f64 * applyconvR)));
                            tempSampleR -= (self.bR[34]
                                * (0.35015197011464372_f64
                                    + (0.089820435160160472_f64 * applyconvR)));
                            tempSampleR -= (self.bR[35]
                                * (0.2680843758566509_f64
                                    + (0.0073556186022953303_f64 * applyconvR)));
                            tempSampleR -= (self.bR[36]
                                * (0.1162431854329122_f64
                                    - (0.071424843145104666_f64 * applyconvR)));
                            tempSampleR += (self.bR[37]
                                * (0.056170841653775512_f64
                                    + (0.11785854050350089_f64 * applyconvR)));
                            tempSampleR += (self.bR[38]
                                * (0.20540028692589385_f64
                                    + (0.20479174663329586_f64 * applyconvR)));
                            tempSampleR += (self.bR[39]
                                * (0.30455415003043818_f64
                                    + (0.29074864580096849_f64 * applyconvR)));
                            tempSampleR += (self.bR[40]
                                * (0.33810750937829476_f64
                                    + (0.29182307921316802_f64 * applyconvR)));
                            tempSampleR += (self.bR[41]
                                * (0.3193613336527743_f64
                                    + (0.26535537727394987_f64 * applyconvR)));
                            tempSampleR += (self.bR[42]
                                * (0.27388548321981876_f64
                                    + (0.1973504999053835_f64 * applyconvR)));
                            tempSampleR += (self.bR[43]
                                * (0.21454597517994098_f64
                                    + (0.064159092702472359_f64 * applyconvR)));
                            tempSampleR += (self.bR[44]
                                * (0.15001045817707717_f64
                                    - (0.038311185434045728_f64 * applyconvR)));
                            tempSampleR += (self.bR[45]
                                * (0.072834372846531381_f64
                                    - (0.092819524295437772_f64 * applyconvR)));
                            tempSampleR -= (self.bR[46]
                                * (0.039178721842413583_f64
                                    + (0.1430629146139881_f64 * applyconvR)));
                            tempSampleR -= (self.bR[47]
                                * (0.16695932032148642_f64
                                    + (0.19138995946950504_f64 * applyconvR)));
                            tempSampleR -= (self.bR[48]
                                * (0.27055854466909462_f64
                                    + (0.22531296466343192_f64 * applyconvR)));
                            tempSampleR -= (self.bR[49]
                                * (0.33256357307578271_f64
                                    + (0.23305840475692102_f64 * applyconvR)));
                            tempSampleR -= (self.bR[50]
                                * (0.33459770116834442_f64
                                    + (0.24091822618917569_f64 * applyconvR)));
                            tempSampleR -= (self.bR[51]
                                * (0.2715668723633809_f64
                                    + (0.24062938573512443_f64 * applyconvR)));
                            tempSampleR -= (self.bR[52]
                                * (0.17197093288412094_f64
                                    + (0.19083085091993421_f64 * applyconvR)));
                            tempSampleR -= (self.bR[53]
                                * (0.067386281959105426_f64
                                    + (0.10268609751019808_f64 * applyconvR)));
                            tempSampleR += (self.bR[54]
                                * (0.0022242921820429_f64
                                    + (0.014396644357205481_f64 * applyconvR)));
                            tempSampleR += (self.bR[55]
                                * (0.01346992803494091_f64
                                    + (0.15947137113534526_f64 * applyconvR)));
                            tempSampleR -= (self.bR[56]
                                * (0.02038911881377448_f64
                                    - (0.2676317075241616_f64 * applyconvR)));
                            tempSampleR -= (self.bR[57]
                                * (0.082335791781896872_f64
                                    - (0.29415931086406055_f64 * applyconvR)));
                            tempSampleR -= (self.bR[58]
                                * (0.15447855089824883_f64
                                    - (0.26489186990840807_f64 * applyconvR)));
                            tempSampleR -= (self.bR[59]
                                * (0.20518281113362655_f64
                                    - (0.16135382257522859_f64 * applyconvR)));
                            tempSampleR -= (self.bR[60]
                                * (0.22244686050232007_f64
                                    + (0.0084718039024743192_f64 * applyconvR)));
                            tempSampleR -= (self.bR[61]
                                * (0.21849243134998034_f64
                                    + (0.14460595245753741_f64 * applyconvR)));
                            tempSampleR -= (self.bR[62]
                                * (0.20256105734574054_f64
                                    + (0.18932793221831667_f64 * applyconvR)));
                            tempSampleR -= (self.bR[63]
                                * (0.18604070054295399_f64
                                    + (0.17250665610927965_f64 * applyconvR)));
                            tempSampleR -= (self.bR[64]
                                * (0.17222844322058231_f64
                                    + (0.12992472027850357_f64 * applyconvR)));
                            tempSampleR -= (self.bR[65]
                                * (0.14447856616566443_f64
                                    + (0.090892190021473085_f64 * applyconvR)));
                            tempSampleR -= (self.bR[66]
                                * (0.10385520794251019_f64
                                    + (0.086004658345705587_f64 * applyconvR)));
                            tempSampleR -= (self.bR[67]
                                * (0.071244356782650634_f64
                                    + (0.090715322105494281_f64 * applyconvR)));
                            tempSampleR -= (self.bR[68]
                                * (0.052168574611975722_f64
                                    + (0.067940617060702618_f64 * applyconvR)));
                            tempSampleR -= (self.bR[69]
                                * (0.052353819201841227_f64
                                    + (0.028181017179093461_f64 * applyconvR)));
                            tempSampleR -= (self.bR[70]
                                * (0.075697012455535256_f64
                                    - (0.0063422854476494596_f64 * applyconvR)));
                            tempSampleR -= (self.bR[71]
                                * (0.10320125382718826_f64
                                    - (0.027514869066441409_f64 * applyconvR)));
                            tempSampleR -= (self.bR[72]
                                * (0.12122120969079088_f64
                                    - (0.054340073121789331_f64 * applyconvR)));
                            tempSampleR -= (self.bR[73]
                                * (0.13438969117200902_f64
                                    - (0.091352185597138744_f64 * applyconvR)));
                            tempSampleR -= (self.bR[74]
                                * (0.13534390437529981_f64
                                    - (0.10437672041458675_f64 * applyconvR)));
                            tempSampleR -= (self.bR[75]
                                * (0.11424128854188388_f64
                                    - (0.086934507264625982_f64 * applyconvR)));
                            tempSampleR -= (self.bR[76]
                                * (0.081668945185961586_f64
                                    - (0.069499894314751204_f64 * applyconvR)));
                            tempSampleR -= (self.bR[77]
                                * (0.042939763785553052_f64
                                    - (0.057186251374218428_f64 * applyconvR)));
                            tempSampleR += (self.bR[78]
                                * (0.0093307632064440898_f64
                                    + (0.017282852115201381_f64 * applyconvR)));
                            tempSampleR += (self.bR[79]
                                * (0.064504303629181525_f64
                                    - (0.024929948336910219_f64 * applyconvR)));
                            tempSampleR += (self.bR[80]
                                * (0.10187400687649277_f64
                                    - (0.035784559405324032_f64 * applyconvR)));
                            tempSampleR += (self.bR[81]
                                * (0.11039763294094571_f64
                                    - (0.039955235175735078_f64 * applyconvR)));
                            tempSampleR += (self.bR[82]
                                * (0.085579607760245466_f64
                                    - (0.034825143094925272_f64 * applyconvR)));
                            tempSampleR += (self.bR[83]
                                * (0.02730881850805332_f64
                                    - (0.0051475010841112697_f64 * applyconvR)));
                            break 'sw1;
                        }
                        2 => {
                            tempSampleL += (self.bL[1]
                                * (1.316982503133084_f64
                                    - (0.081406164976216333_f64 * applyconvL)));
                            tempSampleL += (self.bL[2]
                                * (1.4722901694991533_f64
                                    - (0.27680278993637253_f64 * applyconvL)));
                            tempSampleL += (self.bL[3]
                                * (1.3041010908604496_f64
                                    - (0.35629113432046489_f64 * applyconvL)));
                            tempSampleL += (self.bL[4]
                                * (0.81766210474551259_f64
                                    - (0.26808782337659753_f64 * applyconvL)));
                            tempSampleL += (self.bL[5]
                                * (0.19868872545506663_f64
                                    - (0.11105517193919669_f64 * applyconvL)));
                            tempSampleL -= (self.bL[6]
                                * (0.39115909132567039_f64
                                    - (0.12630622002682679_f64 * applyconvL)));
                            tempSampleL -= (self.bL[7]
                                * (0.76881891559343573_f64
                                    - (0.40879849500403143_f64 * applyconvL)));
                            tempSampleL -= (self.bL[8]
                                * (0.8714686178268034_f64
                                    - (0.59529560488000599_f64 * applyconvL)));
                            tempSampleL -= (self.bL[9]
                                * (0.7950457593256367_f64
                                    - (0.60877047551611796_f64 * applyconvL)));
                            tempSampleL -= (self.bL[10]
                                * (0.61653017622406314_f64
                                    - (0.47662851438557335_f64 * applyconvL)));
                            tempSampleL -= (self.bL[11]
                                * (0.40718195794382067_f64
                                    - (0.24955839378539713_f64 * applyconvL)));
                            tempSampleL -= (self.bL[12]
                                * (0.31794900040616203_f64
                                    - (0.041697922596006132_f64 * applyconvL)));
                            tempSampleL -= (self.bL[13]
                                * (0.41075032540217843_f64
                                    + (0.0036848399607628001_f64 * applyconvL)));
                            tempSampleL -= (self.bL[14]
                                * (0.56901352922170667_f64
                                    - (0.11027360805893105_f64 * applyconvL)));
                            tempSampleL -= (self.bL[15]
                                * (0.62443222391889264_f64
                                    - (0.22198075154245228_f64 * applyconvL)));
                            tempSampleL -= (self.bL[16]
                                * (0.53462856723129204_f64
                                    - (0.22933544545324852_f64 * applyconvL)));
                            tempSampleL -= (self.bL[17]
                                * (0.34441703361995046_f64
                                    - (0.12956809502269492_f64 * applyconvL)));
                            tempSampleL -= (self.bL[18]
                                * (0.13947052337867882_f64
                                    + (0.0033977505596279899_f64 * applyconvL)));
                            tempSampleL += (self.bL[19]
                                * (0.037712526489284838_f64
                                    - (0.10863931549251718_f64 * applyconvL)));
                            tempSampleL += (self.bL[20]
                                * (0.18280210770271693_f64
                                    - (0.17413646599296417_f64 * applyconvL)));
                            tempSampleL += (self.bL[21]
                                * (0.24621986701761467_f64
                                    - (0.14547053270435095_f64 * applyconvL)));
                            tempSampleL += (self.bL[22]
                                * (0.2234707514273736_f64
                                    - (0.024938694901040309_f64 * applyconvL)));
                            tempSampleL += (self.bL[23]
                                * (0.14346348482123716_f64
                                    + (0.11284054747963246_f64 * applyconvL)));
                            tempSampleL += (self.bL[24]
                                * (0.0083436486291602798_f64
                                    + (0.24284684053733926_f64 * applyconvL)));
                            tempSampleL -= (self.bL[25]
                                * (0.11559740296078347_f64
                                    - (0.32623054435304538_f64 * applyconvL)));
                            tempSampleL -= (self.bL[26]
                                * (0.1806760456128306_f64
                                    - (0.32311481551122478_f64 * applyconvL)));
                            tempSampleL -= (self.bL[27]
                                * (0.22927997789035612_f64
                                    - (0.26991539052832925_f64 * applyconvL)));
                            tempSampleL -= (self.bL[28]
                                * (0.28487666578669446_f64
                                    - (0.22437227250279349_f64 * applyconvL)));
                            tempSampleL -= (self.bL[29]
                                * (0.31992973037153838_f64
                                    - (0.15289876100963865_f64 * applyconvL)));
                            tempSampleL -= (self.bL[30]
                                * (0.35174606303520733_f64
                                    - (0.056562930230866282_f64 * applyconvL)));
                            tempSampleL -= (self.bL[31]
                                * (0.36894898011375254_f64
                                    + (0.043339254214635581_f64 * applyconvL)));
                            tempSampleL -= (self.bL[32]
                                * (0.32567576055307507_f64
                                    + (0.14594589410921388_f64 * applyconvL)));
                            tempSampleL -= (self.bL[33]
                                * (0.27440135050585784_f64
                                    + (0.15529667398122521_f64 * applyconvL)));
                            tempSampleL -= (self.bL[34]
                                * (0.21998973785078091_f64
                                    + (0.050835537371571038_f64 * applyconvL)));
                            tempSampleL -= (self.bL[35]
                                * (0.10323624876862457_f64
                                    - (0.046518295941999632_f64 * applyconvL)));
                            tempSampleL += (self.bL[36]
                                * (0.020916036878510739_f64
                                    + (0.12000046818439322_f64 * applyconvL)));
                            tempSampleL += (self.bL[37]
                                * (0.11344930914138468_f64
                                    + (0.17697142512225839_f64 * applyconvL)));
                            tempSampleL += (self.bL[38]
                                * (0.22766779627643968_f64
                                    + (0.13645102964003858_f64 * applyconvL)));
                            tempSampleL += (self.bL[39]
                                * (0.38378309953638229_f64
                                    - (0.01997653307333791_f64 * applyconvL)));
                            tempSampleL += (self.bL[40]
                                * (0.52789400804568076_f64
                                    - (0.21409137428422448_f64 * applyconvL)));
                            tempSampleL += (self.bL[41]
                                * (0.5544463029693828_f64
                                    - (0.32331980931576626_f64 * applyconvL)));
                            tempSampleL += (self.bL[42]
                                * (0.42333237669264601_f64
                                    - (0.2685584746304428_f64 * applyconvL)));
                            tempSampleL += (self.bL[43]
                                * (0.21942831522035078_f64
                                    - (0.12051365248820624_f64 * applyconvL)));
                            tempSampleL -= (self.bL[44]
                                * (0.0058416942783063299_f64
                                    - (0.037069701712803292_f64 * applyconvL)));
                            tempSampleL -= (self.bL[45]
                                * (0.24279799124660351_f64
                                    - (0.17296440491477982_f64 * applyconvL)));
                            tempSampleL -= (self.bL[46]
                                * (0.40173760787507085_f64
                                    - (0.21717989835163351_f64 * applyconvL)));
                            tempSampleL -= (self.bL[47]
                                * (0.43930035724188155_f64
                                    - (0.16425928481378199_f64 * applyconvL)));
                            tempSampleL -= (self.bL[48]
                                * (0.41067765934041811_f64
                                    - (0.10390115786636855_f64 * applyconvL)));
                            tempSampleL -= (self.bL[49]
                                * (0.34409235547165967_f64
                                    - (0.072681593774119202_f64 * applyconvL)));
                            tempSampleL -= (self.bL[50]
                                * (0.26542883122568151_f64
                                    - (0.054834574973657853_f64 * applyconvL)));
                            tempSampleL -= (self.bL[51]
                                * (0.220247547761388_f64
                                    - (0.064848979500875981_f64 * applyconvL)));
                            tempSampleL -= (self.bL[52]
                                * (0.20394367993632415_f64
                                    - (0.087463097319521801_f64 * applyconvL)));
                            tempSampleL -= (self.bL[53]
                                * (0.17565242431124092_f64
                                    - (0.076113095380787602_f64 * applyconvL)));
                            tempSampleL -= (self.bL[54]
                                * (0.10116623231246825_f64
                                    - (0.0064281870629511201_f64 * applyconvL)));
                            tempSampleL -= (self.bL[55]
                                * (0.0078264827205363208_f64
                                    + (0.080041412676850041_f64 * applyconvL)));
                            tempSampleL += (self.bL[56]
                                * (0.050590460067473232_f64
                                    - (0.1243667638754849_f64 * applyconvL)));
                            tempSampleL += (self.bL[57]
                                * (0.062415315532544667_f64
                                    - (0.11530779547021434_f64 * applyconvL)));
                            tempSampleL += (self.bL[58]
                                * (0.049526945871018357_f64
                                    - (0.08340945324333944_f64 * applyconvL)));
                            tempSampleL += (self.bL[59]
                                * (0.0084387329440168707_f64
                                    - (0.032796590525629027_f64 * applyconvL)));
                            tempSampleL -= (self.bL[60]
                                * (0.05161338949440241_f64
                                    - (0.034281811491637983_f64 * applyconvL)));
                            tempSampleL -= (self.bL[61]
                                * (0.081655201469020125_f64
                                    - (0.081967460922831095_f64 * applyconvL)));
                            tempSampleL -= (self.bL[62]
                                * (0.066395328499353201_f64
                                    - (0.097974627818963294_f64 * applyconvL)));
                            tempSampleL -= (self.bL[63]
                                * (0.029534309106616211_f64
                                    - (0.091756129385157634_f64 * applyconvL)));
                            tempSampleL += (self.bL[64]
                                * (0.0074105854744293802_f64
                                    + (0.054420910487319667_f64 * applyconvL)));
                            tempSampleL += (self.bL[65]
                                * (0.018328661253917269_f64
                                    + (0.0030624369364368699_f64 * applyconvL)));
                            tempSampleL += (self.bL[66]
                                * (0.0052696423037357299_f64
                                    - (0.043641026611364098_f64 * applyconvL)));
                            tempSampleL -= (self.bL[67]
                                * (0.0030098437384819998_f64
                                    + (0.097427378412788798_f64 * applyconvL)));
                            tempSampleL -= (self.bL[68]
                                * (0.0041361676957669402_f64
                                    + (0.14380661694523073_f64 * applyconvL)));
                            tempSampleL -= (self.bL[69]
                                * (0.0058876903493141897_f64
                                    + (0.16012843578892538_f64 * applyconvL)));
                            tempSampleL -= (self.bL[70]
                                * (0.0068858823945058103_f64
                                    + (0.14074464279305798_f64 * applyconvL)));
                            tempSampleL -= (self.bL[71]
                                * (0.022773079929263151_f64
                                    + (0.079147521918013664_f64 * applyconvL)));
                            tempSampleL -= (self.bL[72]
                                * (0.046271660911808767_f64
                                    - (0.0019278726806720801_f64 * applyconvL)));
                            tempSampleL -= (self.bL[73]
                                * (0.055620458974557863_f64
                                    - (0.059328687276657473_f64 * applyconvL)));
                            tempSampleL -= (self.bL[74]
                                * (0.051342437849221649_f64
                                    - (0.082453347988680897_f64 * applyconvL)));
                            tempSampleL -= (self.bL[75]
                                * (0.047194094722399188_f64
                                    - (0.074986806292538247_f64 * applyconvL)));
                            tempSampleL -= (self.bL[76]
                                * (0.058897389142664153_f64
                                    - (0.061161270180436968_f64 * applyconvL)));
                            tempSampleL -= (self.bL[77]
                                * (0.09428363535111127_f64
                                    - (0.065358688678638338_f64 * applyconvL)));
                            tempSampleL -= (self.bL[78]
                                * (0.15181756953225126_f64
                                    - (0.08982979655234427_f64 * applyconvL)));
                            tempSampleL -= (self.bL[79]
                                * (0.2087896945603667_f64
                                    - (0.10761070891499538_f64 * applyconvL)));
                            tempSampleL -= (self.bL[80]
                                * (0.2264788558181379_f64
                                    - (0.084625425103491247_f64 * applyconvL)));
                            tempSampleL -= (self.bL[81]
                                * (0.19723482443646323_f64
                                    - (0.02665160920736287_f64 * applyconvL)));
                            tempSampleL -= (self.bL[82]
                                * (0.16441643451155163_f64
                                    + (0.02314691954338197_f64 * applyconvL)));
                            tempSampleL -= (self.bL[83]
                                * (0.15201914054931515_f64
                                    + (0.044249034938868392_f64 * applyconvL)));
                            tempSampleL -= (self.bL[84]
                                * (0.15454370641307855_f64
                                    + (0.042232037979130083_f64 * applyconvL)));
                            tempSampleR += (self.bR[1]
                                * (1.316982503133084_f64
                                    - (0.081406164976216333_f64 * applyconvR)));
                            tempSampleR += (self.bR[2]
                                * (1.4722901694991533_f64
                                    - (0.27680278993637253_f64 * applyconvR)));
                            tempSampleR += (self.bR[3]
                                * (1.3041010908604496_f64
                                    - (0.35629113432046489_f64 * applyconvR)));
                            tempSampleR += (self.bR[4]
                                * (0.81766210474551259_f64
                                    - (0.26808782337659753_f64 * applyconvR)));
                            tempSampleR += (self.bR[5]
                                * (0.19868872545506663_f64
                                    - (0.11105517193919669_f64 * applyconvR)));
                            tempSampleR -= (self.bR[6]
                                * (0.39115909132567039_f64
                                    - (0.12630622002682679_f64 * applyconvR)));
                            tempSampleR -= (self.bR[7]
                                * (0.76881891559343573_f64
                                    - (0.40879849500403143_f64 * applyconvR)));
                            tempSampleR -= (self.bR[8]
                                * (0.8714686178268034_f64
                                    - (0.59529560488000599_f64 * applyconvR)));
                            tempSampleR -= (self.bR[9]
                                * (0.7950457593256367_f64
                                    - (0.60877047551611796_f64 * applyconvR)));
                            tempSampleR -= (self.bR[10]
                                * (0.61653017622406314_f64
                                    - (0.47662851438557335_f64 * applyconvR)));
                            tempSampleR -= (self.bR[11]
                                * (0.40718195794382067_f64
                                    - (0.24955839378539713_f64 * applyconvR)));
                            tempSampleR -= (self.bR[12]
                                * (0.31794900040616203_f64
                                    - (0.041697922596006132_f64 * applyconvR)));
                            tempSampleR -= (self.bR[13]
                                * (0.41075032540217843_f64
                                    + (0.0036848399607628001_f64 * applyconvR)));
                            tempSampleR -= (self.bR[14]
                                * (0.56901352922170667_f64
                                    - (0.11027360805893105_f64 * applyconvR)));
                            tempSampleR -= (self.bR[15]
                                * (0.62443222391889264_f64
                                    - (0.22198075154245228_f64 * applyconvR)));
                            tempSampleR -= (self.bR[16]
                                * (0.53462856723129204_f64
                                    - (0.22933544545324852_f64 * applyconvR)));
                            tempSampleR -= (self.bR[17]
                                * (0.34441703361995046_f64
                                    - (0.12956809502269492_f64 * applyconvR)));
                            tempSampleR -= (self.bR[18]
                                * (0.13947052337867882_f64
                                    + (0.0033977505596279899_f64 * applyconvR)));
                            tempSampleR += (self.bR[19]
                                * (0.037712526489284838_f64
                                    - (0.10863931549251718_f64 * applyconvR)));
                            tempSampleR += (self.bR[20]
                                * (0.18280210770271693_f64
                                    - (0.17413646599296417_f64 * applyconvR)));
                            tempSampleR += (self.bR[21]
                                * (0.24621986701761467_f64
                                    - (0.14547053270435095_f64 * applyconvR)));
                            tempSampleR += (self.bR[22]
                                * (0.2234707514273736_f64
                                    - (0.024938694901040309_f64 * applyconvR)));
                            tempSampleR += (self.bR[23]
                                * (0.14346348482123716_f64
                                    + (0.11284054747963246_f64 * applyconvR)));
                            tempSampleR += (self.bR[24]
                                * (0.0083436486291602798_f64
                                    + (0.24284684053733926_f64 * applyconvR)));
                            tempSampleR -= (self.bR[25]
                                * (0.11559740296078347_f64
                                    - (0.32623054435304538_f64 * applyconvR)));
                            tempSampleR -= (self.bR[26]
                                * (0.1806760456128306_f64
                                    - (0.32311481551122478_f64 * applyconvR)));
                            tempSampleR -= (self.bR[27]
                                * (0.22927997789035612_f64
                                    - (0.26991539052832925_f64 * applyconvR)));
                            tempSampleR -= (self.bR[28]
                                * (0.28487666578669446_f64
                                    - (0.22437227250279349_f64 * applyconvR)));
                            tempSampleR -= (self.bR[29]
                                * (0.31992973037153838_f64
                                    - (0.15289876100963865_f64 * applyconvR)));
                            tempSampleR -= (self.bR[30]
                                * (0.35174606303520733_f64
                                    - (0.056562930230866282_f64 * applyconvR)));
                            tempSampleR -= (self.bR[31]
                                * (0.36894898011375254_f64
                                    + (0.043339254214635581_f64 * applyconvR)));
                            tempSampleR -= (self.bR[32]
                                * (0.32567576055307507_f64
                                    + (0.14594589410921388_f64 * applyconvR)));
                            tempSampleR -= (self.bR[33]
                                * (0.27440135050585784_f64
                                    + (0.15529667398122521_f64 * applyconvR)));
                            tempSampleR -= (self.bR[34]
                                * (0.21998973785078091_f64
                                    + (0.050835537371571038_f64 * applyconvR)));
                            tempSampleR -= (self.bR[35]
                                * (0.10323624876862457_f64
                                    - (0.046518295941999632_f64 * applyconvR)));
                            tempSampleR += (self.bR[36]
                                * (0.020916036878510739_f64
                                    + (0.12000046818439322_f64 * applyconvR)));
                            tempSampleR += (self.bR[37]
                                * (0.11344930914138468_f64
                                    + (0.17697142512225839_f64 * applyconvR)));
                            tempSampleR += (self.bR[38]
                                * (0.22766779627643968_f64
                                    + (0.13645102964003858_f64 * applyconvR)));
                            tempSampleR += (self.bR[39]
                                * (0.38378309953638229_f64
                                    - (0.01997653307333791_f64 * applyconvR)));
                            tempSampleR += (self.bR[40]
                                * (0.52789400804568076_f64
                                    - (0.21409137428422448_f64 * applyconvR)));
                            tempSampleR += (self.bR[41]
                                * (0.5544463029693828_f64
                                    - (0.32331980931576626_f64 * applyconvR)));
                            tempSampleR += (self.bR[42]
                                * (0.42333237669264601_f64
                                    - (0.2685584746304428_f64 * applyconvR)));
                            tempSampleR += (self.bR[43]
                                * (0.21942831522035078_f64
                                    - (0.12051365248820624_f64 * applyconvR)));
                            tempSampleR -= (self.bR[44]
                                * (0.0058416942783063299_f64
                                    - (0.037069701712803292_f64 * applyconvR)));
                            tempSampleR -= (self.bR[45]
                                * (0.24279799124660351_f64
                                    - (0.17296440491477982_f64 * applyconvR)));
                            tempSampleR -= (self.bR[46]
                                * (0.40173760787507085_f64
                                    - (0.21717989835163351_f64 * applyconvR)));
                            tempSampleR -= (self.bR[47]
                                * (0.43930035724188155_f64
                                    - (0.16425928481378199_f64 * applyconvR)));
                            tempSampleR -= (self.bR[48]
                                * (0.41067765934041811_f64
                                    - (0.10390115786636855_f64 * applyconvR)));
                            tempSampleR -= (self.bR[49]
                                * (0.34409235547165967_f64
                                    - (0.072681593774119202_f64 * applyconvR)));
                            tempSampleR -= (self.bR[50]
                                * (0.26542883122568151_f64
                                    - (0.054834574973657853_f64 * applyconvR)));
                            tempSampleR -= (self.bR[51]
                                * (0.220247547761388_f64
                                    - (0.064848979500875981_f64 * applyconvR)));
                            tempSampleR -= (self.bR[52]
                                * (0.20394367993632415_f64
                                    - (0.087463097319521801_f64 * applyconvR)));
                            tempSampleR -= (self.bR[53]
                                * (0.17565242431124092_f64
                                    - (0.076113095380787602_f64 * applyconvR)));
                            tempSampleR -= (self.bR[54]
                                * (0.10116623231246825_f64
                                    - (0.0064281870629511201_f64 * applyconvR)));
                            tempSampleR -= (self.bR[55]
                                * (0.0078264827205363208_f64
                                    + (0.080041412676850041_f64 * applyconvR)));
                            tempSampleR += (self.bR[56]
                                * (0.050590460067473232_f64
                                    - (0.1243667638754849_f64 * applyconvR)));
                            tempSampleR += (self.bR[57]
                                * (0.062415315532544667_f64
                                    - (0.11530779547021434_f64 * applyconvR)));
                            tempSampleR += (self.bR[58]
                                * (0.049526945871018357_f64
                                    - (0.08340945324333944_f64 * applyconvR)));
                            tempSampleR += (self.bR[59]
                                * (0.0084387329440168707_f64
                                    - (0.032796590525629027_f64 * applyconvR)));
                            tempSampleR -= (self.bR[60]
                                * (0.05161338949440241_f64
                                    - (0.034281811491637983_f64 * applyconvR)));
                            tempSampleR -= (self.bR[61]
                                * (0.081655201469020125_f64
                                    - (0.081967460922831095_f64 * applyconvR)));
                            tempSampleR -= (self.bR[62]
                                * (0.066395328499353201_f64
                                    - (0.097974627818963294_f64 * applyconvR)));
                            tempSampleR -= (self.bR[63]
                                * (0.029534309106616211_f64
                                    - (0.091756129385157634_f64 * applyconvR)));
                            tempSampleR += (self.bR[64]
                                * (0.0074105854744293802_f64
                                    + (0.054420910487319667_f64 * applyconvR)));
                            tempSampleR += (self.bR[65]
                                * (0.018328661253917269_f64
                                    + (0.0030624369364368699_f64 * applyconvR)));
                            tempSampleR += (self.bR[66]
                                * (0.0052696423037357299_f64
                                    - (0.043641026611364098_f64 * applyconvR)));
                            tempSampleR -= (self.bR[67]
                                * (0.0030098437384819998_f64
                                    + (0.097427378412788798_f64 * applyconvR)));
                            tempSampleR -= (self.bR[68]
                                * (0.0041361676957669402_f64
                                    + (0.14380661694523073_f64 * applyconvR)));
                            tempSampleR -= (self.bR[69]
                                * (0.0058876903493141897_f64
                                    + (0.16012843578892538_f64 * applyconvR)));
                            tempSampleR -= (self.bR[70]
                                * (0.0068858823945058103_f64
                                    + (0.14074464279305798_f64 * applyconvR)));
                            tempSampleR -= (self.bR[71]
                                * (0.022773079929263151_f64
                                    + (0.079147521918013664_f64 * applyconvR)));
                            tempSampleR -= (self.bR[72]
                                * (0.046271660911808767_f64
                                    - (0.0019278726806720801_f64 * applyconvR)));
                            tempSampleR -= (self.bR[73]
                                * (0.055620458974557863_f64
                                    - (0.059328687276657473_f64 * applyconvR)));
                            tempSampleR -= (self.bR[74]
                                * (0.051342437849221649_f64
                                    - (0.082453347988680897_f64 * applyconvR)));
                            tempSampleR -= (self.bR[75]
                                * (0.047194094722399188_f64
                                    - (0.074986806292538247_f64 * applyconvR)));
                            tempSampleR -= (self.bR[76]
                                * (0.058897389142664153_f64
                                    - (0.061161270180436968_f64 * applyconvR)));
                            tempSampleR -= (self.bR[77]
                                * (0.09428363535111127_f64
                                    - (0.065358688678638338_f64 * applyconvR)));
                            tempSampleR -= (self.bR[78]
                                * (0.15181756953225126_f64
                                    - (0.08982979655234427_f64 * applyconvR)));
                            tempSampleR -= (self.bR[79]
                                * (0.2087896945603667_f64
                                    - (0.10761070891499538_f64 * applyconvR)));
                            tempSampleR -= (self.bR[80]
                                * (0.2264788558181379_f64
                                    - (0.084625425103491247_f64 * applyconvR)));
                            tempSampleR -= (self.bR[81]
                                * (0.19723482443646323_f64
                                    - (0.02665160920736287_f64 * applyconvR)));
                            tempSampleR -= (self.bR[82]
                                * (0.16441643451155163_f64
                                    + (0.02314691954338197_f64 * applyconvR)));
                            tempSampleR -= (self.bR[83]
                                * (0.15201914054931515_f64
                                    + (0.044249034938868392_f64 * applyconvR)));
                            tempSampleR -= (self.bR[84]
                                * (0.15454370641307855_f64
                                    + (0.042232037979130083_f64 * applyconvR)));
                            break 'sw1;
                        }
                        3 => {
                            tempSampleL += (self.bL[1]
                                * (1.3040658477616744_f64
                                    - (0.01410622186823351_f64 * applyconvL)));
                            tempSampleL += (self.bL[2]
                                * (1.0935097415437356_f64
                                    + (0.34478044709202327_f64 * applyconvL)));
                            tempSampleL += (self.bL[3]
                                * (0.52285510059938256_f64
                                    + (0.84225842837363574_f64 * applyconvL)));
                            tempSampleL -= (self.bL[4]
                                * (1.8126260714706999E-4_f64
                                    - (1.0244653798905812_f64 * applyconvL)));
                            tempSampleL -= (self.bL[5]
                                * (0.34943699771860115_f64
                                    - (0.84094709567790016_f64 * applyconvL)));
                            tempSampleL -= (self.bL[6]
                                * (0.53068048407937285_f64
                                    - (0.49231169327705593_f64 * applyconvL)));
                            tempSampleL -= (self.bL[7]
                                * (0.48631669406792399_f64
                                    - (0.089651117662236101_f64 * applyconvL)));
                            tempSampleL -= (self.bL[8]
                                * (0.2809920194701413_f64
                                    + (0.23921137841068607_f64 * applyconvL)));
                            tempSampleL -= (self.bL[9]
                                * (0.10333290012666248_f64
                                    + (0.35058962687321482_f64 * applyconvL)));
                            tempSampleL -= (self.bL[10]
                                * (0.066050321981662261_f64
                                    + (0.23447405567823365_f64 * applyconvL)));
                            tempSampleL -= (self.bL[11]
                                * (0.10485808661261729_f64
                                    + (0.050259854497635273_f64 * applyconvL)));
                            tempSampleL -= (self.bL[12]
                                * (0.13231190973014911_f64
                                    - (0.054846482402480128_f64 * applyconvL)));
                            tempSampleL -= (self.bL[13]
                                * (0.12926184767180304_f64
                                    - (0.04054223744746116_f64 * applyconvL)));
                            tempSampleL -= (self.bL[14]
                                * (0.1380269673983946_f64
                                    + (0.018767549065682371_f64 * applyconvL)));
                            tempSampleL -= (self.bL[15]
                                * (0.16548980700926913_f64
                                    + (0.067721307587711693_f64 * applyconvL)));
                            tempSampleL -= (self.bL[16]
                                * (0.14469310965751475_f64
                                    + (0.10590928840978781_f64 * applyconvL)));
                            tempSampleL -= (self.bL[17]
                                * (0.078384573960933096_f64
                                    + (0.13120101199677947_f64 * applyconvL)));
                            tempSampleL -= (self.bL[18]
                                * (0.051230316061873907_f64
                                    + (0.13883400806512292_f64 * applyconvL)));
                            tempSampleL -= (self.bL[19]
                                * (0.089061034819398504_f64
                                    + (0.078404612284023372_f64 * applyconvL)));
                            tempSampleL -= (self.bL[20]
                                * (0.13939265522625241_f64
                                    + (0.01194366471800457_f64 * applyconvL)));
                            tempSampleL -= (self.bL[21]
                                * (0.14957600717294034_f64
                                    + (0.076875985943619135_f64 * applyconvL)));
                            tempSampleL -= (self.bL[22]
                                * (0.1411270865404709_f64
                                    + (0.20118461131186977_f64 * applyconvL)));
                            tempSampleL -= (self.bL[23]
                                * (0.14961020766492997_f64
                                    + (0.30005716443826147_f64 * applyconvL)));
                            tempSampleL -= (self.bL[24]
                                * (0.1613038222465227_f64
                                    + (0.40459872030013055_f64 * applyconvL)));
                            tempSampleL -= (self.bL[25]
                                * (0.15679868471080052_f64
                                    + (0.47292767226083465_f64 * applyconvL)));
                            tempSampleL -= (self.bL[26]
                                * (0.16456530552807727_f64
                                    + (0.45182121471666481_f64 * applyconvL)));
                            tempSampleL -= (self.bL[27]
                                * (0.16852385701909278_f64
                                    + (0.38272684270752266_f64 * applyconvL)));
                            tempSampleL -= (self.bL[28]
                                * (0.1331756276096685_f64
                                    + (0.28829580273670768_f64 * applyconvL)));
                            tempSampleL -= (self.bL[29]
                                * (0.093961965321509522_f64
                                    + (0.18886898332071317_f64 * applyconvL)));
                            tempSampleL -= (self.bL[30]
                                * (0.10133496956734221_f64
                                    + (0.11158788414137354_f64 * applyconvL)));
                            tempSampleL -= (self.bL[31]
                                * (0.16097596389376778_f64
                                    + (0.026212991023745469_f64 * applyconvL)));
                            tempSampleL -= (self.bL[32]
                                * (0.21419006394821866_f64
                                    - (0.035856780788347968_f64 * applyconvL)));
                            tempSampleL -= (self.bL[33]
                                * (0.21273234570555244_f64
                                    - (0.025744698029245259_f64 * applyconvL)));
                            tempSampleL -= (self.bL[34]
                                * (0.1693494879870783_f64
                                    + (0.013543311843338349_f64 * applyconvL)));
                            tempSampleL -= (self.bL[35]
                                * (0.11970436472852493_f64
                                    + (0.042421838658834268_f64 * applyconvL)));
                            tempSampleL -= (self.bL[36]
                                * (0.093290236567477244_f64
                                    + (0.068908732923583974_f64 * applyconvL)));
                            tempSampleL -= (self.bL[37]
                                * (0.10255328436608116_f64
                                    + (0.11482972519137427_f64 * applyconvL)));
                            tempSampleL -= (self.bL[38]
                                * (0.13883223352796811_f64
                                    + (0.1801601443143884_f64 * applyconvL)));
                            tempSampleL -= (self.bL[39]
                                * (0.16532844286979087_f64
                                    + (0.24521957638633446_f64 * applyconvL)));
                            tempSampleL -= (self.bL[40]
                                * (0.16254607738965438_f64
                                    + (0.25669472097572482_f64 * applyconvL)));
                            tempSampleL -= (self.bL[41]
                                * (0.15353207135544752_f64
                                    + (0.15048064682912729_f64 * applyconvL)));
                            tempSampleL -= (self.bL[42]
                                * (0.13039046390746015_f64
                                    - (0.00200335414623601_f64 * applyconvL)));
                            tempSampleL -= (self.bL[43]
                                * (0.067072450321806268_f64
                                    - (0.064981255925787018_f64 * applyconvL)));
                            tempSampleL += (self.bL[44]
                                * (0.014273264418697879_f64
                                    + (0.019404513607836221_f64 * applyconvL)));
                            tempSampleL += (self.bL[45]
                                * (0.061512383065782238_f64
                                    - (0.073357559697633287_f64 * applyconvL)));
                            tempSampleL += (self.bL[46]
                                * (0.04685840498892526_f64
                                    - (0.14258849371688248_f64 * applyconvL)));
                            tempSampleL -= (self.bL[47]
                                * (0.00950136304466093_f64
                                    + (0.14379354707665129_f64 * applyconvL)));
                            tempSampleL -= (self.bL[48]
                                * (0.062457715754935569_f64
                                    + (0.076397185863461101_f64 * applyconvL)));
                            tempSampleL -= (self.bL[49]
                                * (0.071595931757777412_f64
                                    - (0.0059553656527691502_f64 * applyconvL)));
                            tempSampleL -= (self.bL[50]
                                * (0.031679293902450188_f64
                                    - (0.038567695263017933_f64 * applyconvL)));
                            tempSampleL += (self.bL[51]
                                * (0.018908985651107661_f64
                                    + (0.0076053942427114704_f64 * applyconvL)));
                            tempSampleL += (self.bL[52]
                                * (0.049261611378322398_f64
                                    - (0.064110144300533897_f64 * applyconvL)));
                            tempSampleL += (self.bL[53]
                                * (0.057688146234216829_f64
                                    - (0.15068618173358578_f64 * applyconvL)));
                            tempSampleL += (self.bL[54]
                                * (0.06144258297076708_f64
                                    - (0.21200636329120301_f64 * applyconvL)));
                            tempSampleL += (self.bL[55]
                                * (0.063483419601856134_f64
                                    - (0.19620269813094307_f64 * applyconvL)));
                            tempSampleL += (self.bL[56]
                                * (0.048777363503105887_f64
                                    - (0.11864999881200111_f64 * applyconvL)));
                            tempSampleL += (self.bL[57]
                                * (0.01010950997574472_f64
                                    - (0.026300706791137909_f64 * applyconvL)));
                            tempSampleL -= (self.bL[58]
                                * (0.029291788648011911_f64
                                    - (0.044392602022074817_f64 * applyconvL)));
                            tempSampleL -= (self.bL[59]
                                * (0.034845171263215617_f64
                                    - (0.045086353960347353_f64 * applyconvL)));
                            tempSampleL -= (self.bL[60]
                                * (0.0054717678043761002_f64
                                    - (0.0020563780694142601_f64 * applyconvL)));
                            tempSampleL += (self.bL[61]
                                * (0.022782968652839769_f64
                                    - (6.3732526427684997E-4_f64 * applyconvL)));
                            tempSampleL += (self.bL[62]
                                * (0.026889825913664771_f64
                                    + (0.053337389015862838_f64 * applyconvL)));
                            tempSampleL += (self.bL[63]
                                * (0.019420127549570551_f64
                                    + (0.10942832669749143_f64 * applyconvL)));
                            tempSampleL += (self.bL[64]
                                * (0.015725852587565651_f64
                                    + (0.11189204189054594_f64 * applyconvL)));
                            tempSampleL += (self.bL[65]
                                * (0.014905507150160339_f64
                                    + (0.044498228189253433_f64 * applyconvL)));
                            tempSampleL += (self.bL[66]
                                * (0.017156832263767269_f64
                                    - (0.069446480509338993_f64 * applyconvL)));
                            tempSampleL += (self.bL[67]
                                * (0.028226598780113181_f64
                                    - (0.1784365216013282_f64 * applyconvL)));
                            tempSampleL += (self.bL[68]
                                * (0.037583076104561443_f64
                                    - (0.21986013433664692_f64 * applyconvL)));
                            tempSampleL += (self.bL[69]
                                * (0.032750080216084332_f64
                                    - (0.1586987867611217_f64 * applyconvL)));
                            tempSampleL += (self.bL[70]
                                * (0.018557497867523538_f64
                                    - (0.023372249957181051_f64 * applyconvL)));
                            tempSampleL += (self.bL[71]
                                * (0.00217095395782931_f64
                                    + (0.10971764224593601_f64 * applyconvL)));
                            tempSampleL -= (self.bL[72]
                                * (0.01851381451105007_f64
                                    - (0.17214910008793413_f64 * applyconvL)));
                            tempSampleL -= (self.bL[73]
                                * (0.047225749363454188_f64
                                    - (0.14341588977845254_f64 * applyconvL)));
                            tempSampleL -= (self.bL[74]
                                * (0.071515405144820063_f64
                                    - (0.046846957248143209_f64 * applyconvL)));
                            tempSampleL -= (self.bL[75]
                                * (0.068271954849950925_f64
                                    + (0.070222071218613971_f64 * applyconvL)));
                            tempSampleL -= (self.bL[76]
                                * (0.032902272404642267_f64
                                    + (0.16328400808152735_f64 * applyconvL)));
                            tempSampleL += (self.bL[77]
                                * (0.01043861198275382_f64
                                    - (0.20184486126076279_f64 * applyconvL)));
                            tempSampleL += (self.bL[78]
                                * (0.032365635594764769_f64
                                    - (0.1712582130638092_f64 * applyconvL)));
                            tempSampleL += (self.bL[79]
                                * (0.020401215299327018_f64
                                    - (0.09103660189829657_f64 * applyconvL)));
                            tempSampleL -= (self.bL[80]
                                * (0.0050964951331810204_f64
                                    + (0.011703609915474891_f64 * applyconvL)));
                            tempSampleL -= (self.bL[81]
                                * (0.01388353426600228_f64
                                    - (0.035889555384517713_f64 * applyconvL)));
                            tempSampleL -= (self.bL[82]
                                * (0.0052367171503384198_f64
                                    - (0.07068798057534148_f64 * applyconvL)));
                            tempSampleL += (self.bL[83]
                                * (0.0066585248772113702_f64
                                    + (0.11666210640054926_f64 * applyconvL)));
                            tempSampleL += (self.bL[84]
                                * (0.0159354083293929_f64
                                    + (0.15844892856402149_f64 * applyconvL)));
                            tempSampleL += (self.bL[85]
                                * (0.020805092018367961_f64
                                    + (0.1718627442006585_f64 * applyconvL)));
                            tempSampleR += (self.bR[1]
                                * (1.3040658477616744_f64
                                    - (0.01410622186823351_f64 * applyconvR)));
                            tempSampleR += (self.bR[2]
                                * (1.0935097415437356_f64
                                    + (0.34478044709202327_f64 * applyconvR)));
                            tempSampleR += (self.bR[3]
                                * (0.52285510059938256_f64
                                    + (0.84225842837363574_f64 * applyconvR)));
                            tempSampleR -= (self.bR[4]
                                * (1.8126260714706999E-4_f64
                                    - (1.0244653798905812_f64 * applyconvR)));
                            tempSampleR -= (self.bR[5]
                                * (0.34943699771860115_f64
                                    - (0.84094709567790016_f64 * applyconvR)));
                            tempSampleR -= (self.bR[6]
                                * (0.53068048407937285_f64
                                    - (0.49231169327705593_f64 * applyconvR)));
                            tempSampleR -= (self.bR[7]
                                * (0.48631669406792399_f64
                                    - (0.089651117662236101_f64 * applyconvR)));
                            tempSampleR -= (self.bR[8]
                                * (0.2809920194701413_f64
                                    + (0.23921137841068607_f64 * applyconvR)));
                            tempSampleR -= (self.bR[9]
                                * (0.10333290012666248_f64
                                    + (0.35058962687321482_f64 * applyconvR)));
                            tempSampleR -= (self.bR[10]
                                * (0.066050321981662261_f64
                                    + (0.23447405567823365_f64 * applyconvR)));
                            tempSampleR -= (self.bR[11]
                                * (0.10485808661261729_f64
                                    + (0.050259854497635273_f64 * applyconvR)));
                            tempSampleR -= (self.bR[12]
                                * (0.13231190973014911_f64
                                    - (0.054846482402480128_f64 * applyconvR)));
                            tempSampleR -= (self.bR[13]
                                * (0.12926184767180304_f64
                                    - (0.04054223744746116_f64 * applyconvR)));
                            tempSampleR -= (self.bR[14]
                                * (0.1380269673983946_f64
                                    + (0.018767549065682371_f64 * applyconvR)));
                            tempSampleR -= (self.bR[15]
                                * (0.16548980700926913_f64
                                    + (0.067721307587711693_f64 * applyconvR)));
                            tempSampleR -= (self.bR[16]
                                * (0.14469310965751475_f64
                                    + (0.10590928840978781_f64 * applyconvR)));
                            tempSampleR -= (self.bR[17]
                                * (0.078384573960933096_f64
                                    + (0.13120101199677947_f64 * applyconvR)));
                            tempSampleR -= (self.bR[18]
                                * (0.051230316061873907_f64
                                    + (0.13883400806512292_f64 * applyconvR)));
                            tempSampleR -= (self.bR[19]
                                * (0.089061034819398504_f64
                                    + (0.078404612284023372_f64 * applyconvR)));
                            tempSampleR -= (self.bR[20]
                                * (0.13939265522625241_f64
                                    + (0.01194366471800457_f64 * applyconvR)));
                            tempSampleR -= (self.bR[21]
                                * (0.14957600717294034_f64
                                    + (0.076875985943619135_f64 * applyconvR)));
                            tempSampleR -= (self.bR[22]
                                * (0.1411270865404709_f64
                                    + (0.20118461131186977_f64 * applyconvR)));
                            tempSampleR -= (self.bR[23]
                                * (0.14961020766492997_f64
                                    + (0.30005716443826147_f64 * applyconvR)));
                            tempSampleR -= (self.bR[24]
                                * (0.1613038222465227_f64
                                    + (0.40459872030013055_f64 * applyconvR)));
                            tempSampleR -= (self.bR[25]
                                * (0.15679868471080052_f64
                                    + (0.47292767226083465_f64 * applyconvR)));
                            tempSampleR -= (self.bR[26]
                                * (0.16456530552807727_f64
                                    + (0.45182121471666481_f64 * applyconvR)));
                            tempSampleR -= (self.bR[27]
                                * (0.16852385701909278_f64
                                    + (0.38272684270752266_f64 * applyconvR)));
                            tempSampleR -= (self.bR[28]
                                * (0.1331756276096685_f64
                                    + (0.28829580273670768_f64 * applyconvR)));
                            tempSampleR -= (self.bR[29]
                                * (0.093961965321509522_f64
                                    + (0.18886898332071317_f64 * applyconvR)));
                            tempSampleR -= (self.bR[30]
                                * (0.10133496956734221_f64
                                    + (0.11158788414137354_f64 * applyconvR)));
                            tempSampleR -= (self.bR[31]
                                * (0.16097596389376778_f64
                                    + (0.026212991023745469_f64 * applyconvR)));
                            tempSampleR -= (self.bR[32]
                                * (0.21419006394821866_f64
                                    - (0.035856780788347968_f64 * applyconvR)));
                            tempSampleR -= (self.bR[33]
                                * (0.21273234570555244_f64
                                    - (0.025744698029245259_f64 * applyconvR)));
                            tempSampleR -= (self.bR[34]
                                * (0.1693494879870783_f64
                                    + (0.013543311843338349_f64 * applyconvR)));
                            tempSampleR -= (self.bR[35]
                                * (0.11970436472852493_f64
                                    + (0.042421838658834268_f64 * applyconvR)));
                            tempSampleR -= (self.bR[36]
                                * (0.093290236567477244_f64
                                    + (0.068908732923583974_f64 * applyconvR)));
                            tempSampleR -= (self.bR[37]
                                * (0.10255328436608116_f64
                                    + (0.11482972519137427_f64 * applyconvR)));
                            tempSampleR -= (self.bR[38]
                                * (0.13883223352796811_f64
                                    + (0.1801601443143884_f64 * applyconvR)));
                            tempSampleR -= (self.bR[39]
                                * (0.16532844286979087_f64
                                    + (0.24521957638633446_f64 * applyconvR)));
                            tempSampleR -= (self.bR[40]
                                * (0.16254607738965438_f64
                                    + (0.25669472097572482_f64 * applyconvR)));
                            tempSampleR -= (self.bR[41]
                                * (0.15353207135544752_f64
                                    + (0.15048064682912729_f64 * applyconvR)));
                            tempSampleR -= (self.bR[42]
                                * (0.13039046390746015_f64
                                    - (0.00200335414623601_f64 * applyconvR)));
                            tempSampleR -= (self.bR[43]
                                * (0.067072450321806268_f64
                                    - (0.064981255925787018_f64 * applyconvR)));
                            tempSampleR += (self.bR[44]
                                * (0.014273264418697879_f64
                                    + (0.019404513607836221_f64 * applyconvR)));
                            tempSampleR += (self.bR[45]
                                * (0.061512383065782238_f64
                                    - (0.073357559697633287_f64 * applyconvR)));
                            tempSampleR += (self.bR[46]
                                * (0.04685840498892526_f64
                                    - (0.14258849371688248_f64 * applyconvR)));
                            tempSampleR -= (self.bR[47]
                                * (0.00950136304466093_f64
                                    + (0.14379354707665129_f64 * applyconvR)));
                            tempSampleR -= (self.bR[48]
                                * (0.062457715754935569_f64
                                    + (0.076397185863461101_f64 * applyconvR)));
                            tempSampleR -= (self.bR[49]
                                * (0.071595931757777412_f64
                                    - (0.0059553656527691502_f64 * applyconvR)));
                            tempSampleR -= (self.bR[50]
                                * (0.031679293902450188_f64
                                    - (0.038567695263017933_f64 * applyconvR)));
                            tempSampleR += (self.bR[51]
                                * (0.018908985651107661_f64
                                    + (0.0076053942427114704_f64 * applyconvR)));
                            tempSampleR += (self.bR[52]
                                * (0.049261611378322398_f64
                                    - (0.064110144300533897_f64 * applyconvR)));
                            tempSampleR += (self.bR[53]
                                * (0.057688146234216829_f64
                                    - (0.15068618173358578_f64 * applyconvR)));
                            tempSampleR += (self.bR[54]
                                * (0.06144258297076708_f64
                                    - (0.21200636329120301_f64 * applyconvR)));
                            tempSampleR += (self.bR[55]
                                * (0.063483419601856134_f64
                                    - (0.19620269813094307_f64 * applyconvR)));
                            tempSampleR += (self.bR[56]
                                * (0.048777363503105887_f64
                                    - (0.11864999881200111_f64 * applyconvR)));
                            tempSampleR += (self.bR[57]
                                * (0.01010950997574472_f64
                                    - (0.026300706791137909_f64 * applyconvR)));
                            tempSampleR -= (self.bR[58]
                                * (0.029291788648011911_f64
                                    - (0.044392602022074817_f64 * applyconvR)));
                            tempSampleR -= (self.bR[59]
                                * (0.034845171263215617_f64
                                    - (0.045086353960347353_f64 * applyconvR)));
                            tempSampleR -= (self.bR[60]
                                * (0.0054717678043761002_f64
                                    - (0.0020563780694142601_f64 * applyconvR)));
                            tempSampleR += (self.bR[61]
                                * (0.022782968652839769_f64
                                    - (6.3732526427684997E-4_f64 * applyconvR)));
                            tempSampleR += (self.bR[62]
                                * (0.026889825913664771_f64
                                    + (0.053337389015862838_f64 * applyconvR)));
                            tempSampleR += (self.bR[63]
                                * (0.019420127549570551_f64
                                    + (0.10942832669749143_f64 * applyconvR)));
                            tempSampleR += (self.bR[64]
                                * (0.015725852587565651_f64
                                    + (0.11189204189054594_f64 * applyconvR)));
                            tempSampleR += (self.bR[65]
                                * (0.014905507150160339_f64
                                    + (0.044498228189253433_f64 * applyconvR)));
                            tempSampleR += (self.bR[66]
                                * (0.017156832263767269_f64
                                    - (0.069446480509338993_f64 * applyconvR)));
                            tempSampleR += (self.bR[67]
                                * (0.028226598780113181_f64
                                    - (0.1784365216013282_f64 * applyconvR)));
                            tempSampleR += (self.bR[68]
                                * (0.037583076104561443_f64
                                    - (0.21986013433664692_f64 * applyconvR)));
                            tempSampleR += (self.bR[69]
                                * (0.032750080216084332_f64
                                    - (0.1586987867611217_f64 * applyconvR)));
                            tempSampleR += (self.bR[70]
                                * (0.018557497867523538_f64
                                    - (0.023372249957181051_f64 * applyconvR)));
                            tempSampleR += (self.bR[71]
                                * (0.00217095395782931_f64
                                    + (0.10971764224593601_f64 * applyconvR)));
                            tempSampleR -= (self.bR[72]
                                * (0.01851381451105007_f64
                                    - (0.17214910008793413_f64 * applyconvR)));
                            tempSampleR -= (self.bR[73]
                                * (0.047225749363454188_f64
                                    - (0.14341588977845254_f64 * applyconvR)));
                            tempSampleR -= (self.bR[74]
                                * (0.071515405144820063_f64
                                    - (0.046846957248143209_f64 * applyconvR)));
                            tempSampleR -= (self.bR[75]
                                * (0.068271954849950925_f64
                                    + (0.070222071218613971_f64 * applyconvR)));
                            tempSampleR -= (self.bR[76]
                                * (0.032902272404642267_f64
                                    + (0.16328400808152735_f64 * applyconvR)));
                            tempSampleR += (self.bR[77]
                                * (0.01043861198275382_f64
                                    - (0.20184486126076279_f64 * applyconvR)));
                            tempSampleR += (self.bR[78]
                                * (0.032365635594764769_f64
                                    - (0.1712582130638092_f64 * applyconvR)));
                            tempSampleR += (self.bR[79]
                                * (0.020401215299327018_f64
                                    - (0.09103660189829657_f64 * applyconvR)));
                            tempSampleR -= (self.bR[80]
                                * (0.0050964951331810204_f64
                                    + (0.011703609915474891_f64 * applyconvR)));
                            tempSampleR -= (self.bR[81]
                                * (0.01388353426600228_f64
                                    - (0.035889555384517713_f64 * applyconvR)));
                            tempSampleR -= (self.bR[82]
                                * (0.0052367171503384198_f64
                                    - (0.07068798057534148_f64 * applyconvR)));
                            tempSampleR += (self.bR[83]
                                * (0.0066585248772113702_f64
                                    + (0.11666210640054926_f64 * applyconvR)));
                            tempSampleR += (self.bR[84]
                                * (0.0159354083293929_f64
                                    + (0.15844892856402149_f64 * applyconvR)));
                            tempSampleR += (self.bR[85]
                                * (0.020805092018367961_f64
                                    + (0.1718627442006585_f64 * applyconvR)));
                            break 'sw1;
                        }
                        4 => {
                            tempSampleL += (self.bL[1]
                                * (1.3181968080140456_f64
                                    + (0.0036252170051829201_f64 * applyconvL)));
                            tempSampleL += (self.bL[2]
                                * (1.3773828412612792_f64
                                    + (0.14134596126256205_f64 * applyconvL)));
                            tempSampleL += (self.bL[3]
                                * (1.0995763722531162_f64
                                    + (0.33199581815501555_f64 * applyconvL)));
                            tempSampleL += (self.bL[4]
                                * (0.62025358899656258_f64
                                    + (0.37476042042088142_f64 * applyconvL)));
                            tempSampleL += (self.bL[5]
                                * (0.12926194402137478_f64
                                    + (0.24702655568406759_f64 * applyconvL)));
                            tempSampleL -= (self.bL[6]
                                * (0.28927985011367602_f64
                                    - (0.13289168298307708_f64 * applyconvL)));
                            tempSampleL -= (self.bL[7]
                                * (0.56518146339033448_f64
                                    - (0.11026641793526121_f64 * applyconvL)));
                            tempSampleL -= (self.bL[8]
                                * (0.59843200696815069_f64
                                    - (0.10139909232154271_f64 * applyconvL)));
                            tempSampleL -= (self.bL[9]
                                * (0.45219971861789204_f64
                                    - (0.13313355255903159_f64 * applyconvL)));
                            tempSampleL -= (self.bL[10]
                                * (0.32520490032331351_f64
                                    - (0.29009061730364216_f64 * applyconvL)));
                            tempSampleL -= (self.bL[11]
                                * (0.29773131872442909_f64
                                    - (0.45307495356996669_f64 * applyconvL)));
                            tempSampleL -= (self.bL[12]
                                * (0.31738895975218867_f64
                                    - (0.43198591958928922_f64 * applyconvL)));
                            tempSampleL -= (self.bL[13]
                                * (0.33336150604703757_f64
                                    - (0.24240412850274029_f64 * applyconvL)));
                            tempSampleL -= (self.bL[14]
                                * (0.32461638442042151_f64
                                    - (0.027792974923974641_f64 * applyconvL)));
                            tempSampleL -= (self.bL[15]
                                * (0.2781282947378777_f64
                                    + (0.15565718905032455_f64 * applyconvL)));
                            tempSampleL -= (self.bL[16]
                                * (0.19413454458668097_f64
                                    + (0.32087693535188599_f64 * applyconvL)));
                            tempSampleL -= (self.bL[17]
                                * (0.12378036344480114_f64
                                    + (0.37736575956794161_f64 * applyconvL)));
                            tempSampleL -= (self.bL[18]
                                * (0.12550494837257106_f64 + (0.255938111427223_f64 * applyconvL)));
                            tempSampleL -= (self.bL[19]
                                * (0.17725736033713696_f64
                                    + (0.077088964135936355_f64 * applyconvL)));
                            tempSampleL -= (self.bL[20]
                                * (0.2202369964770067_f64
                                    - (0.01600371273599124_f64 * applyconvL)));
                            tempSampleL -= (self.bL[21]
                                * (0.21987645486953747_f64
                                    + (0.0097333693835279806_f64 * applyconvL)));
                            tempSampleL -= (self.bL[22]
                                * (0.15014276479707978_f64
                                    + (0.11602269600138954_f64 * applyconvL)));
                            tempSampleL -= (self.bL[23]
                                * (0.051765202030735598_f64
                                    + (0.20383164255692698_f64 * applyconvL)));
                            tempSampleL -= (self.bL[24]
                                * (0.042766871652948672_f64
                                    + (0.17785002166834518_f64 * applyconvL)));
                            tempSampleL -= (self.bL[25]
                                * (0.15951546388137597_f64
                                    + (0.06748854885822464_f64 * applyconvL)));
                            tempSampleL -= (self.bL[26]
                                * (0.30211952144352616_f64
                                    - (0.03440494237025149_f64 * applyconvL)));
                            tempSampleL -= (self.bL[27]
                                * (0.36462803375134506_f64
                                    - (0.058742843622024088_f64 * applyconvL)));
                            tempSampleL -= (self.bL[28]
                                * (0.32283960219377539_f64
                                    + (0.011896231979583619_f64 * applyconvL)));
                            tempSampleL -= (self.bL[29]
                                * (0.1924517866335072_f64
                                    + (0.11088858383712991_f64 * applyconvL)));
                            tempSampleL += (self.bL[30]
                                * (0.0068158956334958996_f64
                                    - (0.1631425096345766_f64 * applyconvL)));
                            tempSampleL += (self.bL[31]
                                * (0.20927798345622584_f64
                                    - (0.16952981620487462_f64 * applyconvL)));
                            tempSampleL += (self.bL[32]
                                * (0.25638846543430976_f64
                                    - (0.11462562122281153_f64 * applyconvL)));
                            tempSampleL += (self.bL[33]
                                * (0.045844956738886049_f64
                                    + (0.046696712298041898_f64 * applyconvL)));
                            tempSampleL -= (self.bL[34]
                                * (0.25221561978187662_f64
                                    - (0.19250758741703761_f64 * applyconvL)));
                            tempSampleL -= (self.bL[35]
                                * (0.35662801992424953_f64
                                    - (0.12244680002787561_f64 * applyconvL)));
                            tempSampleL -= (self.bL[36]
                                * (0.21498114329314663_f64
                                    + (0.12152120956991189_f64 * applyconvL)));
                            tempSampleL += (self.bL[37]
                                * (0.0096860557167337598_f64
                                    - (0.30597812512858558_f64 * applyconvL)));
                            tempSampleL += (self.bL[38]
                                * (0.18029119870614621_f64
                                    - (0.31569386468576782_f64 * applyconvL)));
                            tempSampleL += (self.bL[39]
                                * (0.22744437185251629_f64
                                    - (0.18028438460422197_f64 * applyconvL)));
                            tempSampleL += (self.bL[40]
                                * (0.097256876389590782_f64
                                    + (0.054799185228304327_f64 * applyconvL)));
                            tempSampleL -= (self.bL[41]
                                * (0.17970389267353537_f64
                                    - (0.29222750363124067_f64 * applyconvL)));
                            tempSampleL -= (self.bL[42]
                                * (0.42371969704763018_f64
                                    - (0.34924957781842314_f64 * applyconvL)));
                            tempSampleL -= (self.bL[43]
                                * (0.43313266755788055_f64
                                    - (0.11503731970288061_f64 * applyconvL)));
                            tempSampleL -= (self.bL[44]
                                * (0.22178165627851801_f64
                                    + (0.25002925550036226_f64 * applyconvL)));
                            tempSampleL -= (self.bL[45]
                                * (0.0041019817685257597_f64
                                    + (0.43283281457037676_f64 * applyconvL)));
                            tempSampleL += (self.bL[46]
                                * (0.090724263448120318_f64
                                    - (0.35318250460706446_f64 * applyconvL)));
                            tempSampleL += (self.bL[47]
                                * (0.0840583918396514_f64
                                    - (0.16936391987143717_f64 * applyconvL)));
                            tempSampleL -= (self.bL[48]
                                * (0.011104197561143831_f64
                                    - (0.012471649913138771_f64 * applyconvL)));
                            tempSampleL -= (self.bL[49]
                                * (0.18593334646855278_f64
                                    - (0.14513260199423966_f64 * applyconvL)));
                            tempSampleL -= (self.bL[50]
                                * (0.33665010871497486_f64
                                    - (0.14456206192169668_f64 * applyconvL)));
                            tempSampleL -= (self.bL[51]
                                * (0.3264496849143938_f64
                                    + (0.01594380759082303_f64 * applyconvL)));
                            tempSampleL -= (self.bL[52]
                                * (0.14855437679485431_f64
                                    + (0.23555511219002742_f64 * applyconvL)));
                            tempSampleL += (self.bL[53]
                                * (0.051130192508206218_f64
                                    - (0.35556617126595202_f64 * applyconvL)));
                            tempSampleL += (self.bL[54]
                                * (0.12915754942362243_f64 - (0.285716718257503_f64 * applyconvL)));
                            tempSampleL += (self.bL[55]
                                * (0.074068658460693063_f64
                                    - (0.10543886479975995_f64 * applyconvL)));
                            tempSampleL -= (self.bL[56]
                                * (0.036695738141939799_f64
                                    - (0.031942676575820783_f64 * applyconvL)));
                            tempSampleL -= (self.bL[57]
                                * (0.13429103278009327_f64
                                    - (0.061457964867860509_f64 * applyconvL)));
                            tempSampleL -= (self.bL[58]
                                * (0.17884021749974641_f64
                                    - (0.00156626902982124_f64 * applyconvL)));
                            tempSampleL -= (self.bL[59]
                                * (0.16138212225178239_f64
                                    + (0.094020708368371342_f64 * applyconvL)));
                            tempSampleL -= (self.bL[60]
                                * (0.10867028245257521_f64
                                    + (0.15407963447815898_f64 * applyconvL)));
                            tempSampleL -= (self.bL[61]
                                * (0.063124163892134641_f64
                                    + (0.11241095544179526_f64 * applyconvL)));
                            tempSampleL -= (self.bL[62]
                                * (0.058263765740819942_f64
                                    - (0.036352535457019858_f64 * applyconvL)));
                            tempSampleL -= (self.bL[63]
                                * (0.079916311482582367_f64
                                    - (0.18041947557579863_f64 * applyconvL)));
                            tempSampleL -= (self.bL[64]
                                * (0.077773975325064997_f64
                                    - (0.20817156738202205_f64 * applyconvL)));
                            tempSampleL -= (self.bL[65]
                                * (0.038125287343942708_f64
                                    - (0.13679963125162486_f64 * applyconvL)));
                            tempSampleL += (self.bL[66]
                                * (0.0020490032394395101_f64
                                    + (0.040090007301010457_f64 * applyconvL)));
                            tempSampleL += (self.bL[67]
                                * (0.01779599498119764_f64
                                    - (0.042186375779423538_f64 * applyconvL)));
                            tempSampleL += (self.bL[68]
                                * (0.0095030194931911299_f64
                                    - (0.079089113050442375_f64 * applyconvL)));
                            tempSampleL -= (self.bL[69]
                                * (0.042836007148148912_f64
                                    + (0.027162623340979849_f64 * applyconvL)));
                            tempSampleL -= (self.bL[70]
                                * (0.14478320837041933_f64
                                    - (0.088235152776288322_f64 * applyconvL)));
                            tempSampleL -= (self.bL[71]
                                * (0.23250267035795688_f64
                                    - (0.15334197814956568_f64 * applyconvL)));
                            tempSampleL -= (self.bL[72]
                                * (0.22369031446225857_f64
                                    - (0.085509899807995032_f64 * applyconvL)));
                            tempSampleL -= (self.bL[73]
                                * (0.11142757883989868_f64
                                    + (0.083214829282596603_f64 * applyconvL)));
                            tempSampleL += (self.bL[74]
                                * (0.027523186317133071_f64
                                    - (0.25252906099212968_f64 * applyconvL)));
                            tempSampleL += (self.bL[75]
                                * (0.1194002841472749_f64
                                    - (0.34358127205009553_f64 * applyconvL)));
                            tempSampleL += (self.bL[76]
                                * (0.12702057126698307_f64
                                    - (0.31808560130583663_f64 * applyconvL)));
                            tempSampleL += (self.bL[77]
                                * (0.036390677770253559_f64
                                    - (0.17970282734717846_f64 * applyconvL)));
                            tempSampleL -= (self.bL[78]
                                * (0.11389848143835518_f64
                                    + (0.0047061671133197102_f64 * applyconvL)));
                            tempSampleL -= (self.bL[79]
                                * (0.2302407297937431_f64
                                    - (0.097722454688840582_f64 * applyconvL)));
                            tempSampleL -= (self.bL[80]
                                * (0.24389015061112601_f64
                                    - (0.096009598856157979_f64 * applyconvL)));
                            tempSampleL -= (self.bL[81]
                                * (0.16680269075295703_f64
                                    - (0.051949789636628982_f64 * applyconvL)));
                            tempSampleL -= (self.bL[82]
                                * (0.051080414950777253_f64
                                    - (0.01796071525570735_f64 * applyconvL)));
                            tempSampleL += (self.bL[83]
                                * (0.064898353538595549_f64
                                    - (0.0080801377033112593_f64 * applyconvL)));
                            tempSampleL += (self.bL[84]
                                * (0.15481511440233464_f64
                                    - (0.02674063848284838_f64 * applyconvL)));
                            tempSampleL += (self.bL[85]
                                * (0.18620867857907253_f64
                                    - (0.017864236994652141_f64 * applyconvL)));
                            tempSampleL += (self.bL[86]
                                * (0.13879832139055756_f64
                                    + (0.01584446839973597_f64 * applyconvL)));
                            tempSampleL += (self.bL[87]
                                * (0.048782351091206148_f64
                                    + (0.029628665160758159_f64 * applyconvL)));
                            tempSampleR += (self.bR[1]
                                * (1.3181968080140456_f64
                                    + (0.0036252170051829201_f64 * applyconvR)));
                            tempSampleR += (self.bR[2]
                                * (1.3773828412612792_f64
                                    + (0.14134596126256205_f64 * applyconvR)));
                            tempSampleR += (self.bR[3]
                                * (1.0995763722531162_f64
                                    + (0.33199581815501555_f64 * applyconvR)));
                            tempSampleR += (self.bR[4]
                                * (0.62025358899656258_f64
                                    + (0.37476042042088142_f64 * applyconvR)));
                            tempSampleR += (self.bR[5]
                                * (0.12926194402137478_f64
                                    + (0.24702655568406759_f64 * applyconvR)));
                            tempSampleR -= (self.bR[6]
                                * (0.28927985011367602_f64
                                    - (0.13289168298307708_f64 * applyconvR)));
                            tempSampleR -= (self.bR[7]
                                * (0.56518146339033448_f64
                                    - (0.11026641793526121_f64 * applyconvR)));
                            tempSampleR -= (self.bR[8]
                                * (0.59843200696815069_f64
                                    - (0.10139909232154271_f64 * applyconvR)));
                            tempSampleR -= (self.bR[9]
                                * (0.45219971861789204_f64
                                    - (0.13313355255903159_f64 * applyconvR)));
                            tempSampleR -= (self.bR[10]
                                * (0.32520490032331351_f64
                                    - (0.29009061730364216_f64 * applyconvR)));
                            tempSampleR -= (self.bR[11]
                                * (0.29773131872442909_f64
                                    - (0.45307495356996669_f64 * applyconvR)));
                            tempSampleR -= (self.bR[12]
                                * (0.31738895975218867_f64
                                    - (0.43198591958928922_f64 * applyconvR)));
                            tempSampleR -= (self.bR[13]
                                * (0.33336150604703757_f64
                                    - (0.24240412850274029_f64 * applyconvR)));
                            tempSampleR -= (self.bR[14]
                                * (0.32461638442042151_f64
                                    - (0.027792974923974641_f64 * applyconvR)));
                            tempSampleR -= (self.bR[15]
                                * (0.2781282947378777_f64
                                    + (0.15565718905032455_f64 * applyconvR)));
                            tempSampleR -= (self.bR[16]
                                * (0.19413454458668097_f64
                                    + (0.32087693535188599_f64 * applyconvR)));
                            tempSampleR -= (self.bR[17]
                                * (0.12378036344480114_f64
                                    + (0.37736575956794161_f64 * applyconvR)));
                            tempSampleR -= (self.bR[18]
                                * (0.12550494837257106_f64 + (0.255938111427223_f64 * applyconvR)));
                            tempSampleR -= (self.bR[19]
                                * (0.17725736033713696_f64
                                    + (0.077088964135936355_f64 * applyconvR)));
                            tempSampleR -= (self.bR[20]
                                * (0.2202369964770067_f64
                                    - (0.01600371273599124_f64 * applyconvR)));
                            tempSampleR -= (self.bR[21]
                                * (0.21987645486953747_f64
                                    + (0.0097333693835279806_f64 * applyconvR)));
                            tempSampleR -= (self.bR[22]
                                * (0.15014276479707978_f64
                                    + (0.11602269600138954_f64 * applyconvR)));
                            tempSampleR -= (self.bR[23]
                                * (0.051765202030735598_f64
                                    + (0.20383164255692698_f64 * applyconvR)));
                            tempSampleR -= (self.bR[24]
                                * (0.042766871652948672_f64
                                    + (0.17785002166834518_f64 * applyconvR)));
                            tempSampleR -= (self.bR[25]
                                * (0.15951546388137597_f64
                                    + (0.06748854885822464_f64 * applyconvR)));
                            tempSampleR -= (self.bR[26]
                                * (0.30211952144352616_f64
                                    - (0.03440494237025149_f64 * applyconvR)));
                            tempSampleR -= (self.bR[27]
                                * (0.36462803375134506_f64
                                    - (0.058742843622024088_f64 * applyconvR)));
                            tempSampleR -= (self.bR[28]
                                * (0.32283960219377539_f64
                                    + (0.011896231979583619_f64 * applyconvR)));
                            tempSampleR -= (self.bR[29]
                                * (0.1924517866335072_f64
                                    + (0.11088858383712991_f64 * applyconvR)));
                            tempSampleR += (self.bR[30]
                                * (0.0068158956334958996_f64
                                    - (0.1631425096345766_f64 * applyconvR)));
                            tempSampleR += (self.bR[31]
                                * (0.20927798345622584_f64
                                    - (0.16952981620487462_f64 * applyconvR)));
                            tempSampleR += (self.bR[32]
                                * (0.25638846543430976_f64
                                    - (0.11462562122281153_f64 * applyconvR)));
                            tempSampleR += (self.bR[33]
                                * (0.045844956738886049_f64
                                    + (0.046696712298041898_f64 * applyconvR)));
                            tempSampleR -= (self.bR[34]
                                * (0.25221561978187662_f64
                                    - (0.19250758741703761_f64 * applyconvR)));
                            tempSampleR -= (self.bR[35]
                                * (0.35662801992424953_f64
                                    - (0.12244680002787561_f64 * applyconvR)));
                            tempSampleR -= (self.bR[36]
                                * (0.21498114329314663_f64
                                    + (0.12152120956991189_f64 * applyconvR)));
                            tempSampleR += (self.bR[37]
                                * (0.0096860557167337598_f64
                                    - (0.30597812512858558_f64 * applyconvR)));
                            tempSampleR += (self.bR[38]
                                * (0.18029119870614621_f64
                                    - (0.31569386468576782_f64 * applyconvR)));
                            tempSampleR += (self.bR[39]
                                * (0.22744437185251629_f64
                                    - (0.18028438460422197_f64 * applyconvR)));
                            tempSampleR += (self.bR[40]
                                * (0.097256876389590782_f64
                                    + (0.054799185228304327_f64 * applyconvR)));
                            tempSampleR -= (self.bR[41]
                                * (0.17970389267353537_f64
                                    - (0.29222750363124067_f64 * applyconvR)));
                            tempSampleR -= (self.bR[42]
                                * (0.42371969704763018_f64
                                    - (0.34924957781842314_f64 * applyconvR)));
                            tempSampleR -= (self.bR[43]
                                * (0.43313266755788055_f64
                                    - (0.11503731970288061_f64 * applyconvR)));
                            tempSampleR -= (self.bR[44]
                                * (0.22178165627851801_f64
                                    + (0.25002925550036226_f64 * applyconvR)));
                            tempSampleR -= (self.bR[45]
                                * (0.0041019817685257597_f64
                                    + (0.43283281457037676_f64 * applyconvR)));
                            tempSampleR += (self.bR[46]
                                * (0.090724263448120318_f64
                                    - (0.35318250460706446_f64 * applyconvR)));
                            tempSampleR += (self.bR[47]
                                * (0.0840583918396514_f64
                                    - (0.16936391987143717_f64 * applyconvR)));
                            tempSampleR -= (self.bR[48]
                                * (0.011104197561143831_f64
                                    - (0.012471649913138771_f64 * applyconvR)));
                            tempSampleR -= (self.bR[49]
                                * (0.18593334646855278_f64
                                    - (0.14513260199423966_f64 * applyconvR)));
                            tempSampleR -= (self.bR[50]
                                * (0.33665010871497486_f64
                                    - (0.14456206192169668_f64 * applyconvR)));
                            tempSampleR -= (self.bR[51]
                                * (0.3264496849143938_f64
                                    + (0.01594380759082303_f64 * applyconvR)));
                            tempSampleR -= (self.bR[52]
                                * (0.14855437679485431_f64
                                    + (0.23555511219002742_f64 * applyconvR)));
                            tempSampleR += (self.bR[53]
                                * (0.051130192508206218_f64
                                    - (0.35556617126595202_f64 * applyconvR)));
                            tempSampleR += (self.bR[54]
                                * (0.12915754942362243_f64 - (0.285716718257503_f64 * applyconvR)));
                            tempSampleR += (self.bR[55]
                                * (0.074068658460693063_f64
                                    - (0.10543886479975995_f64 * applyconvR)));
                            tempSampleR -= (self.bR[56]
                                * (0.036695738141939799_f64
                                    - (0.031942676575820783_f64 * applyconvR)));
                            tempSampleR -= (self.bR[57]
                                * (0.13429103278009327_f64
                                    - (0.061457964867860509_f64 * applyconvR)));
                            tempSampleR -= (self.bR[58]
                                * (0.17884021749974641_f64
                                    - (0.00156626902982124_f64 * applyconvR)));
                            tempSampleR -= (self.bR[59]
                                * (0.16138212225178239_f64
                                    + (0.094020708368371342_f64 * applyconvR)));
                            tempSampleR -= (self.bR[60]
                                * (0.10867028245257521_f64
                                    + (0.15407963447815898_f64 * applyconvR)));
                            tempSampleR -= (self.bR[61]
                                * (0.063124163892134641_f64
                                    + (0.11241095544179526_f64 * applyconvR)));
                            tempSampleR -= (self.bR[62]
                                * (0.058263765740819942_f64
                                    - (0.036352535457019858_f64 * applyconvR)));
                            tempSampleR -= (self.bR[63]
                                * (0.079916311482582367_f64
                                    - (0.18041947557579863_f64 * applyconvR)));
                            tempSampleR -= (self.bR[64]
                                * (0.077773975325064997_f64
                                    - (0.20817156738202205_f64 * applyconvR)));
                            tempSampleR -= (self.bR[65]
                                * (0.038125287343942708_f64
                                    - (0.13679963125162486_f64 * applyconvR)));
                            tempSampleR += (self.bR[66]
                                * (0.0020490032394395101_f64
                                    + (0.040090007301010457_f64 * applyconvR)));
                            tempSampleR += (self.bR[67]
                                * (0.01779599498119764_f64
                                    - (0.042186375779423538_f64 * applyconvR)));
                            tempSampleR += (self.bR[68]
                                * (0.0095030194931911299_f64
                                    - (0.079089113050442375_f64 * applyconvR)));
                            tempSampleR -= (self.bR[69]
                                * (0.042836007148148912_f64
                                    + (0.027162623340979849_f64 * applyconvR)));
                            tempSampleR -= (self.bR[70]
                                * (0.14478320837041933_f64
                                    - (0.088235152776288322_f64 * applyconvR)));
                            tempSampleR -= (self.bR[71]
                                * (0.23250267035795688_f64
                                    - (0.15334197814956568_f64 * applyconvR)));
                            tempSampleR -= (self.bR[72]
                                * (0.22369031446225857_f64
                                    - (0.085509899807995032_f64 * applyconvR)));
                            tempSampleR -= (self.bR[73]
                                * (0.11142757883989868_f64
                                    + (0.083214829282596603_f64 * applyconvR)));
                            tempSampleR += (self.bR[74]
                                * (0.027523186317133071_f64
                                    - (0.25252906099212968_f64 * applyconvR)));
                            tempSampleR += (self.bR[75]
                                * (0.1194002841472749_f64
                                    - (0.34358127205009553_f64 * applyconvR)));
                            tempSampleR += (self.bR[76]
                                * (0.12702057126698307_f64
                                    - (0.31808560130583663_f64 * applyconvR)));
                            tempSampleR += (self.bR[77]
                                * (0.036390677770253559_f64
                                    - (0.17970282734717846_f64 * applyconvR)));
                            tempSampleR -= (self.bR[78]
                                * (0.11389848143835518_f64
                                    + (0.0047061671133197102_f64 * applyconvR)));
                            tempSampleR -= (self.bR[79]
                                * (0.2302407297937431_f64
                                    - (0.097722454688840582_f64 * applyconvR)));
                            tempSampleR -= (self.bR[80]
                                * (0.24389015061112601_f64
                                    - (0.096009598856157979_f64 * applyconvR)));
                            tempSampleR -= (self.bR[81]
                                * (0.16680269075295703_f64
                                    - (0.051949789636628982_f64 * applyconvR)));
                            tempSampleR -= (self.bR[82]
                                * (0.051080414950777253_f64
                                    - (0.01796071525570735_f64 * applyconvR)));
                            tempSampleR += (self.bR[83]
                                * (0.064898353538595549_f64
                                    - (0.0080801377033112593_f64 * applyconvR)));
                            tempSampleR += (self.bR[84]
                                * (0.15481511440233464_f64
                                    - (0.02674063848284838_f64 * applyconvR)));
                            tempSampleR += (self.bR[85]
                                * (0.18620867857907253_f64
                                    - (0.017864236994652141_f64 * applyconvR)));
                            tempSampleR += (self.bR[86]
                                * (0.13879832139055756_f64
                                    + (0.01584446839973597_f64 * applyconvR)));
                            tempSampleR += (self.bR[87]
                                * (0.048782351091206148_f64
                                    + (0.029628665160758159_f64 * applyconvR)));
                            break 'sw1;
                        }
                        5 => {
                            tempSampleL += (self.bL[1]
                                * (1.4213307061985523_f64 - (0.182709038131045_f64 * applyconvL)));
                            tempSampleL += (self.bL[2]
                                * (1.4720968617187382_f64
                                    - (0.27954009590498585_f64 * applyconvL)));
                            tempSampleL += (self.bL[3]
                                * (1.3464801133126529_f64 - (0.4717834355630196_f64 * applyconvL)));
                            tempSampleL += (self.bL[4]
                                * (0.8213380403612458_f64
                                    - (0.41060189990353935_f64 * applyconvL)));
                            tempSampleL += (self.bL[5]
                                * (0.21628057120466901_f64
                                    - (0.26062442734317454_f64 * applyconvL)));
                            tempSampleL -= (self.bL[6]
                                * (0.30306716082877883_f64
                                    + (0.10067648425439185_f64 * applyconvL)));
                            tempSampleL -= (self.bL[7]
                                * (0.69484313178531876_f64
                                    - (0.096555748417022857_f64 * applyconvL)));
                            tempSampleL -= (self.bL[8]
                                * (0.88320822356980833_f64
                                    - (0.26501644327144314_f64 * applyconvL)));
                            tempSampleL -= (self.bL[9]
                                * (0.81326147029423723_f64
                                    - (0.31115926837054075_f64 * applyconvL)));
                            tempSampleL -= (self.bL[10]
                                * (0.56728759049069222_f64
                                    - (0.23304233545561287_f64 * applyconvL)));
                            tempSampleL -= (self.bL[11]
                                * (0.33340326645198737_f64
                                    - (0.1236136138824018_f64 * applyconvL)));
                            tempSampleL -= (self.bL[12]
                                * (0.20280263733605616_f64
                                    - (0.035319609625001053_f64 * applyconvL)));
                            tempSampleL -= (self.bL[13]
                                * (0.15864533788751345_f64
                                    + (0.0035516082531786802_f64 * applyconvL)));
                            tempSampleL -= (self.bL[14]
                                * (0.12544767480555119_f64
                                    + (0.019790104231764999_f64 * applyconvL)));
                            tempSampleL -= (self.bL[15]
                                * (0.066667889026589169_f64
                                    + (0.0018883073990337801_f64 * applyconvL)));
                            tempSampleL += (self.bL[16]
                                * (0.029777933550810719_f64
                                    + (0.02304216615605394_f64 * applyconvL)));
                            tempSampleL += (self.bL[17]
                                * (0.12821526330916558_f64
                                    + (0.026362383767778001_f64 * applyconvL)));
                            tempSampleL += (self.bL[18]
                                * (0.19933812710210136_f64
                                    - (0.029326572347097211_f64 * applyconvL)));
                            tempSampleL += (self.bL[19]
                                * (0.18346460191225772_f64
                                    - (0.12859581955080629_f64 * applyconvL)));
                            tempSampleL -= (self.bL[20]
                                * (8.8697526755384997E-4_f64
                                    + (0.15855257539277415_f64 * applyconvL)));
                            tempSampleL -= (self.bL[21]
                                * (0.28904286712096761_f64
                                    + (0.062262867869826162_f64 * applyconvL)));
                            tempSampleL -= (self.bL[22]
                                * (0.49133546282552537_f64
                                    - (0.065128515818135335_f64 * applyconvL)));
                            tempSampleL -= (self.bL[23]
                                * (0.52908013030763046_f64
                                    - (0.13606992188523465_f64 * applyconvL)));
                            tempSampleL -= (self.bL[24]
                                * (0.45897241332311706_f64
                                    - (0.15527194946346906_f64 * applyconvL)));
                            tempSampleL -= (self.bL[25]
                                * (0.35535938629924352_f64
                                    - (0.13634771941703441_f64 * applyconvL)));
                            tempSampleL -= (self.bL[26]
                                * (0.26185269405237693_f64
                                    - (0.087366514827715458_f64 * applyconvL)));
                            tempSampleL -= (self.bL[27]
                                * (0.19997351944186473_f64
                                    - (0.017145650296563061_f64 * applyconvL)));
                            tempSampleL -= (self.bL[28]
                                * (0.18894054145105646_f64
                                    + (0.045576127057400502_f64 * applyconvL)));
                            tempSampleL -= (self.bL[29]
                                * (0.24043993691153928_f64
                                    + (0.052675003870810672_f64 * applyconvL)));
                            tempSampleL -= (self.bL[30]
                                * (0.29191852873822671_f64
                                    + (0.01922151122971644_f64 * applyconvL)));
                            tempSampleL -= (self.bL[31]
                                * (0.29399783430587761_f64
                                    - (0.022389528561065849_f64 * applyconvL)));
                            tempSampleL -= (self.bL[32]
                                * (0.26662219155294159_f64
                                    - (0.077608194634163352_f64 * applyconvL)));
                            tempSampleL -= (self.bL[33]
                                * (0.20881206667122221_f64
                                    - (0.1193001735447964_f64 * applyconvL)));
                            tempSampleL -= (self.bL[34]
                                * (0.12916658879944876_f64
                                    - (0.11798638949823513_f64 * applyconvL)));
                            tempSampleL -= (self.bL[35]
                                * (0.076788151660120124_f64
                                    - (0.068268647345986838_f64 * applyconvL)));
                            tempSampleL -= (self.bL[36]
                                * (0.085685054845293485_f64
                                    - (0.0051045974110479203_f64 * applyconvL)));
                            tempSampleL -= (self.bL[37]
                                * (0.13613615872486634_f64
                                    + (0.022882235839712439_f64 * applyconvL)));
                            tempSampleL -= (self.bL[38]
                                * (0.17426657494209266_f64
                                    + (0.027237372202964402_f64 * applyconvL)));
                            tempSampleL -= (self.bL[39]
                                * (0.1734361926100903_f64
                                    + (0.01412920547179825_f64 * applyconvL)));
                            tempSampleL -= (self.bL[40]
                                * (0.14548368977428555_f64
                                    - (0.026404189404559509_f64 * applyconvL)));
                            tempSampleL -= (self.bL[41]
                                * (0.10485295885802372_f64
                                    - (0.063346657819314978_f64 * applyconvL)));
                            tempSampleL -= (self.bL[42]
                                * (0.066322689747170788_f64
                                    - (0.05960343688612868_f64 * applyconvL)));
                            tempSampleL -= (self.bL[43]
                                * (0.069156920398820404_f64
                                    - (0.035413378695960611_f64 * applyconvL)));
                            tempSampleL -= (self.bL[44]
                                * (0.11889611687783583_f64
                                    - (0.022506083072871191_f64 * applyconvL)));
                            tempSampleL -= (self.bL[45]
                                * (0.14598456370320673_f64
                                    + (0.0028034594312824602_f64 * applyconvL)));
                            tempSampleL -= (self.bL[46]
                                * (0.12312084125613143_f64
                                    + (0.049472839334345757_f64 * applyconvL)));
                            tempSampleL -= (self.bL[47]
                                * (0.11379940289994711_f64
                                    + (0.065900809665706356_f64 * applyconvL)));
                            tempSampleL -= (self.bL[48]
                                * (0.12963290754003182_f64
                                    + (0.025976476542564769_f64 * applyconvL)));
                            tempSampleL -= (self.bL[49]
                                * (0.12723837402978638_f64
                                    - (0.049420719669279377_f64 * applyconvL)));
                            tempSampleL -= (self.bL[50]
                                * (0.091850158829962308_f64
                                    - (0.10420810015956679_f64 * applyconvL)));
                            tempSampleL -= (self.bL[51]
                                * (0.040115929130365449_f64
                                    - (0.10234174227772008_f64 * applyconvL)));
                            tempSampleL += (self.bL[52]
                                * (0.0099259778505711299_f64
                                    + (0.056740423738368961_f64 * applyconvL)));
                            tempSampleL += (self.bL[53]
                                * (0.049214521783067809_f64
                                    - (0.0022269886711107998_f64 * applyconvL)));
                            tempSampleL += (self.bL[54]
                                * (0.060965048837835663_f64
                                    - (0.040404265499822532_f64 * applyconvL)));
                            tempSampleL += (self.bL[55]
                                * (0.041135307187242003_f64
                                    - (0.041901435930499602_f64 * applyconvL)));
                            tempSampleL += (self.bL[56]
                                * (0.012926990176546501_f64
                                    - (0.011219940185324989_f64 * applyconvL)));
                            tempSampleL -= (self.bL[57]
                                * (0.0043712313243187001_f64
                                    - (0.024824976122891029_f64 * applyconvL)));
                            tempSampleL -= (self.bL[58]
                                * (0.020905712642119181_f64
                                    - (0.03732746039260295_f64 * applyconvL)));
                            tempSampleL -= (self.bL[59]
                                * (0.047497516786120512_f64
                                    - (0.029600609373280989_f64 * applyconvL)));
                            tempSampleL -= (self.bL[60]
                                * (0.076750951942062273_f64
                                    - (0.022419270840996479_f64 * applyconvL)));
                            tempSampleL -= (self.bL[61]
                                * (0.088794140285816086_f64
                                    - (0.011442811330421149_f64 * applyconvL)));
                            tempSampleL -= (self.bL[62]
                                * (0.073788549749995297_f64
                                    + (0.02518742701599147_f64 * applyconvL)));
                            tempSampleL -= (self.bL[63]
                                * (0.046773091944889593_f64
                                    + (0.089846573722235021_f64 * applyconvL)));
                            tempSampleL -= (self.bL[64]
                                * (0.02911874044176449_f64
                                    + (0.14202665940555093_f64 * applyconvL)));
                            tempSampleL -= (self.bL[65]
                                * (0.02103564720234969_f64
                                    + (0.14640411976171003_f64 * applyconvL)));
                            tempSampleL -= (self.bL[66]
                                * (0.019406264291019399_f64
                                    + (0.10867274382865903_f64 * applyconvL)));
                            tempSampleL -= (self.bL[67]
                                * (0.039654017939315313_f64
                                    + (0.047752253755228347_f64 * applyconvL)));
                            tempSampleL -= (self.bL[68]
                                * (0.081024864573145269_f64
                                    - (0.03204447425666343_f64 * applyconvL)));
                            tempSampleL -= (self.bL[69]
                                * (0.11794849372825778_f64
                                    - (0.12755667382696789_f64 * applyconvL)));
                            tempSampleL -= (self.bL[70]
                                * (0.11946469076758266_f64
                                    - (0.20151394599125422_f64 * applyconvL)));
                            tempSampleL -= (self.bL[71]
                                * (0.074046303246680531_f64
                                    - (0.21300634351769704_f64 * applyconvL)));
                            tempSampleL -= (self.bL[72]
                                * (0.0047758443714408603_f64
                                    - (0.16864707684978708_f64 * applyconvL)));
                            tempSampleL += (self.bL[73]
                                * (0.0592482201437722_f64
                                    + (0.093946514451094503_f64 * applyconvL)));
                            tempSampleL += (self.bL[74]
                                * (0.1006098990745737_f64
                                    + (0.0041919643188488703_f64 * applyconvL)));
                            tempSampleL += (self.bL[75]
                                * (0.10817907203844988_f64
                                    - (0.07459664480796091_f64 * applyconvL)));
                            tempSampleL += (self.bL[76]
                                * (0.08701102204768002_f64
                                    - (0.1112947743763056_f64 * applyconvL)));
                            tempSampleL += (self.bL[77]
                                * (0.056737856231801623_f64
                                    - (0.10638640242375266_f64 * applyconvL)));
                            tempSampleL += (self.bL[78]
                                * (0.029441901974420811_f64
                                    - (0.084997925834201668_f64 * applyconvL)));
                            tempSampleL += (self.bL[79]
                                * (0.01570145445652971_f64
                                    - (0.061904568434653202_f64 * applyconvL)));
                            tempSampleL += (self.bL[80]
                                * (0.027702330324767481_f64
                                    - (0.045737131368654801_f64 * applyconvL)));
                            tempSampleL += (self.bL[81]
                                * (0.054171604591753603_f64
                                    - (0.039656510646345983_f64 * applyconvL)));
                            tempSampleL += (self.bL[82]
                                * (0.06080831637644498_f64
                                    - (0.02909500789113911_f64 * applyconvL)));
                            tempSampleR += (self.bR[1]
                                * (1.4213307061985523_f64 - (0.182709038131045_f64 * applyconvR)));
                            tempSampleR += (self.bR[2]
                                * (1.4720968617187382_f64
                                    - (0.27954009590498585_f64 * applyconvR)));
                            tempSampleR += (self.bR[3]
                                * (1.3464801133126529_f64 - (0.4717834355630196_f64 * applyconvR)));
                            tempSampleR += (self.bR[4]
                                * (0.8213380403612458_f64
                                    - (0.41060189990353935_f64 * applyconvR)));
                            tempSampleR += (self.bR[5]
                                * (0.21628057120466901_f64
                                    - (0.26062442734317454_f64 * applyconvR)));
                            tempSampleR -= (self.bR[6]
                                * (0.30306716082877883_f64
                                    + (0.10067648425439185_f64 * applyconvR)));
                            tempSampleR -= (self.bR[7]
                                * (0.69484313178531876_f64
                                    - (0.096555748417022857_f64 * applyconvR)));
                            tempSampleR -= (self.bR[8]
                                * (0.88320822356980833_f64
                                    - (0.26501644327144314_f64 * applyconvR)));
                            tempSampleR -= (self.bR[9]
                                * (0.81326147029423723_f64
                                    - (0.31115926837054075_f64 * applyconvR)));
                            tempSampleR -= (self.bR[10]
                                * (0.56728759049069222_f64
                                    - (0.23304233545561287_f64 * applyconvR)));
                            tempSampleR -= (self.bR[11]
                                * (0.33340326645198737_f64
                                    - (0.1236136138824018_f64 * applyconvR)));
                            tempSampleR -= (self.bR[12]
                                * (0.20280263733605616_f64
                                    - (0.035319609625001053_f64 * applyconvR)));
                            tempSampleR -= (self.bR[13]
                                * (0.15864533788751345_f64
                                    + (0.0035516082531786802_f64 * applyconvR)));
                            tempSampleR -= (self.bR[14]
                                * (0.12544767480555119_f64
                                    + (0.019790104231764999_f64 * applyconvR)));
                            tempSampleR -= (self.bR[15]
                                * (0.066667889026589169_f64
                                    + (0.0018883073990337801_f64 * applyconvR)));
                            tempSampleR += (self.bR[16]
                                * (0.029777933550810719_f64
                                    + (0.02304216615605394_f64 * applyconvR)));
                            tempSampleR += (self.bR[17]
                                * (0.12821526330916558_f64
                                    + (0.026362383767778001_f64 * applyconvR)));
                            tempSampleR += (self.bR[18]
                                * (0.19933812710210136_f64
                                    - (0.029326572347097211_f64 * applyconvR)));
                            tempSampleR += (self.bR[19]
                                * (0.18346460191225772_f64
                                    - (0.12859581955080629_f64 * applyconvR)));
                            tempSampleR -= (self.bR[20]
                                * (8.8697526755384997E-4_f64
                                    + (0.15855257539277415_f64 * applyconvR)));
                            tempSampleR -= (self.bR[21]
                                * (0.28904286712096761_f64
                                    + (0.062262867869826162_f64 * applyconvR)));
                            tempSampleR -= (self.bR[22]
                                * (0.49133546282552537_f64
                                    - (0.065128515818135335_f64 * applyconvR)));
                            tempSampleR -= (self.bR[23]
                                * (0.52908013030763046_f64
                                    - (0.13606992188523465_f64 * applyconvR)));
                            tempSampleR -= (self.bR[24]
                                * (0.45897241332311706_f64
                                    - (0.15527194946346906_f64 * applyconvR)));
                            tempSampleR -= (self.bR[25]
                                * (0.35535938629924352_f64
                                    - (0.13634771941703441_f64 * applyconvR)));
                            tempSampleR -= (self.bR[26]
                                * (0.26185269405237693_f64
                                    - (0.087366514827715458_f64 * applyconvR)));
                            tempSampleR -= (self.bR[27]
                                * (0.19997351944186473_f64
                                    - (0.017145650296563061_f64 * applyconvR)));
                            tempSampleR -= (self.bR[28]
                                * (0.18894054145105646_f64
                                    + (0.045576127057400502_f64 * applyconvR)));
                            tempSampleR -= (self.bR[29]
                                * (0.24043993691153928_f64
                                    + (0.052675003870810672_f64 * applyconvR)));
                            tempSampleR -= (self.bR[30]
                                * (0.29191852873822671_f64
                                    + (0.01922151122971644_f64 * applyconvR)));
                            tempSampleR -= (self.bR[31]
                                * (0.29399783430587761_f64
                                    - (0.022389528561065849_f64 * applyconvR)));
                            tempSampleR -= (self.bR[32]
                                * (0.26662219155294159_f64
                                    - (0.077608194634163352_f64 * applyconvR)));
                            tempSampleR -= (self.bR[33]
                                * (0.20881206667122221_f64
                                    - (0.1193001735447964_f64 * applyconvR)));
                            tempSampleR -= (self.bR[34]
                                * (0.12916658879944876_f64
                                    - (0.11798638949823513_f64 * applyconvR)));
                            tempSampleR -= (self.bR[35]
                                * (0.076788151660120124_f64
                                    - (0.068268647345986838_f64 * applyconvR)));
                            tempSampleR -= (self.bR[36]
                                * (0.085685054845293485_f64
                                    - (0.0051045974110479203_f64 * applyconvR)));
                            tempSampleR -= (self.bR[37]
                                * (0.13613615872486634_f64
                                    + (0.022882235839712439_f64 * applyconvR)));
                            tempSampleR -= (self.bR[38]
                                * (0.17426657494209266_f64
                                    + (0.027237372202964402_f64 * applyconvR)));
                            tempSampleR -= (self.bR[39]
                                * (0.1734361926100903_f64
                                    + (0.01412920547179825_f64 * applyconvR)));
                            tempSampleR -= (self.bR[40]
                                * (0.14548368977428555_f64
                                    - (0.026404189404559509_f64 * applyconvR)));
                            tempSampleR -= (self.bR[41]
                                * (0.10485295885802372_f64
                                    - (0.063346657819314978_f64 * applyconvR)));
                            tempSampleR -= (self.bR[42]
                                * (0.066322689747170788_f64
                                    - (0.05960343688612868_f64 * applyconvR)));
                            tempSampleR -= (self.bR[43]
                                * (0.069156920398820404_f64
                                    - (0.035413378695960611_f64 * applyconvR)));
                            tempSampleR -= (self.bR[44]
                                * (0.11889611687783583_f64
                                    - (0.022506083072871191_f64 * applyconvR)));
                            tempSampleR -= (self.bR[45]
                                * (0.14598456370320673_f64
                                    + (0.0028034594312824602_f64 * applyconvR)));
                            tempSampleR -= (self.bR[46]
                                * (0.12312084125613143_f64
                                    + (0.049472839334345757_f64 * applyconvR)));
                            tempSampleR -= (self.bR[47]
                                * (0.11379940289994711_f64
                                    + (0.065900809665706356_f64 * applyconvR)));
                            tempSampleR -= (self.bR[48]
                                * (0.12963290754003182_f64
                                    + (0.025976476542564769_f64 * applyconvR)));
                            tempSampleR -= (self.bR[49]
                                * (0.12723837402978638_f64
                                    - (0.049420719669279377_f64 * applyconvR)));
                            tempSampleR -= (self.bR[50]
                                * (0.091850158829962308_f64
                                    - (0.10420810015956679_f64 * applyconvR)));
                            tempSampleR -= (self.bR[51]
                                * (0.040115929130365449_f64
                                    - (0.10234174227772008_f64 * applyconvR)));
                            tempSampleR += (self.bR[52]
                                * (0.0099259778505711299_f64
                                    + (0.056740423738368961_f64 * applyconvR)));
                            tempSampleR += (self.bR[53]
                                * (0.049214521783067809_f64
                                    - (0.0022269886711107998_f64 * applyconvR)));
                            tempSampleR += (self.bR[54]
                                * (0.060965048837835663_f64
                                    - (0.040404265499822532_f64 * applyconvR)));
                            tempSampleR += (self.bR[55]
                                * (0.041135307187242003_f64
                                    - (0.041901435930499602_f64 * applyconvR)));
                            tempSampleR += (self.bR[56]
                                * (0.012926990176546501_f64
                                    - (0.011219940185324989_f64 * applyconvR)));
                            tempSampleR -= (self.bR[57]
                                * (0.0043712313243187001_f64
                                    - (0.024824976122891029_f64 * applyconvR)));
                            tempSampleR -= (self.bR[58]
                                * (0.020905712642119181_f64
                                    - (0.03732746039260295_f64 * applyconvR)));
                            tempSampleR -= (self.bR[59]
                                * (0.047497516786120512_f64
                                    - (0.029600609373280989_f64 * applyconvR)));
                            tempSampleR -= (self.bR[60]
                                * (0.076750951942062273_f64
                                    - (0.022419270840996479_f64 * applyconvR)));
                            tempSampleR -= (self.bR[61]
                                * (0.088794140285816086_f64
                                    - (0.011442811330421149_f64 * applyconvR)));
                            tempSampleR -= (self.bR[62]
                                * (0.073788549749995297_f64
                                    + (0.02518742701599147_f64 * applyconvR)));
                            tempSampleR -= (self.bR[63]
                                * (0.046773091944889593_f64
                                    + (0.089846573722235021_f64 * applyconvR)));
                            tempSampleR -= (self.bR[64]
                                * (0.02911874044176449_f64
                                    + (0.14202665940555093_f64 * applyconvR)));
                            tempSampleR -= (self.bR[65]
                                * (0.02103564720234969_f64
                                    + (0.14640411976171003_f64 * applyconvR)));
                            tempSampleR -= (self.bR[66]
                                * (0.019406264291019399_f64
                                    + (0.10867274382865903_f64 * applyconvR)));
                            tempSampleR -= (self.bR[67]
                                * (0.039654017939315313_f64
                                    + (0.047752253755228347_f64 * applyconvR)));
                            tempSampleR -= (self.bR[68]
                                * (0.081024864573145269_f64
                                    - (0.03204447425666343_f64 * applyconvR)));
                            tempSampleR -= (self.bR[69]
                                * (0.11794849372825778_f64
                                    - (0.12755667382696789_f64 * applyconvR)));
                            tempSampleR -= (self.bR[70]
                                * (0.11946469076758266_f64
                                    - (0.20151394599125422_f64 * applyconvR)));
                            tempSampleR -= (self.bR[71]
                                * (0.074046303246680531_f64
                                    - (0.21300634351769704_f64 * applyconvR)));
                            tempSampleR -= (self.bR[72]
                                * (0.0047758443714408603_f64
                                    - (0.16864707684978708_f64 * applyconvR)));
                            tempSampleR += (self.bR[73]
                                * (0.0592482201437722_f64
                                    + (0.093946514451094503_f64 * applyconvR)));
                            tempSampleR += (self.bR[74]
                                * (0.1006098990745737_f64
                                    + (0.0041919643188488703_f64 * applyconvR)));
                            tempSampleR += (self.bR[75]
                                * (0.10817907203844988_f64
                                    - (0.07459664480796091_f64 * applyconvR)));
                            tempSampleR += (self.bR[76]
                                * (0.08701102204768002_f64
                                    - (0.1112947743763056_f64 * applyconvR)));
                            tempSampleR += (self.bR[77]
                                * (0.056737856231801623_f64
                                    - (0.10638640242375266_f64 * applyconvR)));
                            tempSampleR += (self.bR[78]
                                * (0.029441901974420811_f64
                                    - (0.084997925834201668_f64 * applyconvR)));
                            tempSampleR += (self.bR[79]
                                * (0.01570145445652971_f64
                                    - (0.061904568434653202_f64 * applyconvR)));
                            tempSampleR += (self.bR[80]
                                * (0.027702330324767481_f64
                                    - (0.045737131368654801_f64 * applyconvR)));
                            tempSampleR += (self.bR[81]
                                * (0.054171604591753603_f64
                                    - (0.039656510646345983_f64 * applyconvR)));
                            tempSampleR += (self.bR[82]
                                * (0.06080831637644498_f64
                                    - (0.02909500789113911_f64 * applyconvR)));
                            break 'sw1;
                        }
                        6 => {
                            tempSampleL += (self.bL[1]
                                * (1.3547203140549424_f64
                                    + (0.00220914099195157_f64 * applyconvL)));
                            tempSampleL += (self.bL[2]
                                * (1.63534207755253_f64 - (0.11406232654509685_f64 * applyconvL)));
                            tempSampleL += (self.bL[3]
                                * (1.8233457569152587_f64
                                    - (0.42647194712964054_f64 * applyconvL)));
                            tempSampleL += (self.bL[4]
                                * (1.8615638623540587_f64 - (0.7674418788758659_f64 * applyconvL)));
                            tempSampleL += (self.bL[5]
                                * (1.673327393388526_f64 - (0.95161997324293013_f64 * applyconvL)));
                            tempSampleL += (self.bL[6]
                                * (1.2505413079489902_f64
                                    - (0.98410433514572859_f64 * applyconvL)));
                            tempSampleL += (self.bL[7]
                                * (0.70049121047281737_f64
                                    - (0.87375612110718992_f64 * applyconvL)));
                            tempSampleL += (self.bL[8]
                                * (0.1529179144808156_f64
                                    - (0.61195266024519046_f64 * applyconvL)));
                            tempSampleL -= (self.bL[9]
                                * (0.37301992914152693_f64
                                    + (0.16755422915252094_f64 * applyconvL)));
                            tempSampleL -= (self.bL[10]
                                * (0.76568539228498433_f64
                                    - (0.28554435228965386_f64 * applyconvL)));
                            tempSampleL -= (self.bL[11]
                                * (0.95726568749937369_f64
                                    - (0.61659719162806048_f64 * applyconvL)));
                            tempSampleL -= (self.bL[12]
                                * (1.0127355219391103_f64
                                    - (0.81827288407943954_f64 * applyconvL)));
                            tempSampleL -= (self.bL[13]
                                * (0.93920108117234447_f64
                                    - (0.80077111864205874_f64 * applyconvL)));
                            tempSampleL -= (self.bL[14]
                                * (0.79831898832953974_f64
                                    - (0.65814750339694406_f64 * applyconvL)));
                            tempSampleL -= (self.bL[15]
                                * (0.64200088100452313_f64
                                    - (0.46135833001232618_f64 * applyconvL)));
                            tempSampleL -= (self.bL[16]
                                * (0.48807302802822128_f64
                                    - (0.15506178974799034_f64 * applyconvL)));
                            tempSampleL -= (self.bL[17]
                                * (0.36545171501947982_f64
                                    + (0.16126103769376721_f64 * applyconvL)));
                            tempSampleL -= (self.bL[18]
                                * (0.31469581455759105_f64
                                    + (0.32250870039053953_f64 * applyconvL)));
                            tempSampleL -= (self.bL[19]
                                * (0.368935348179458_f64 + (0.25409418897237473_f64 * applyconvL)));
                            tempSampleL -= (self.bL[20]
                                * (0.41092557722975687_f64
                                    + (0.13114730488878301_f64 * applyconvL)));
                            tempSampleL -= (self.bL[21]
                                * (0.38584044480710594_f64
                                    + (0.068253237397226607_f64 * applyconvL)));
                            tempSampleL -= (self.bL[22]
                                * (0.3337843400717867_f64
                                    + (0.041442554891642169_f64 * applyconvL)));
                            tempSampleL -= (self.bL[23]
                                * (0.26144203061699706_f64
                                    + (0.060313131050981517_f64 * applyconvL)));
                            tempSampleL -= (self.bL[24]
                                * (0.25818342000920502_f64
                                    + (0.036422892425863551_f64 * applyconvL)));
                            tempSampleL -= (self.bL[25]
                                * (0.28096018498822661_f64
                                    + (0.0097697366732717397_f64 * applyconvL)));
                            tempSampleL -= (self.bL[26]
                                * (0.25845682019095384_f64
                                    + (0.027490153580808311_f64 * applyconvL)));
                            tempSampleL -= (self.bL[27]
                                * (0.26655607865953096_f64
                                    - (0.0032983967545568999_f64 * applyconvL)));
                            tempSampleL -= (self.bL[28]
                                * (0.30590085026938518_f64
                                    - (0.073750432153288109_f64 * applyconvL)));
                            tempSampleL -= (self.bL[29]
                                * (0.32875683916470899_f64
                                    - (0.12454134857516502_f64 * applyconvL)));
                            tempSampleL -= (self.bL[30]
                                * (0.3816664318050656_f64
                                    - (0.19973911428609989_f64 * applyconvL)));
                            tempSampleL -= (self.bL[31]
                                * (0.49068186937289598_f64
                                    - (0.34785166842136384_f64 * applyconvL)));
                            tempSampleL -= (self.bL[32]
                                * (0.60274753867622777_f64
                                    - (0.48685038872711034_f64 * applyconvL)));
                            tempSampleL -= (self.bL[33]
                                * (0.65944678627090636_f64
                                    - (0.49844657885975518_f64 * applyconvL)));
                            tempSampleL -= (self.bL[34]
                                * (0.64488955808717285_f64
                                    - (0.40514406499806987_f64 * applyconvL)));
                            tempSampleL -= (self.bL[35]
                                * (0.55818730353434354_f64
                                    - (0.28029870614987346_f64 * applyconvL)));
                            tempSampleL -= (self.bL[36]
                                * (0.43110859113387556_f64
                                    - (0.15373504582939335_f64 * applyconvL)));
                            tempSampleL -= (self.bL[37]
                                * (0.37726894966096269_f64
                                    - (0.11570983506028532_f64 * applyconvL)));
                            tempSampleL -= (self.bL[38]
                                * (0.39953242355200935_f64
                                    - (0.17879231130484088_f64 * applyconvL)));
                            tempSampleL -= (self.bL[39]
                                * (0.36726676379100875_f64
                                    - (0.22013553023983223_f64 * applyconvL)));
                            tempSampleL -= (self.bL[40]
                                * (0.27187029469227386_f64
                                    - (0.18461171768478427_f64 * applyconvL)));
                            tempSampleL -= (self.bL[41]
                                * (0.21109334552321635_f64
                                    - (0.14497481318083569_f64 * applyconvL)));
                            tempSampleL -= (self.bL[42]
                                * (0.19808797405293213_f64
                                    - (0.1491657992818694_f64 * applyconvL)));
                            tempSampleL -= (self.bL[43]
                                * (0.16287926785495671_f64
                                    - (0.15146098461120627_f64 * applyconvL)));
                            tempSampleL -= (self.bL[44]
                                * (0.11086621477163359_f64
                                    - (0.13182973443924018_f64 * applyconvL)));
                            tempSampleL -= (self.bL[45]
                                * (0.075310432368905597_f64
                                    - (0.080621727964728884_f64 * applyconvL)));
                            tempSampleL -= (self.bL[46]
                                * (0.017473644732307711_f64
                                    + (0.02201865873632456_f64 * applyconvL)));
                            tempSampleL += (self.bL[47]
                                * (0.030802791256626931_f64
                                    - (0.087217562409721006_f64 * applyconvL)));
                            tempSampleL += (self.bL[48]
                                * (0.023541486591851419_f64
                                    - (0.063763617630537964_f64 * applyconvL)));
                            tempSampleL -= (self.bL[49]
                                * (0.02835772372098715_f64
                                    + (0.0058997851364262699_f64 * applyconvL)));
                            tempSampleL -= (self.bL[50]
                                * (0.089833707445652444_f64
                                    - (0.02350960427706536_f64 * applyconvL)));
                            tempSampleL -= (self.bL[51]
                                * (0.1414894762005538_f64
                                    - (0.033298266286933692_f64 * applyconvL)));
                            tempSampleL -= (self.bL[52]
                                * (0.17576502674572581_f64
                                    - (0.0650754665124188_f64 * applyconvL)));
                            tempSampleL -= (self.bL[53]
                                * (0.1716886566657386_f64
                                    - (0.077348011284373172_f64 * applyconvL)));
                            tempSampleL -= (self.bL[54]
                                * (0.14107027738292105_f64
                                    - (0.03136459344220402_f64 * applyconvL)));
                            tempSampleL -= (self.bL[55]
                                * (0.12287163395380074_f64
                                    + (0.019334081691852582_f64 * applyconvL)));
                            tempSampleL -= (self.bL[56]
                                * (0.12276622398112971_f64
                                    + (0.019835087662417369_f64 * applyconvL)));
                            tempSampleL -= (self.bL[57]
                                * (0.12349721440213673_f64
                                    - (0.01111031415304768_f64 * applyconvL)));
                            tempSampleL -= (self.bL[58]
                                * (0.086494541427166546_f64
                                    + (0.022528156455139271_f64 * applyconvL)));
                            tempSampleL -= (self.bL[59]
                                * (0.0095308368547475704_f64
                                    + (0.13778878548343007_f64 * applyconvL)));
                            tempSampleL += (self.bL[60]
                                * (0.06045983158868478_f64
                                    - (0.23966318224935096_f64 * applyconvL)));
                            tempSampleL += (self.bL[61]
                                * (0.090532298170932418_f64
                                    - (0.27190119941572544_f64 * applyconvL)));
                            tempSampleL += (self.bL[62]
                                * (0.081126621788430484_f64
                                    - (0.22456862606452327_f64 * applyconvL)));
                            tempSampleL += (self.bL[63]
                                * (0.075035256862437297_f64
                                    - (0.14330154410548213_f64 * applyconvL)));
                            tempSampleL += (self.bL[64]
                                * (0.073725954043997288_f64
                                    - (0.061851937664087343_f64 * applyconvL)));
                            tempSampleL += (self.bL[65]
                                * (0.06073789200080433_f64
                                    + (0.012618574357861781_f64 * applyconvL)));
                            tempSampleL += (self.bL[66]
                                * (0.04616712695742254_f64
                                    + (0.05851771967084609_f64 * applyconvL)));
                            tempSampleL += (self.bL[67]
                                * (0.010362355103459_f64
                                    + (0.082865344144237962_f64 * applyconvL)));
                            tempSampleL -= (self.bL[68]
                                * (0.037083894132291913_f64
                                    - (0.066952823810395315_f64 * applyconvL)));
                            tempSampleL -= (self.bL[69]
                                * (0.070922048769812174_f64
                                    - (0.01915829199112784_f64 * applyconvL)));
                            tempSampleL -= (self.bL[70]
                                * (0.094435795894603117_f64
                                    + (0.01210082455316246_f64 * applyconvL)));
                            tempSampleL -= (self.bL[71]
                                * (0.078240385777696014_f64
                                    + (0.06121988546065113_f64 * applyconvL)));
                            tempSampleL -= (self.bL[72]
                                * (0.0085473063307939905_f64
                                    + (0.14468518752295506_f64 * applyconvL)));
                            tempSampleL += (self.bL[73]
                                * (0.068455899241910284_f64
                                    - (0.18902431382592944_f64 * applyconvL)));
                            tempSampleL += (self.bL[74]
                                * (0.10351569998375465_f64
                                    - (0.13204443060279647_f64 * applyconvL)));
                            tempSampleL += (self.bL[75]
                                * (0.10513368758532179_f64
                                    - (0.029931992944856489_f64 * applyconvL)));
                            tempSampleL += (self.bL[76]
                                * (0.08896978950235003_f64
                                    + (0.040744992738259059_f64 * applyconvL)));
                            tempSampleL += (self.bL[77]
                                * (0.036975377340509798_f64
                                    + (0.092177511308468379_f64 * applyconvL)));
                            tempSampleL -= (self.bL[78]
                                * (0.040143224412802762_f64
                                    - (0.14062297149365666_f64 * applyconvL)));
                            tempSampleL -= (self.bL[79]
                                * (0.10505934581398618_f64
                                    - (0.16988861157275814_f64 * applyconvL)));
                            tempSampleL -= (self.bL[80]
                                * (0.13937661651676272_f64
                                    - (0.15083294570551492_f64 * applyconvL)));
                            tempSampleL -= (self.bL[81]
                                * (0.13183458845108439_f64
                                    - (0.066574544424712084_f64 * applyconvL)));
                            tempSampleR += (self.bR[1]
                                * (1.3547203140549424_f64
                                    + (0.00220914099195157_f64 * applyconvR)));
                            tempSampleR += (self.bR[2]
                                * (1.63534207755253_f64 - (0.11406232654509685_f64 * applyconvR)));
                            tempSampleR += (self.bR[3]
                                * (1.8233457569152587_f64
                                    - (0.42647194712964054_f64 * applyconvR)));
                            tempSampleR += (self.bR[4]
                                * (1.8615638623540587_f64 - (0.7674418788758659_f64 * applyconvR)));
                            tempSampleR += (self.bR[5]
                                * (1.673327393388526_f64 - (0.95161997324293013_f64 * applyconvR)));
                            tempSampleR += (self.bR[6]
                                * (1.2505413079489902_f64
                                    - (0.98410433514572859_f64 * applyconvR)));
                            tempSampleR += (self.bR[7]
                                * (0.70049121047281737_f64
                                    - (0.87375612110718992_f64 * applyconvR)));
                            tempSampleR += (self.bR[8]
                                * (0.1529179144808156_f64
                                    - (0.61195266024519046_f64 * applyconvR)));
                            tempSampleR -= (self.bR[9]
                                * (0.37301992914152693_f64
                                    + (0.16755422915252094_f64 * applyconvR)));
                            tempSampleR -= (self.bR[10]
                                * (0.76568539228498433_f64
                                    - (0.28554435228965386_f64 * applyconvR)));
                            tempSampleR -= (self.bR[11]
                                * (0.95726568749937369_f64
                                    - (0.61659719162806048_f64 * applyconvR)));
                            tempSampleR -= (self.bR[12]
                                * (1.0127355219391103_f64
                                    - (0.81827288407943954_f64 * applyconvR)));
                            tempSampleR -= (self.bR[13]
                                * (0.93920108117234447_f64
                                    - (0.80077111864205874_f64 * applyconvR)));
                            tempSampleR -= (self.bR[14]
                                * (0.79831898832953974_f64
                                    - (0.65814750339694406_f64 * applyconvR)));
                            tempSampleR -= (self.bR[15]
                                * (0.64200088100452313_f64
                                    - (0.46135833001232618_f64 * applyconvR)));
                            tempSampleR -= (self.bR[16]
                                * (0.48807302802822128_f64
                                    - (0.15506178974799034_f64 * applyconvR)));
                            tempSampleR -= (self.bR[17]
                                * (0.36545171501947982_f64
                                    + (0.16126103769376721_f64 * applyconvR)));
                            tempSampleR -= (self.bR[18]
                                * (0.31469581455759105_f64
                                    + (0.32250870039053953_f64 * applyconvR)));
                            tempSampleR -= (self.bR[19]
                                * (0.368935348179458_f64 + (0.25409418897237473_f64 * applyconvR)));
                            tempSampleR -= (self.bR[20]
                                * (0.41092557722975687_f64
                                    + (0.13114730488878301_f64 * applyconvR)));
                            tempSampleR -= (self.bR[21]
                                * (0.38584044480710594_f64
                                    + (0.068253237397226607_f64 * applyconvR)));
                            tempSampleR -= (self.bR[22]
                                * (0.3337843400717867_f64
                                    + (0.041442554891642169_f64 * applyconvR)));
                            tempSampleR -= (self.bR[23]
                                * (0.26144203061699706_f64
                                    + (0.060313131050981517_f64 * applyconvR)));
                            tempSampleR -= (self.bR[24]
                                * (0.25818342000920502_f64
                                    + (0.036422892425863551_f64 * applyconvR)));
                            tempSampleR -= (self.bR[25]
                                * (0.28096018498822661_f64
                                    + (0.0097697366732717397_f64 * applyconvR)));
                            tempSampleR -= (self.bR[26]
                                * (0.25845682019095384_f64
                                    + (0.027490153580808311_f64 * applyconvR)));
                            tempSampleR -= (self.bR[27]
                                * (0.26655607865953096_f64
                                    - (0.0032983967545568999_f64 * applyconvR)));
                            tempSampleR -= (self.bR[28]
                                * (0.30590085026938518_f64
                                    - (0.073750432153288109_f64 * applyconvR)));
                            tempSampleR -= (self.bR[29]
                                * (0.32875683916470899_f64
                                    - (0.12454134857516502_f64 * applyconvR)));
                            tempSampleR -= (self.bR[30]
                                * (0.3816664318050656_f64
                                    - (0.19973911428609989_f64 * applyconvR)));
                            tempSampleR -= (self.bR[31]
                                * (0.49068186937289598_f64
                                    - (0.34785166842136384_f64 * applyconvR)));
                            tempSampleR -= (self.bR[32]
                                * (0.60274753867622777_f64
                                    - (0.48685038872711034_f64 * applyconvR)));
                            tempSampleR -= (self.bR[33]
                                * (0.65944678627090636_f64
                                    - (0.49844657885975518_f64 * applyconvR)));
                            tempSampleR -= (self.bR[34]
                                * (0.64488955808717285_f64
                                    - (0.40514406499806987_f64 * applyconvR)));
                            tempSampleR -= (self.bR[35]
                                * (0.55818730353434354_f64
                                    - (0.28029870614987346_f64 * applyconvR)));
                            tempSampleR -= (self.bR[36]
                                * (0.43110859113387556_f64
                                    - (0.15373504582939335_f64 * applyconvR)));
                            tempSampleR -= (self.bR[37]
                                * (0.37726894966096269_f64
                                    - (0.11570983506028532_f64 * applyconvR)));
                            tempSampleR -= (self.bR[38]
                                * (0.39953242355200935_f64
                                    - (0.17879231130484088_f64 * applyconvR)));
                            tempSampleR -= (self.bR[39]
                                * (0.36726676379100875_f64
                                    - (0.22013553023983223_f64 * applyconvR)));
                            tempSampleR -= (self.bR[40]
                                * (0.27187029469227386_f64
                                    - (0.18461171768478427_f64 * applyconvR)));
                            tempSampleR -= (self.bR[41]
                                * (0.21109334552321635_f64
                                    - (0.14497481318083569_f64 * applyconvR)));
                            tempSampleR -= (self.bR[42]
                                * (0.19808797405293213_f64
                                    - (0.1491657992818694_f64 * applyconvR)));
                            tempSampleR -= (self.bR[43]
                                * (0.16287926785495671_f64
                                    - (0.15146098461120627_f64 * applyconvR)));
                            tempSampleR -= (self.bR[44]
                                * (0.11086621477163359_f64
                                    - (0.13182973443924018_f64 * applyconvR)));
                            tempSampleR -= (self.bR[45]
                                * (0.075310432368905597_f64
                                    - (0.080621727964728884_f64 * applyconvR)));
                            tempSampleR -= (self.bR[46]
                                * (0.017473644732307711_f64
                                    + (0.02201865873632456_f64 * applyconvR)));
                            tempSampleR += (self.bR[47]
                                * (0.030802791256626931_f64
                                    - (0.087217562409721006_f64 * applyconvR)));
                            tempSampleR += (self.bR[48]
                                * (0.023541486591851419_f64
                                    - (0.063763617630537964_f64 * applyconvR)));
                            tempSampleR -= (self.bR[49]
                                * (0.02835772372098715_f64
                                    + (0.0058997851364262699_f64 * applyconvR)));
                            tempSampleR -= (self.bR[50]
                                * (0.089833707445652444_f64
                                    - (0.02350960427706536_f64 * applyconvR)));
                            tempSampleR -= (self.bR[51]
                                * (0.1414894762005538_f64
                                    - (0.033298266286933692_f64 * applyconvR)));
                            tempSampleR -= (self.bR[52]
                                * (0.17576502674572581_f64
                                    - (0.0650754665124188_f64 * applyconvR)));
                            tempSampleR -= (self.bR[53]
                                * (0.1716886566657386_f64
                                    - (0.077348011284373172_f64 * applyconvR)));
                            tempSampleR -= (self.bR[54]
                                * (0.14107027738292105_f64
                                    - (0.03136459344220402_f64 * applyconvR)));
                            tempSampleR -= (self.bR[55]
                                * (0.12287163395380074_f64
                                    + (0.019334081691852582_f64 * applyconvR)));
                            tempSampleR -= (self.bR[56]
                                * (0.12276622398112971_f64
                                    + (0.019835087662417369_f64 * applyconvR)));
                            tempSampleR -= (self.bR[57]
                                * (0.12349721440213673_f64
                                    - (0.01111031415304768_f64 * applyconvR)));
                            tempSampleR -= (self.bR[58]
                                * (0.086494541427166546_f64
                                    + (0.022528156455139271_f64 * applyconvR)));
                            tempSampleR -= (self.bR[59]
                                * (0.0095308368547475704_f64
                                    + (0.13778878548343007_f64 * applyconvR)));
                            tempSampleR += (self.bR[60]
                                * (0.06045983158868478_f64
                                    - (0.23966318224935096_f64 * applyconvR)));
                            tempSampleR += (self.bR[61]
                                * (0.090532298170932418_f64
                                    - (0.27190119941572544_f64 * applyconvR)));
                            tempSampleR += (self.bR[62]
                                * (0.081126621788430484_f64
                                    - (0.22456862606452327_f64 * applyconvR)));
                            tempSampleR += (self.bR[63]
                                * (0.075035256862437297_f64
                                    - (0.14330154410548213_f64 * applyconvR)));
                            tempSampleR += (self.bR[64]
                                * (0.073725954043997288_f64
                                    - (0.061851937664087343_f64 * applyconvR)));
                            tempSampleR += (self.bR[65]
                                * (0.06073789200080433_f64
                                    + (0.012618574357861781_f64 * applyconvR)));
                            tempSampleR += (self.bR[66]
                                * (0.04616712695742254_f64
                                    + (0.05851771967084609_f64 * applyconvR)));
                            tempSampleR += (self.bR[67]
                                * (0.010362355103459_f64
                                    + (0.082865344144237962_f64 * applyconvR)));
                            tempSampleR -= (self.bR[68]
                                * (0.037083894132291913_f64
                                    - (0.066952823810395315_f64 * applyconvR)));
                            tempSampleR -= (self.bR[69]
                                * (0.070922048769812174_f64
                                    - (0.01915829199112784_f64 * applyconvR)));
                            tempSampleR -= (self.bR[70]
                                * (0.094435795894603117_f64
                                    + (0.01210082455316246_f64 * applyconvR)));
                            tempSampleR -= (self.bR[71]
                                * (0.078240385777696014_f64
                                    + (0.06121988546065113_f64 * applyconvR)));
                            tempSampleR -= (self.bR[72]
                                * (0.0085473063307939905_f64
                                    + (0.14468518752295506_f64 * applyconvR)));
                            tempSampleR += (self.bR[73]
                                * (0.068455899241910284_f64
                                    - (0.18902431382592944_f64 * applyconvR)));
                            tempSampleR += (self.bR[74]
                                * (0.10351569998375465_f64
                                    - (0.13204443060279647_f64 * applyconvR)));
                            tempSampleR += (self.bR[75]
                                * (0.10513368758532179_f64
                                    - (0.029931992944856489_f64 * applyconvR)));
                            tempSampleR += (self.bR[76]
                                * (0.08896978950235003_f64
                                    + (0.040744992738259059_f64 * applyconvR)));
                            tempSampleR += (self.bR[77]
                                * (0.036975377340509798_f64
                                    + (0.092177511308468379_f64 * applyconvR)));
                            tempSampleR -= (self.bR[78]
                                * (0.040143224412802762_f64
                                    - (0.14062297149365666_f64 * applyconvR)));
                            tempSampleR -= (self.bR[79]
                                * (0.10505934581398618_f64
                                    - (0.16988861157275814_f64 * applyconvR)));
                            tempSampleR -= (self.bR[80]
                                * (0.13937661651676272_f64
                                    - (0.15083294570551492_f64 * applyconvR)));
                            tempSampleR -= (self.bR[81]
                                * (0.13183458845108439_f64
                                    - (0.066574544424712084_f64 * applyconvR)));
                            break 'sw1;
                        }
                        _ => {}
                    }
                }
                inputSampleL *= correctdrygain;
                inputSampleL += (tempSampleL * colorIntensity);
                inputSampleL /= correctboost;
                ataHalfwaySampleL += inputSampleL;
                inputSampleR *= correctdrygain;
                inputSampleR += (tempSampleR * colorIntensity);
                inputSampleR /= correctboost;
                ataHalfwaySampleR += inputSampleR;
                clamp = (inputSampleL - self.lastPostSampleL);
                if (clamp > threshold) {
                    inputSampleL = (self.lastPostSampleL + threshold);
                }
                if ((-clamp) > rarefaction) {
                    inputSampleL = (self.lastPostSampleL - rarefaction);
                }
                self.lastPostSampleL = inputSampleL;
                clamp = (inputSampleR - self.lastPostSampleR);
                if (clamp > threshold) {
                    inputSampleR = (self.lastPostSampleR + threshold);
                }
                if ((-clamp) > rarefaction) {
                    inputSampleR = (self.lastPostSampleR - rarefaction);
                }
                self.lastPostSampleR = inputSampleR;
                clamp = (ataHalfwaySampleL - self.lastPostHalfSampleL);
                if (clamp > threshold) {
                    ataHalfwaySampleL = (self.lastPostHalfSampleL + threshold);
                }
                if ((-clamp) > rarefaction) {
                    ataHalfwaySampleL = (self.lastPostHalfSampleL - rarefaction);
                }
                self.lastPostHalfSampleL = ataHalfwaySampleL;
                clamp = (ataHalfwaySampleR - self.lastPostHalfSampleR);
                if (clamp > threshold) {
                    ataHalfwaySampleR = (self.lastPostHalfSampleR + threshold);
                }
                if ((-clamp) > rarefaction) {
                    ataHalfwaySampleR = (self.lastPostHalfSampleR - rarefaction);
                }
                self.lastPostHalfSampleR = ataHalfwaySampleR;
                let mut HeadBumpL: f64 = 0.0;
                let mut HeadBumpR: f64 = 0.0;
                if self.flip {
                    self.iirHeadBumpAL += (inputSampleL * HeadBumpFreq);
                    self.iirHeadBumpAL -= (((self.iirHeadBumpAL * self.iirHeadBumpAL)
                        * self.iirHeadBumpAL)
                        * HeadBumpFreq);
                    if (self.iirHeadBumpAL > ((0) as f64)) {
                        self.iirHeadBumpAL -= dcblock;
                    }
                    if (self.iirHeadBumpAL < ((0) as f64)) {
                        self.iirHeadBumpAL += dcblock;
                    }
                    if (fabs(self.iirHeadBumpAL) > 100_f64) {
                        self.iirHeadBumpAL = 0_f64;
                        self.iirHeadBumpBL = 0_f64;
                        self.iirHalfHeadBumpAL = 0_f64;
                        self.iirHalfHeadBumpBL = 0_f64;
                    }
                    HeadBumpL = self.iirHeadBumpAL;
                    self.iirHeadBumpAR += (inputSampleR * HeadBumpFreq);
                    self.iirHeadBumpAR -= (((self.iirHeadBumpAR * self.iirHeadBumpAR)
                        * self.iirHeadBumpAR)
                        * HeadBumpFreq);
                    if (self.iirHeadBumpAR > ((0) as f64)) {
                        self.iirHeadBumpAR -= dcblock;
                    }
                    if (self.iirHeadBumpAR < ((0) as f64)) {
                        self.iirHeadBumpAR += dcblock;
                    }
                    if (fabs(self.iirHeadBumpAR) > 100_f64) {
                        self.iirHeadBumpAR = 0_f64;
                        self.iirHeadBumpBR = 0_f64;
                        self.iirHalfHeadBumpAR = 0_f64;
                        self.iirHalfHeadBumpBR = 0_f64;
                    }
                    HeadBumpR = self.iirHeadBumpAR;
                } else {
                    self.iirHeadBumpBL += (inputSampleL * HeadBumpFreq);
                    self.iirHeadBumpBL -= (((self.iirHeadBumpBL * self.iirHeadBumpBL)
                        * self.iirHeadBumpBL)
                        * HeadBumpFreq);
                    if (self.iirHeadBumpBL > ((0) as f64)) {
                        self.iirHeadBumpBL -= dcblock;
                    }
                    if (self.iirHeadBumpBL < ((0) as f64)) {
                        self.iirHeadBumpBL += dcblock;
                    }
                    if (fabs(self.iirHeadBumpBL) > 100_f64) {
                        self.iirHeadBumpAL = 0_f64;
                        self.iirHeadBumpBL = 0_f64;
                        self.iirHalfHeadBumpAL = 0_f64;
                        self.iirHalfHeadBumpBL = 0_f64;
                    }
                    HeadBumpL = self.iirHeadBumpBL;
                    self.iirHeadBumpBR += (inputSampleR * HeadBumpFreq);
                    self.iirHeadBumpBR -= (((self.iirHeadBumpBR * self.iirHeadBumpBR)
                        * self.iirHeadBumpBR)
                        * HeadBumpFreq);
                    if (self.iirHeadBumpBR > ((0) as f64)) {
                        self.iirHeadBumpBR -= dcblock;
                    }
                    if (self.iirHeadBumpBR < ((0) as f64)) {
                        self.iirHeadBumpBR += dcblock;
                    }
                    if (fabs(self.iirHeadBumpBR) > 100_f64) {
                        self.iirHeadBumpAR = 0_f64;
                        self.iirHeadBumpBR = 0_f64;
                        self.iirHalfHeadBumpAR = 0_f64;
                        self.iirHalfHeadBumpBR = 0_f64;
                    }
                    HeadBumpR = self.iirHeadBumpBR;
                }
                HeadBumpL /= LowsPad;
                inputSampleL = ((inputSampleL * (1_f64 - heavy)) + (HeadBumpL * heavy));
                HeadBumpR /= LowsPad;
                inputSampleR = ((inputSampleR * (1_f64 - heavy)) + (HeadBumpR * heavy));
                if self.flip {
                    self.iirHalfHeadBumpAL += (ataHalfwaySampleL * HeadBumpFreq);
                    self.iirHalfHeadBumpAL -= (((self.iirHalfHeadBumpAL * self.iirHalfHeadBumpAL)
                        * self.iirHalfHeadBumpAL)
                        * HeadBumpFreq);
                    if (self.iirHalfHeadBumpAL > ((0) as f64)) {
                        self.iirHalfHeadBumpAL -= dcblock;
                    }
                    if (self.iirHalfHeadBumpAL < ((0) as f64)) {
                        self.iirHalfHeadBumpAL += dcblock;
                    }
                    if (fabs(self.iirHalfHeadBumpAL) > 100_f64) {
                        self.iirHeadBumpAL = 0_f64;
                        self.iirHeadBumpBL = 0_f64;
                        self.iirHalfHeadBumpAL = 0_f64;
                        self.iirHalfHeadBumpBL = 0_f64;
                    }
                    HeadBumpL = self.iirHalfHeadBumpAL;
                    self.iirHalfHeadBumpAR += (ataHalfwaySampleR * HeadBumpFreq);
                    self.iirHalfHeadBumpAR -= (((self.iirHalfHeadBumpAR * self.iirHalfHeadBumpAR)
                        * self.iirHalfHeadBumpAR)
                        * HeadBumpFreq);
                    if (self.iirHalfHeadBumpAR > ((0) as f64)) {
                        self.iirHalfHeadBumpAR -= dcblock;
                    }
                    if (self.iirHalfHeadBumpAR < ((0) as f64)) {
                        self.iirHalfHeadBumpAR += dcblock;
                    }
                    if (fabs(self.iirHalfHeadBumpAR) > 100_f64) {
                        self.iirHeadBumpAR = 0_f64;
                        self.iirHeadBumpBR = 0_f64;
                        self.iirHalfHeadBumpAR = 0_f64;
                        self.iirHalfHeadBumpBR = 0_f64;
                    }
                    HeadBumpR = self.iirHalfHeadBumpAR;
                } else {
                    self.iirHalfHeadBumpBL += (ataHalfwaySampleL * HeadBumpFreq);
                    self.iirHalfHeadBumpBL -= (((self.iirHalfHeadBumpBL * self.iirHalfHeadBumpBL)
                        * self.iirHalfHeadBumpBL)
                        * HeadBumpFreq);
                    if (self.iirHalfHeadBumpBL > ((0) as f64)) {
                        self.iirHalfHeadBumpBL -= dcblock;
                    }
                    if (self.iirHalfHeadBumpBL < ((0) as f64)) {
                        self.iirHalfHeadBumpBL += dcblock;
                    }
                    if (fabs(self.iirHalfHeadBumpBL) > 100_f64) {
                        self.iirHeadBumpAL = 0_f64;
                        self.iirHeadBumpBL = 0_f64;
                        self.iirHalfHeadBumpAL = 0_f64;
                        self.iirHalfHeadBumpBL = 0_f64;
                    }
                    HeadBumpL = self.iirHalfHeadBumpBL;
                    self.iirHalfHeadBumpBR += (ataHalfwaySampleR * HeadBumpFreq);
                    self.iirHalfHeadBumpBR -= (((self.iirHalfHeadBumpBR * self.iirHalfHeadBumpBR)
                        * self.iirHalfHeadBumpBR)
                        * HeadBumpFreq);
                    if (self.iirHalfHeadBumpBR > ((0) as f64)) {
                        self.iirHalfHeadBumpBR -= dcblock;
                    }
                    if (self.iirHalfHeadBumpBR < ((0) as f64)) {
                        self.iirHalfHeadBumpBR += dcblock;
                    }
                    if (fabs(self.iirHalfHeadBumpBR) > 100_f64) {
                        self.iirHeadBumpAR = 0_f64;
                        self.iirHeadBumpBR = 0_f64;
                        self.iirHalfHeadBumpAR = 0_f64;
                        self.iirHalfHeadBumpBR = 0_f64;
                    }
                    HeadBumpR = self.iirHalfHeadBumpBR;
                }
                HeadBumpL /= LowsPad;
                ataHalfwaySampleL = ((ataHalfwaySampleL * (1_f64 - heavy)) + (HeadBumpL * heavy));
                HeadBumpR /= LowsPad;
                ataHalfwaySampleR = ((ataHalfwaySampleR * (1_f64 - heavy)) + (HeadBumpR * heavy));
                self.ataCL = (ataHalfwaySampleL - ataHalfDrySampleL);
                if self.flip {
                    self.ataAL *= 0.93999999999999994_f64;
                    self.ataBL *= 0.93999999999999994_f64;
                    self.ataAL += self.ataCL;
                    self.ataBL -= self.ataCL;
                    self.ataCL = self.ataAL;
                } else {
                    self.ataBL *= 0.93999999999999994_f64;
                    self.ataAL *= 0.93999999999999994_f64;
                    self.ataBL += self.ataCL;
                    self.ataAL -= self.ataCL;
                    self.ataCL = self.ataBL;
                }
                self.ataHalfDiffSampleL = (self.ataCL * 0.93999999999999994_f64);
                self.ataCR = (ataHalfwaySampleR - ataHalfDrySampleR);
                if self.flip {
                    self.ataAR *= 0.93999999999999994_f64;
                    self.ataBR *= 0.93999999999999994_f64;
                    self.ataAR += self.ataCR;
                    self.ataBR -= self.ataCR;
                    self.ataCR = self.ataAR;
                } else {
                    self.ataBR *= 0.93999999999999994_f64;
                    self.ataAR *= 0.93999999999999994_f64;
                    self.ataBR += self.ataCR;
                    self.ataAR -= self.ataCR;
                    self.ataCR = self.ataBR;
                }
                self.ataHalfDiffSampleR = (self.ataCR * 0.93999999999999994_f64);
                self.ataCL = (inputSampleL - ataDrySampleL);
                if self.flip {
                    self.ataAL *= 0.93999999999999994_f64;
                    self.ataBL *= 0.93999999999999994_f64;
                    self.ataAL += self.ataCL;
                    self.ataBL -= self.ataCL;
                    self.ataCL = self.ataAL;
                } else {
                    self.ataBL *= 0.93999999999999994_f64;
                    self.ataAL *= 0.93999999999999994_f64;
                    self.ataBL += self.ataCL;
                    self.ataAL -= self.ataCL;
                    self.ataCL = self.ataBL;
                }
                self.ataDiffSampleL = (self.ataCL * 0.93999999999999994_f64);
                self.ataCR = (inputSampleR - ataDrySampleR);
                if self.flip {
                    self.ataAR *= 0.93999999999999994_f64;
                    self.ataBR *= 0.93999999999999994_f64;
                    self.ataAR += self.ataCR;
                    self.ataBR -= self.ataCR;
                    self.ataCR = self.ataAR;
                } else {
                    self.ataBR *= 0.93999999999999994_f64;
                    self.ataAR *= 0.93999999999999994_f64;
                    self.ataBR += self.ataCR;
                    self.ataAR -= self.ataCR;
                    self.ataCR = self.ataBR;
                }
                self.ataDiffSampleR = (self.ataCR * 0.93999999999999994_f64);
                self.flip = (!self.flip);
                inputSampleL = ataDrySampleL;
                inputSampleL += (((self.ataDiffSampleL + self.ataHalfDiffSampleL)
                    + self.ataPrevDiffSampleL)
                    / 1_f64);
                self.ataPrevDiffSampleL = (self.ataDiffSampleL / 2_f64);
                inputSampleR = ataDrySampleR;
                inputSampleR += (((self.ataDiffSampleR + self.ataHalfDiffSampleR)
                    + self.ataPrevDiffSampleR)
                    / 1_f64);
                self.ataPrevDiffSampleR = (self.ataDiffSampleR / 2_f64);
                clamp = (inputSampleL - self.postPostSampleL);
                if (clamp > postThreshold) {
                    inputSampleL = (self.postPostSampleL + postThreshold);
                }
                if ((-clamp) > postRarefaction) {
                    inputSampleL = (self.postPostSampleL - postRarefaction);
                }
                self.postPostSampleL = inputSampleL;
                inputSampleL /= postTrim;
                inputSampleL *= output;
                clamp = (inputSampleR - self.postPostSampleR);
                if (clamp > postThreshold) {
                    inputSampleR = (self.postPostSampleR + postThreshold);
                }
                if ((-clamp) > postRarefaction) {
                    inputSampleR = (self.postPostSampleR - postRarefaction);
                }
                self.postPostSampleR = inputSampleR;
                inputSampleR /= postTrim;
                inputSampleR *= output;
                if (cycleEnd == 4) {
                    self.lastRefL[0] = self.lastRefL[4];
                    self.lastRefL[2] = ((self.lastRefL[0] + inputSampleL) / ((2) as f64));
                    self.lastRefL[1] = ((self.lastRefL[0] + self.lastRefL[2]) / ((2) as f64));
                    self.lastRefL[3] = ((self.lastRefL[2] + inputSampleL) / ((2) as f64));
                    self.lastRefL[4] = inputSampleL;
                    self.lastRefR[0] = self.lastRefR[4];
                    self.lastRefR[2] = ((self.lastRefR[0] + inputSampleR) / ((2) as f64));
                    self.lastRefR[1] = ((self.lastRefR[0] + self.lastRefR[2]) / ((2) as f64));
                    self.lastRefR[3] = ((self.lastRefR[2] + inputSampleR) / ((2) as f64));
                    self.lastRefR[4] = inputSampleR;
                }
                if (cycleEnd == 3) {
                    self.lastRefL[0] = self.lastRefL[3];
                    self.lastRefL[2] =
                        (((self.lastRefL[0] + self.lastRefL[0]) + inputSampleL) / ((3) as f64));
                    self.lastRefL[1] =
                        (((self.lastRefL[0] + inputSampleL) + inputSampleL) / ((3) as f64));
                    self.lastRefL[3] = inputSampleL;
                    self.lastRefR[0] = self.lastRefR[3];
                    self.lastRefR[2] =
                        (((self.lastRefR[0] + self.lastRefR[0]) + inputSampleR) / ((3) as f64));
                    self.lastRefR[1] =
                        (((self.lastRefR[0] + inputSampleR) + inputSampleR) / ((3) as f64));
                    self.lastRefR[3] = inputSampleR;
                }
                if (cycleEnd == 2) {
                    self.lastRefL[0] = self.lastRefL[2];
                    self.lastRefL[1] = ((self.lastRefL[0] + inputSampleL) / ((2) as f64));
                    self.lastRefL[2] = inputSampleL;
                    self.lastRefR[0] = self.lastRefR[2];
                    self.lastRefR[1] = ((self.lastRefR[0] + inputSampleR) / ((2) as f64));
                    self.lastRefR[2] = inputSampleR;
                }
                if (cycleEnd == 1) {
                    self.lastRefL[0] = inputSampleL;
                    self.lastRefR[0] = inputSampleR;
                }
                self.cycle = 0;
                inputSampleL = self.lastRefL[(self.cycle) as usize];
                inputSampleR = self.lastRefR[(self.cycle) as usize];
            } else {
                inputSampleL = self.lastRefL[(self.cycle) as usize];
                inputSampleR = self.lastRefR[(self.cycle) as usize];
            }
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
