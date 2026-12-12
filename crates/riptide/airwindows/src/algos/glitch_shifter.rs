// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows GlitchShifter: port of `libs/airwindows/src/{GlitchShifter.h, GlitchShifter.cpp, GlitchShifterProc.cpp}` as shipped in Surge XT.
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

pub struct GlitchShifter {
    pub base: AwBase,
    pL: Vec<i32>,
    offsetL: Vec<i32>,
    pastzeroL: Vec<i32>,
    previousL: Vec<i32>,
    thirdL: Vec<i32>,
    fourthL: Vec<i32>,
    tempL: i32,
    lasttempL: i32,
    thirdtempL: i32,
    fourthtempL: i32,
    sincezerocrossL: i32,
    crossesL: i32,
    realzeroesL: i32,
    positionL: f64,
    splicingL: bool,
    airPrevL: f64,
    airEvenL: f64,
    airOddL: f64,
    airFactorL: f64,
    pR: Vec<i32>,
    offsetR: Vec<i32>,
    pastzeroR: Vec<i32>,
    previousR: Vec<i32>,
    thirdR: Vec<i32>,
    fourthR: Vec<i32>,
    tempR: i32,
    lasttempR: i32,
    thirdtempR: i32,
    fourthtempR: i32,
    sincezerocrossR: i32,
    crossesR: i32,
    realzeroesR: i32,
    positionR: f64,
    splicingR: bool,
    airPrevR: f64,
    airEvenR: f64,
    airOddR: f64,
    airFactorR: f64,
    gcount: i32,
    lastwidth: i32,
    flip: bool,
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl GlitchShifter {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(GlitchShifter {
            base: AwBase::new(5),
            pL: vec![0; 131076],
            offsetL: vec![0; 258],
            pastzeroL: vec![0; 258],
            previousL: vec![0; 258],
            thirdL: vec![0; 258],
            fourthL: vec![0; 258],
            tempL: 0,
            lasttempL: 0,
            thirdtempL: 0,
            fourthtempL: 0,
            sincezerocrossL: 0,
            crossesL: 0,
            realzeroesL: 0,
            positionL: 0.0,
            splicingL: false,
            airPrevL: 0.0,
            airEvenL: 0.0,
            airOddL: 0.0,
            airFactorL: 0.0,
            pR: vec![0; 131076],
            offsetR: vec![0; 258],
            pastzeroR: vec![0; 258],
            previousR: vec![0; 258],
            thirdR: vec![0; 258],
            fourthR: vec![0; 258],
            tempR: 0,
            lasttempR: 0,
            thirdtempR: 0,
            fourthtempR: 0,
            sincezerocrossR: 0,
            crossesR: 0,
            realzeroesR: 0,
            positionR: 0.0,
            splicingR: false,
            airPrevR: 0.0,
            airEvenR: 0.0,
            airOddR: 0.0,
            airFactorR: 0.0,
            gcount: 0,
            lastwidth: 0,
            flip: false,
            fpdL: 0,
            fpdR: 0,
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
        {
            let mut count: i32 = 0;
            while (count < 131074) {
                self.pL[(count) as usize] = 0;
                self.pR[(count) as usize] = 0;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 257) {
                self.offsetL[(count) as usize] = 0;
                self.pastzeroL[(count) as usize] = 0;
                self.previousL[(count) as usize] = 0;
                self.thirdL[(count) as usize] = 0;
                self.fourthL[(count) as usize] = 0;
                self.offsetR[(count) as usize] = 0;
                self.pastzeroR[(count) as usize] = 0;
                self.previousR[(count) as usize] = 0;
                self.thirdR[(count) as usize] = 0;
                self.fourthR[(count) as usize] = 0;
                count = count.wrapping_add(1);
            }
        }
        self.crossesL = 0;
        self.realzeroesL = 0;
        self.tempL = 0;
        self.lasttempL = 0;
        self.thirdtempL = 0;
        self.fourthtempL = 0;
        self.sincezerocrossL = 0;
        self.airPrevL = 0_f64;
        self.airEvenL = 0_f64;
        self.airOddL = 0_f64;
        self.airFactorL = 0_f64;
        self.positionL = 0_f64;
        self.splicingL = false;
        self.crossesR = 0;
        self.realzeroesR = 0;
        self.tempR = 0;
        self.lasttempR = 0;
        self.thirdtempR = 0;
        self.fourthtempR = 0;
        self.sincezerocrossR = 0;
        self.airPrevR = 0_f64;
        self.airEvenR = 0_f64;
        self.airOddR = 0_f64;
        self.airFactorR = 0_f64;
        self.positionR = 0_f64;
        self.splicingR = false;
        self.gcount = 0;
        self.lastwidth = 16386;
        self.flip = false;
        self.A = ((0.5_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((0_f64) as f32);
        self.E = ((0.5_f64) as f32);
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

impl AirWin for GlitchShifter {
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
                    vst_strncpy(text, "Pitch");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Trim");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Tighten");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Feedback");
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
                    self.base.int2string(
                        (((((if isExternal { extVal } else { self.A }) as f64)
                            * 24.998999999999999_f64) as i32)
                            .wrapping_sub(12)),
                        text,
                    );
                    break 'sw1;
                }
                1 => {
                    self.base.float2string(
                        ((((((if isExternal { extVal } else { self.B }) as f64) * 2_f64) - 1_f64)
                            * 100_f64) as f32),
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
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    vst_strncpy(text, "semitones");
                    break 'sw1;
                }
                1 | 2 | 3 | 4 => {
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
        let mut note: i32 = ((((self.A) as f64) * 24.998999999999999_f64) as i32).wrapping_sub(12);
        let mut trim: f64 = ((((self.B) as f64) * 2_f64) - 1_f64);
        let mut speed: f64 = (((1_f64 / 12_f64) * ((note) as f64)) + trim);
        if (speed < ((0) as f64)) {
            speed *= 0.5_f64;
        }
        let mut width: i32 = ((((65536) as f64)
            - ((((1) as f64) - pow(((((1) as f32) - self.C) as f64), ((2) as f64))) * 65530_f64))
            as i32);
        let mut bias: f64 = pow(((self.C) as f64), ((3) as f64));
        let mut feedback: f64 = (((self.D) as f64) / 1.5_f64);
        let mut wet: f64 = ((self.E) as f64);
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
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            self.airFactorL = (self.airPrevL - inputSampleL);
            if self.flip {
                self.airEvenL += self.airFactorL;
                self.airOddL -= self.airFactorL;
                self.airFactorL = self.airEvenL;
            } else {
                self.airOddL += self.airFactorL;
                self.airEvenL -= self.airFactorL;
                self.airFactorL = self.airOddL;
            }
            self.airOddL =
                ((self.airOddL - ((self.airOddL - self.airEvenL) / 256_f64)) / 1.0001_f64);
            self.airEvenL =
                ((self.airEvenL - ((self.airEvenL - self.airOddL) / 256_f64)) / 1.0001_f64);
            self.airPrevL = inputSampleL;
            inputSampleL += self.airFactorL;
            self.airFactorR = (self.airPrevR - inputSampleR);
            if self.flip {
                self.airEvenR += self.airFactorR;
                self.airOddR -= self.airFactorR;
                self.airFactorR = self.airEvenR;
            } else {
                self.airOddR += self.airFactorR;
                self.airEvenR -= self.airFactorR;
                self.airFactorR = self.airOddR;
            }
            self.airOddR =
                ((self.airOddR - ((self.airOddR - self.airEvenR) / 256_f64)) / 1.0001_f64);
            self.airEvenR =
                ((self.airEvenR - ((self.airEvenR - self.airOddR) / 256_f64)) / 1.0001_f64);
            self.airPrevR = inputSampleR;
            inputSampleR += self.airFactorR;
            self.flip = (!self.flip);
            if (self.lastwidth != width) {
                self.crossesL = 0;
                self.realzeroesL = 0;
                self.crossesR = 0;
                self.realzeroesR = 0;
                self.lastwidth = width;
            }
            self.gcount = self.gcount.wrapping_add(1);
            if ((self.gcount < 0) || (self.gcount > width)) {
                self.gcount = 0;
            }
            let mut count: i32 = self.gcount;
            let mut countone: i32 = (count).wrapping_sub(1);
            let mut counttwo: i32 = (count).wrapping_sub(2);
            while (count < 0) {
                count = (count).wrapping_add(width);
            }
            while (countone < 0) {
                countone = (countone).wrapping_add(width);
            }
            while (counttwo < 0) {
                counttwo = (counttwo).wrapping_add(width);
            }
            while (count > width) {
                count = (count).wrapping_sub(width);
            }
            while (countone > width) {
                countone = (countone).wrapping_sub(width);
            }
            while (counttwo > width) {
                counttwo = (counttwo).wrapping_sub(width);
            }
            self.pL[((count).wrapping_add(width)) as usize] = {
                let __t = (((inputSampleL * 8388352_f64) + (((self.lasttempL) as f64) * feedback))
                    as i32);
                self.pL[(count) as usize] = __t;
                __t
            };
            self.pR[((count).wrapping_add(width)) as usize] = {
                let __t = (((inputSampleR * 8388352_f64) + (((self.lasttempR) as f64) * feedback))
                    as i32);
                self.pR[(count) as usize] = __t;
                __t
            };
            if (((self.pL[(countone) as usize] > 0) && (self.pL[(count) as usize] < 0))
                || ((self.pL[(countone) as usize] < 0) && (self.pL[(count) as usize] > 0)))
            {
                self.crossesL = self.crossesL.wrapping_add(1);
                self.realzeroesL = self.realzeroesL.wrapping_add(1);
                if (self.crossesL > 256) {
                    self.crossesL = 0;
                }
                if (self.realzeroesL > 256) {
                    self.realzeroesL = 256;
                }
                self.offsetL[(self.crossesL) as usize] = count;
                self.pastzeroL[(self.crossesL) as usize] = self.pL[(count) as usize];
                self.previousL[(self.crossesL) as usize] = self.pL[(countone) as usize];
                self.thirdL[(self.crossesL) as usize] = self.pL[(counttwo) as usize];
            }
            if (((self.pR[(countone) as usize] > 0) && (self.pR[(count) as usize] < 0))
                || ((self.pR[(countone) as usize] < 0) && (self.pR[(count) as usize] > 0)))
            {
                self.crossesR = self.crossesR.wrapping_add(1);
                self.realzeroesR = self.realzeroesR.wrapping_add(1);
                if (self.crossesR > 256) {
                    self.crossesR = 0;
                }
                if (self.realzeroesR > 256) {
                    self.realzeroesR = 256;
                }
                self.offsetR[(self.crossesR) as usize] = count;
                self.pastzeroR[(self.crossesR) as usize] = self.pR[(count) as usize];
                self.previousR[(self.crossesR) as usize] = self.pR[(countone) as usize];
                self.thirdR[(self.crossesR) as usize] = self.pR[(counttwo) as usize];
            }
            self.positionL -= speed;
            if (self.positionL > ((width) as f64)) {
                if (self.realzeroesL > 0) {
                    self.positionL = ((0) as f64);
                    let mut diff: f64 = 99999999_f64;
                    let mut best: i32 = 0;
                    let mut scan: i32 = 0;
                    {
                        scan = ((self.realzeroesL).wrapping_sub(1));
                        while (scan >= 0) {
                            let mut scanone: i32 = (scan).wrapping_add(self.crossesL);
                            if (scanone > 256) {
                                scanone = (scanone).wrapping_sub(256);
                            }
                            let mut howdiff: f64 = ((((((self.tempL)
                                .wrapping_sub(self.pastzeroL[(scanone) as usize]))
                            .wrapping_add(
                                ((self.lasttempL).wrapping_sub(self.previousL[(scanone) as usize])),
                            ))
                            .wrapping_add(
                                ((self.thirdtempL).wrapping_sub(self.thirdL[(scanone) as usize])),
                            ))
                            .wrapping_add(
                                ((self.fourthtempL).wrapping_sub(self.fourthL[(scanone) as usize])),
                            )) as f64);
                            howdiff -= (((scan) as f64) * bias);
                            if (howdiff < diff) {
                                diff = howdiff;
                                best = scanone;
                            }
                            scan = scan.wrapping_sub(1);
                        }
                    }
                    self.positionL = (((self.offsetL[(best) as usize])
                        .wrapping_sub(self.sincezerocrossL))
                        as f64);
                    self.crossesL = 0;
                    self.realzeroesL = 0;
                    self.splicingL = true;
                } else {
                    self.positionL -= ((width) as f64);
                    self.crossesL = 0;
                    self.realzeroesL = 0;
                    self.splicingL = true;
                }
            }
            if (self.positionL < ((0) as f64)) {
                if (self.realzeroesL > 0) {
                    self.positionL = ((0) as f64);
                    let mut diff: f64 = 99999999_f64;
                    let mut best: i32 = 0;
                    let mut scan: i32 = 0;
                    {
                        scan = ((self.realzeroesL).wrapping_sub(1));
                        while (scan >= 0) {
                            let mut scanone: i32 = (scan).wrapping_add(self.crossesL);
                            if (scanone > 256) {
                                scanone = (scanone).wrapping_sub(256);
                            }
                            let mut howdiff: f64 = ((((((self.tempL)
                                .wrapping_sub(self.pastzeroL[(scanone) as usize]))
                            .wrapping_add(
                                ((self.lasttempL).wrapping_sub(self.previousL[(scanone) as usize])),
                            ))
                            .wrapping_add(
                                ((self.thirdtempL).wrapping_sub(self.thirdL[(scanone) as usize])),
                            ))
                            .wrapping_add(
                                ((self.fourthtempL).wrapping_sub(self.fourthL[(scanone) as usize])),
                            )) as f64);
                            howdiff -= (((scan) as f64) * bias);
                            if (howdiff < diff) {
                                diff = howdiff;
                                best = scanone;
                            }
                            scan = scan.wrapping_sub(1);
                        }
                    }
                    self.positionL = (((self.offsetL[(best) as usize])
                        .wrapping_sub(self.sincezerocrossL))
                        as f64);
                    self.crossesL = 0;
                    self.realzeroesL = 0;
                    self.splicingL = true;
                } else {
                    self.positionL += ((width) as f64);
                    self.crossesL = 0;
                    self.realzeroesL = 0;
                    self.splicingL = true;
                }
            }
            self.positionR -= speed;
            if (self.positionR > ((width) as f64)) {
                if (self.realzeroesR > 0) {
                    self.positionR = ((0) as f64);
                    let mut diff: f64 = 99999999_f64;
                    let mut best: i32 = 0;
                    let mut scan: i32 = 0;
                    {
                        scan = ((self.realzeroesR).wrapping_sub(1));
                        while (scan >= 0) {
                            let mut scanone: i32 = (scan).wrapping_add(self.crossesR);
                            if (scanone > 256) {
                                scanone = (scanone).wrapping_sub(256);
                            }
                            let mut howdiff: f64 = ((((((self.tempR)
                                .wrapping_sub(self.pastzeroR[(scanone) as usize]))
                            .wrapping_add(
                                ((self.lasttempR).wrapping_sub(self.previousR[(scanone) as usize])),
                            ))
                            .wrapping_add(
                                ((self.thirdtempR).wrapping_sub(self.thirdR[(scanone) as usize])),
                            ))
                            .wrapping_add(
                                ((self.fourthtempR).wrapping_sub(self.fourthR[(scanone) as usize])),
                            )) as f64);
                            howdiff -= (((scan) as f64) * bias);
                            if (howdiff < diff) {
                                diff = howdiff;
                                best = scanone;
                            }
                            scan = scan.wrapping_sub(1);
                        }
                    }
                    self.positionR = (((self.offsetR[(best) as usize])
                        .wrapping_sub(self.sincezerocrossR))
                        as f64);
                    self.crossesR = 0;
                    self.realzeroesR = 0;
                    self.splicingR = true;
                } else {
                    self.positionR -= ((width) as f64);
                    self.crossesR = 0;
                    self.realzeroesR = 0;
                    self.splicingR = true;
                }
            }
            if (self.positionR < ((0) as f64)) {
                if (self.realzeroesR > 0) {
                    self.positionR = ((0) as f64);
                    let mut diff: f64 = 99999999_f64;
                    let mut best: i32 = 0;
                    let mut scan: i32 = 0;
                    {
                        scan = ((self.realzeroesR).wrapping_sub(1));
                        while (scan >= 0) {
                            let mut scanone: i32 = (scan).wrapping_add(self.crossesR);
                            if (scanone > 256) {
                                scanone = (scanone).wrapping_sub(256);
                            }
                            let mut howdiff: f64 = ((((((self.tempR)
                                .wrapping_sub(self.pastzeroR[(scanone) as usize]))
                            .wrapping_add(
                                ((self.lasttempR).wrapping_sub(self.previousR[(scanone) as usize])),
                            ))
                            .wrapping_add(
                                ((self.thirdtempR).wrapping_sub(self.thirdR[(scanone) as usize])),
                            ))
                            .wrapping_add(
                                ((self.fourthtempR).wrapping_sub(self.fourthR[(scanone) as usize])),
                            )) as f64);
                            howdiff -= (((scan) as f64) * bias);
                            if (howdiff < diff) {
                                diff = howdiff;
                                best = scanone;
                            }
                            scan = scan.wrapping_sub(1);
                        }
                    }
                    self.positionR = (((self.offsetR[(best) as usize])
                        .wrapping_sub(self.sincezerocrossR))
                        as f64);
                    self.crossesR = 0;
                    self.realzeroesR = 0;
                    self.splicingR = true;
                } else {
                    self.positionR += ((width) as f64);
                    self.crossesR = 0;
                    self.realzeroesR = 0;
                    self.splicingR = true;
                }
            }
            count = (self.gcount).wrapping_sub(((floor(self.positionL)) as i32));
            countone = (count).wrapping_add(1);
            counttwo = (count).wrapping_add(2);
            while (count < 0) {
                count = (count).wrapping_add(width);
            }
            while (countone < 0) {
                countone = (countone).wrapping_add(width);
            }
            while (counttwo < 0) {
                counttwo = (counttwo).wrapping_add(width);
            }
            while (count > width) {
                count = (count).wrapping_sub(width);
            }
            while (countone > width) {
                countone = (countone).wrapping_sub(width);
            }
            while (counttwo > width) {
                counttwo = (counttwo).wrapping_sub(width);
            }
            self.tempL = 0;
            self.tempL = (self.tempL).wrapping_add(
                ((((self.pL[(count) as usize]) as f64)
                    * (((1) as f64) - (self.positionL - floor(self.positionL))))
                    as i32),
            );
            self.tempL = (self.tempL).wrapping_add(self.pL[((count).wrapping_add(1)) as usize]);
            self.tempL = (self.tempL).wrapping_add(
                ((((self.pL[((count).wrapping_add(2)) as usize]) as f64)
                    * (self.positionL - floor(self.positionL))) as i32),
            );
            self.tempL = (self.tempL).wrapping_sub(
                ((((self.pL[(count) as usize])
                    .wrapping_sub(self.pL[((count).wrapping_add(1)) as usize]))
                .wrapping_sub(
                    ((self.pL[((count).wrapping_add(1)) as usize])
                        .wrapping_sub(self.pL[((count).wrapping_add(2)) as usize])),
                )) / 50),
            );
            self.tempL /= 2;
            if ((((self.tempL).wrapping_abs()) as f64) > 8388352_f64) {
                self.tempL = ((self.lasttempL)
                    .wrapping_add(((self.lasttempL).wrapping_sub(self.thirdtempL))));
            }
            self.sincezerocrossL = self.sincezerocrossL.wrapping_add(1);
            if ((self.sincezerocrossL < 0) || (self.sincezerocrossL > width)) {
                self.sincezerocrossL = 0;
            }
            if self.splicingL {
                self.tempL = (((self.tempL).wrapping_add(
                    ((self.lasttempL)
                        .wrapping_add(((self.lasttempL).wrapping_sub(self.thirdtempL)))),
                )) / 2);
                self.splicingL = false;
            }
            if (((self.lasttempL > 0) && (self.tempL < 0))
                || ((self.lasttempL < 0) && (self.tempL > 0)))
            {
                self.sincezerocrossL = 0;
            }
            count = (self.gcount).wrapping_sub(((floor(self.positionR)) as i32));
            countone = (count).wrapping_add(1);
            counttwo = (count).wrapping_add(2);
            while (count < 0) {
                count = (count).wrapping_add(width);
            }
            while (countone < 0) {
                countone = (countone).wrapping_add(width);
            }
            while (counttwo < 0) {
                counttwo = (counttwo).wrapping_add(width);
            }
            while (count > width) {
                count = (count).wrapping_sub(width);
            }
            while (countone > width) {
                countone = (countone).wrapping_sub(width);
            }
            while (counttwo > width) {
                counttwo = (counttwo).wrapping_sub(width);
            }
            self.tempR = 0;
            self.tempR = (self.tempR).wrapping_add(
                ((((self.pR[(count) as usize]) as f64)
                    * (((1) as f64) - (self.positionR - floor(self.positionR))))
                    as i32),
            );
            self.tempR = (self.tempR).wrapping_add(self.pR[((count).wrapping_add(1)) as usize]);
            self.tempR = (self.tempR).wrapping_add(
                ((((self.pR[((count).wrapping_add(2)) as usize]) as f64)
                    * (self.positionR - floor(self.positionR))) as i32),
            );
            self.tempR = (self.tempR).wrapping_sub(
                ((((self.pR[(count) as usize])
                    .wrapping_sub(self.pR[((count).wrapping_add(1)) as usize]))
                .wrapping_sub(
                    ((self.pR[((count).wrapping_add(1)) as usize])
                        .wrapping_sub(self.pR[((count).wrapping_add(2)) as usize])),
                )) / 50),
            );
            self.tempR /= 2;
            if ((((self.tempR).wrapping_abs()) as f64) > 8388352_f64) {
                self.tempR = ((self.lasttempR)
                    .wrapping_add(((self.lasttempR).wrapping_sub(self.thirdtempR))));
            }
            self.sincezerocrossR = self.sincezerocrossR.wrapping_add(1);
            if ((self.sincezerocrossR < 0) || (self.sincezerocrossR > width)) {
                self.sincezerocrossR = 0;
            }
            if self.splicingR {
                self.tempR = (((self.tempR).wrapping_add(
                    ((self.lasttempR)
                        .wrapping_add(((self.lasttempR).wrapping_sub(self.thirdtempR)))),
                )) / 2);
                self.splicingR = false;
            }
            if (((self.lasttempR > 0) && (self.tempR < 0))
                || ((self.lasttempR < 0) && (self.tempR > 0)))
            {
                self.sincezerocrossR = 0;
            }
            self.fourthtempL = self.thirdtempL;
            self.thirdtempL = self.lasttempL;
            self.lasttempL = self.tempL;
            self.fourthtempR = self.thirdtempR;
            self.thirdtempR = self.lasttempR;
            self.lasttempR = self.tempR;
            inputSampleL = ((drySampleL * (((1) as f64) - wet))
                + ((((self.tempL) as f64) / (8388352_f64)) * wet));
            if (inputSampleL > 4_f64) {
                inputSampleL = 4_f64;
            }
            if (inputSampleL < (-4_f64)) {
                inputSampleL = (-4_f64);
            }
            inputSampleR = ((drySampleR * (((1) as f64) - wet))
                + ((((self.tempR) as f64) / (8388352_f64)) * wet));
            if (inputSampleR > 4_f64) {
                inputSampleR = 4_f64;
            }
            if (inputSampleR < (-4_f64)) {
                inputSampleR = (-4_f64);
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
