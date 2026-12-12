// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Pafnuty: port of `libs/airwindows/src/{Pafnuty.h, Pafnuty.cpp, PafnutyProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 11;

pub struct Pafnuty {
    pub base: AwBase,
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
    F: f32,
    G: f32,
    H: f32,
    I: f32,
    J: f32,
    K: f32,
    L: f32,
    M: f32,
}

impl Pafnuty {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Pafnuty {
            base: AwBase::new(11),
            fpdL: 0,
            fpdR: 0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
            E: 0.0,
            F: 0.0,
            G: 0.0,
            H: 0.0,
            I: 0.0,
            J: 0.0,
            K: 0.0,
            L: 0.0,
            M: 0.0,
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
        self.F = ((0.5_f64) as f32);
        self.G = ((0.5_f64) as f32);
        self.H = ((0.5_f64) as f32);
        self.I = ((0.5_f64) as f32);
        self.J = ((0.5_f64) as f32);
        self.K = ((0.5_f64) as f32);
        self.L = ((0.5_f64) as f32);
        self.M = ((1_f64) as f32);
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

impl AirWin for Pafnuty {
    fn base(&self) -> &AwBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut AwBase {
        &mut self.base
    }

    fn is_parameter_bipolar(&mut self, mut index: i32) -> bool {
        return true;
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
                6 => {
                    self.G = value;
                    break 'sw1;
                }
                7 => {
                    self.H = value;
                    break 'sw1;
                }
                8 => {
                    self.I = value;
                    break 'sw1;
                }
                9 => {
                    self.J = value;
                    break 'sw1;
                }
                10 => {
                    self.M = value;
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
                6 => {
                    return self.G;
                    break 'sw1;
                }
                7 => {
                    return self.H;
                    break 'sw1;
                }
                8 => {
                    return self.I;
                    break 'sw1;
                }
                9 => {
                    return self.J;
                    break 'sw1;
                }
                10 => {
                    return self.M;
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
                    vst_strncpy(text, "Second");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Third");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Fourth");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Fifth");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Sixth");
                    break 'sw1;
                }
                5 => {
                    vst_strncpy(text, "Seventh");
                    break 'sw1;
                }
                6 => {
                    vst_strncpy(text, "Eighth");
                    break 'sw1;
                }
                7 => {
                    vst_strncpy(text, "Ninth");
                    break 'sw1;
                }
                8 => {
                    vst_strncpy(text, "Tenth");
                    break 'sw1;
                }
                9 => {
                    vst_strncpy(text, "Eleventh");
                    break 'sw1;
                }
                10 => {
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
        // upstream: auto f2s = [this](auto f, auto t, auto l) { float2string(f * 100, t, l); };
        let v = match index {
            0 => self.A,
            1 => self.B,
            2 => self.C,
            3 => self.D,
            4 => self.E,
            5 => self.F,
            6 => self.G,
            7 => self.H,
            8 => self.I,
            9 => self.J,
            10 => self.M,
            _ => return,
        };
        let v = if isExternal { extVal } else { v };
        let f: f64 = ((v as f64) * 2.0) - 1.0;
        self.base.float2string((f * 100.0) as f32, text);
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        vst_strncpy(text, "%");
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
        let mut chebyshev: f64 = 0.0;
        let mut effxct: f64 = 0.0;
        let mut inP2: f64 = 0.0;
        let mut inP3: f64 = 0.0;
        let mut inP4: f64 = 0.0;
        let mut inP5: f64 = 0.0;
        let mut inP6: f64 = 0.0;
        let mut inP7: f64 = 0.0;
        let mut inP8: f64 = 0.0;
        let mut inP9: f64 = 0.0;
        let mut inP10: f64 = 0.0;
        let mut inP11: f64 = 0.0;
        let mut inP12: f64 = 0.0;
        let mut inP13: f64 = 0.0;
        let mut second: f64 = (((((self.A) as f64) * 2_f64) - 1_f64) * 1_f64);
        second = (second * fabs(second));
        let mut third: f64 = (-(((((self.B) as f64) * 2_f64) - 1_f64) * 0.59999999999999998_f64));
        third = (third * fabs(third));
        let mut fourth: f64 = (-(((((self.C) as f64) * 2_f64) - 1_f64) * 0.59999999999999998_f64));
        fourth = (fourth * fabs(fourth));
        let mut fifth: f64 = (((((self.D) as f64) * 2_f64) - 1_f64) * 0.45000000000000001_f64);
        fifth = (fifth * fabs(fifth));
        let mut sixth: f64 = (((((self.E) as f64) * 2_f64) - 1_f64) * 0.45000000000000001_f64);
        sixth = (sixth * fabs(sixth));
        let mut seventh: f64 = (-(((((self.F) as f64) * 2_f64) - 1_f64) * 0.38_f64));
        seventh = (seventh * fabs(seventh));
        let mut eighth: f64 = (-(((((self.G) as f64) * 2_f64) - 1_f64) * 0.38_f64));
        eighth = (eighth * fabs(eighth));
        let mut ninth: f64 = (((((self.H) as f64) * 2_f64) - 1_f64) * 0.34999999999999998_f64);
        ninth = (ninth * fabs(ninth));
        let mut tenth: f64 = (((((self.I) as f64) * 2_f64) - 1_f64) * 0.34999999999999998_f64);
        tenth = (tenth * fabs(tenth));
        let mut eleventh: f64 =
            (-(((((self.J) as f64) * 2_f64) - 1_f64) * 0.32000000000000001_f64));
        eleventh = (eleventh * fabs(eleventh));
        let mut twelvth: f64 = (-(((((self.K) as f64) * 2_f64) - 1_f64) * 0.32000000000000001_f64));
        twelvth = (twelvth * fabs(twelvth));
        let mut thirteenth: f64 = (((((self.L) as f64) * 2_f64) - 1_f64) * 0.29999999999999999_f64);
        thirteenth = (thirteenth * fabs(thirteenth));
        let mut amount: f64 = ((((self.M) as f64) * 2_f64) - 1_f64);
        amount = (amount * fabs(amount));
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
            effxct = 0_f64;
            inP2 = (inputSampleL * inputSampleL);
            inP3 = (inP2 * inputSampleL);
            inP4 = (inP3 * inputSampleL);
            inP5 = (inP4 * inputSampleL);
            inP6 = (inP5 * inputSampleL);
            inP7 = (inP6 * inputSampleL);
            inP8 = (inP7 * inputSampleL);
            inP9 = (inP8 * inputSampleL);
            inP10 = (inP9 * inputSampleL);
            inP11 = (inP10 * inputSampleL);
            inP12 = (inP11 * inputSampleL);
            inP13 = (inP12 * inputSampleL);
            if (second != 0_f64) {
                chebyshev = (((2) as f64) * inP2);
                effxct += (chebyshev * second);
            }
            if (third != 0_f64) {
                chebyshev = ((((4) as f64) * inP3) - (((3) as f64) * inputSampleL));
                effxct += (chebyshev * third);
            }
            if (fourth != 0_f64) {
                chebyshev = ((((8) as f64) * inP4) - (((8) as f64) * inP2));
                effxct += (chebyshev * fourth);
            }
            if (fifth != 0_f64) {
                chebyshev = (((((16) as f64) * inP5) - (((20) as f64) * inP3))
                    + (((5) as f64) * inputSampleL));
                effxct += (chebyshev * fifth);
            }
            if (sixth != 0_f64) {
                chebyshev =
                    (((((32) as f64) * inP6) - (((48) as f64) * inP4)) + (((18) as f64) * inP2));
                effxct += (chebyshev * sixth);
            }
            if (seventh != 0_f64) {
                chebyshev = ((((((64) as f64) * inP7) - (((112) as f64) * inP5))
                    + (((56) as f64) * inP3))
                    - (((7) as f64) * inputSampleL));
                effxct += (chebyshev * seventh);
            }
            if (eighth != 0_f64) {
                chebyshev = ((((((128) as f64) * inP8) - (((256) as f64) * inP6))
                    + (((160) as f64) * inP4))
                    - (((32) as f64) * inP2));
                effxct += (chebyshev * eighth);
            }
            if (ninth != 0_f64) {
                chebyshev = (((((((256) as f64) * inP9) - (((576) as f64) * inP7))
                    + (((432) as f64) * inP5))
                    - (((120) as f64) * inP3))
                    + (((9) as f64) * inputSampleL));
                effxct += (chebyshev * ninth);
            }
            if (tenth != 0_f64) {
                chebyshev = (((((((512) as f64) * inP10) - (((1280) as f64) * inP8))
                    + (((1120) as f64) * inP6))
                    - (((400) as f64) * inP4))
                    + (((50) as f64) * inP2));
                effxct += (chebyshev * tenth);
            }
            if (eleventh != 0_f64) {
                chebyshev = ((((((((1024) as f64) * inP11) - (((2816) as f64) * inP9))
                    + (((2816) as f64) * inP7))
                    - (((1232) as f64) * inP5))
                    + (((220) as f64) * inP3))
                    - (((11) as f64) * inputSampleL));
                effxct += (chebyshev * eleventh);
            }
            if (twelvth != 0_f64) {
                chebyshev = ((((((((2048) as f64) * inP12) - (((6144) as f64) * inP10))
                    + (((6912) as f64) * inP8))
                    - (((3584) as f64) * inP6))
                    + (((840) as f64) * inP4))
                    - (((72) as f64) * inP2));
                effxct += (chebyshev * twelvth);
            }
            if (thirteenth != 0_f64) {
                chebyshev = (((((((((4096) as f64) * inP13) - (((13312) as f64) * inP11))
                    + (((16640) as f64) * inP9))
                    - (((9984) as f64) * inP7))
                    + (((2912) as f64) * inP5))
                    - (((364) as f64) * inP3))
                    + (((13) as f64) * inputSampleL));
                effxct += (chebyshev * thirteenth);
            }
            inputSampleL += (effxct * amount);
            effxct = 0_f64;
            inP2 = (inputSampleR * inputSampleR);
            inP3 = (inP2 * inputSampleR);
            inP4 = (inP3 * inputSampleR);
            inP5 = (inP4 * inputSampleR);
            inP6 = (inP5 * inputSampleR);
            inP7 = (inP6 * inputSampleR);
            inP8 = (inP7 * inputSampleR);
            inP9 = (inP8 * inputSampleR);
            inP10 = (inP9 * inputSampleR);
            inP11 = (inP10 * inputSampleR);
            inP12 = (inP11 * inputSampleR);
            inP13 = (inP12 * inputSampleR);
            if (second != 0_f64) {
                chebyshev = (((2) as f64) * inP2);
                effxct += (chebyshev * second);
            }
            if (third != 0_f64) {
                chebyshev = ((((4) as f64) * inP3) - (((3) as f64) * inputSampleR));
                effxct += (chebyshev * third);
            }
            if (fourth != 0_f64) {
                chebyshev = ((((8) as f64) * inP4) - (((8) as f64) * inP2));
                effxct += (chebyshev * fourth);
            }
            if (fifth != 0_f64) {
                chebyshev = (((((16) as f64) * inP5) - (((20) as f64) * inP3))
                    + (((5) as f64) * inputSampleR));
                effxct += (chebyshev * fifth);
            }
            if (sixth != 0_f64) {
                chebyshev =
                    (((((32) as f64) * inP6) - (((48) as f64) * inP4)) + (((18) as f64) * inP2));
                effxct += (chebyshev * sixth);
            }
            if (seventh != 0_f64) {
                chebyshev = ((((((64) as f64) * inP7) - (((112) as f64) * inP5))
                    + (((56) as f64) * inP3))
                    - (((7) as f64) * inputSampleR));
                effxct += (chebyshev * seventh);
            }
            if (eighth != 0_f64) {
                chebyshev = ((((((128) as f64) * inP8) - (((256) as f64) * inP6))
                    + (((160) as f64) * inP4))
                    - (((32) as f64) * inP2));
                effxct += (chebyshev * eighth);
            }
            if (ninth != 0_f64) {
                chebyshev = (((((((256) as f64) * inP9) - (((576) as f64) * inP7))
                    + (((432) as f64) * inP5))
                    - (((120) as f64) * inP3))
                    + (((9) as f64) * inputSampleR));
                effxct += (chebyshev * ninth);
            }
            if (tenth != 0_f64) {
                chebyshev = (((((((512) as f64) * inP10) - (((1280) as f64) * inP8))
                    + (((1120) as f64) * inP6))
                    - (((400) as f64) * inP4))
                    + (((50) as f64) * inP2));
                effxct += (chebyshev * tenth);
            }
            if (eleventh != 0_f64) {
                chebyshev = ((((((((1024) as f64) * inP11) - (((2816) as f64) * inP9))
                    + (((2816) as f64) * inP7))
                    - (((1232) as f64) * inP5))
                    + (((220) as f64) * inP3))
                    - (((11) as f64) * inputSampleR));
                effxct += (chebyshev * eleventh);
            }
            if (twelvth != 0_f64) {
                chebyshev = ((((((((2048) as f64) * inP12) - (((6144) as f64) * inP10))
                    + (((6912) as f64) * inP8))
                    - (((3584) as f64) * inP6))
                    + (((840) as f64) * inP4))
                    - (((72) as f64) * inP2));
                effxct += (chebyshev * twelvth);
            }
            if (thirteenth != 0_f64) {
                chebyshev = (((((((((4096) as f64) * inP13) - (((13312) as f64) * inP11))
                    + (((16640) as f64) * inP9))
                    - (((9984) as f64) * inP7))
                    + (((2912) as f64) * inP5))
                    - (((364) as f64) * inP3))
                    + (((13) as f64) * inputSampleR));
                effxct += (chebyshev * thirteenth);
            }
            inputSampleR += (effxct * amount);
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
