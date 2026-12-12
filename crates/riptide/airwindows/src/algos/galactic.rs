// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Galactic: port of `libs/airwindows/src/{Galactic.h, Galactic.cpp, GalacticProc.cpp}` as shipped in Surge XT.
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

pub struct Galactic {
    pub base: AwBase,
    iirAL: f64,
    iirBL: f64,
    aIL: Vec<f64>,
    aJL: Vec<f64>,
    aKL: Vec<f64>,
    aLL: Vec<f64>,
    aAL: Vec<f64>,
    aBL: Vec<f64>,
    aCL: Vec<f64>,
    aDL: Vec<f64>,
    aEL: Vec<f64>,
    aFL: Vec<f64>,
    aGL: Vec<f64>,
    aHL: Vec<f64>,
    aML: Vec<f64>,
    aMR: Vec<f64>,
    vibML: f64,
    vibMR: f64,
    depthM: f64,
    oldfpd: f64,
    feedbackAL: f64,
    feedbackBL: f64,
    feedbackCL: f64,
    feedbackDL: f64,
    lastRefL: [f64; 7],
    thunderL: f64,
    iirAR: f64,
    iirBR: f64,
    aIR: Vec<f64>,
    aJR: Vec<f64>,
    aKR: Vec<f64>,
    aLR: Vec<f64>,
    aAR: Vec<f64>,
    aBR: Vec<f64>,
    aCR: Vec<f64>,
    aDR: Vec<f64>,
    aER: Vec<f64>,
    aFR: Vec<f64>,
    aGR: Vec<f64>,
    aHR: Vec<f64>,
    feedbackAR: f64,
    feedbackBR: f64,
    feedbackCR: f64,
    feedbackDR: f64,
    lastRefR: [f64; 7],
    thunderR: f64,
    countA: i32,
    delayA: i32,
    countB: i32,
    delayB: i32,
    countC: i32,
    delayC: i32,
    countD: i32,
    delayD: i32,
    countE: i32,
    delayE: i32,
    countF: i32,
    delayF: i32,
    countG: i32,
    delayG: i32,
    countH: i32,
    delayH: i32,
    countI: i32,
    delayI: i32,
    countJ: i32,
    delayJ: i32,
    countK: i32,
    delayK: i32,
    countL: i32,
    delayL: i32,
    countM: i32,
    delayM: i32,
    cycle: i32,
    vibM: f64,
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
}

impl Galactic {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Galactic {
            base: AwBase::new(5),
            iirAL: 0.0,
            iirBL: 0.0,
            aIL: vec![0.0; 6480],
            aJL: vec![0.0; 3660],
            aKL: vec![0.0; 1720],
            aLL: vec![0.0; 680],
            aAL: vec![0.0; 9700],
            aBL: vec![0.0; 6000],
            aCL: vec![0.0; 2320],
            aDL: vec![0.0; 940],
            aEL: vec![0.0; 15220],
            aFL: vec![0.0; 8460],
            aGL: vec![0.0; 4540],
            aHL: vec![0.0; 3200],
            aML: vec![0.0; 3111],
            aMR: vec![0.0; 3111],
            vibML: 0.0,
            vibMR: 0.0,
            depthM: 0.0,
            oldfpd: 0.0,
            feedbackAL: 0.0,
            feedbackBL: 0.0,
            feedbackCL: 0.0,
            feedbackDL: 0.0,
            lastRefL: [0.0; 7],
            thunderL: 0.0,
            iirAR: 0.0,
            iirBR: 0.0,
            aIR: vec![0.0; 6480],
            aJR: vec![0.0; 3660],
            aKR: vec![0.0; 1720],
            aLR: vec![0.0; 680],
            aAR: vec![0.0; 9700],
            aBR: vec![0.0; 6000],
            aCR: vec![0.0; 2320],
            aDR: vec![0.0; 940],
            aER: vec![0.0; 15220],
            aFR: vec![0.0; 8460],
            aGR: vec![0.0; 4540],
            aHR: vec![0.0; 3200],
            feedbackAR: 0.0,
            feedbackBR: 0.0,
            feedbackCR: 0.0,
            feedbackDR: 0.0,
            lastRefR: [0.0; 7],
            thunderR: 0.0,
            countA: 0,
            delayA: 0,
            countB: 0,
            delayB: 0,
            countC: 0,
            delayC: 0,
            countD: 0,
            delayD: 0,
            countE: 0,
            delayE: 0,
            countF: 0,
            delayF: 0,
            countG: 0,
            delayG: 0,
            countH: 0,
            delayH: 0,
            countI: 0,
            delayI: 0,
            countJ: 0,
            delayJ: 0,
            countK: 0,
            delayK: 0,
            countL: 0,
            delayL: 0,
            countM: 0,
            delayM: 0,
            cycle: 0,
            vibM: 0.0,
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
        self.A = ((0.5_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((1_f64) as f32);
        self.E = ((1_f64) as f32);
        self.iirAL = 0_f64;
        self.iirAR = 0_f64;
        self.iirBL = 0_f64;
        self.iirBR = 0_f64;
        {
            let mut count: i32 = 0;
            while (count < 6479) {
                self.aIL[(count) as usize] = 0_f64;
                self.aIR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 3659) {
                self.aJL[(count) as usize] = 0_f64;
                self.aJR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 1719) {
                self.aKL[(count) as usize] = 0_f64;
                self.aKR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 679) {
                self.aLL[(count) as usize] = 0_f64;
                self.aLR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 9699) {
                self.aAL[(count) as usize] = 0_f64;
                self.aAR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 5999) {
                self.aBL[(count) as usize] = 0_f64;
                self.aBR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 2319) {
                self.aCL[(count) as usize] = 0_f64;
                self.aCR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 939) {
                self.aDL[(count) as usize] = 0_f64;
                self.aDR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 15219) {
                self.aEL[(count) as usize] = 0_f64;
                self.aER[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 8459) {
                self.aFL[(count) as usize] = 0_f64;
                self.aFR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 4539) {
                self.aGL[(count) as usize] = 0_f64;
                self.aGR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 3199) {
                self.aHL[(count) as usize] = 0_f64;
                self.aHR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 3110) {
                self.aML[(count) as usize] = {
                    let __t = 0_f64;
                    self.aMR[(count) as usize] = __t;
                    __t
                };
                count = count.wrapping_add(1);
            }
        }
        self.feedbackAL = 0_f64;
        self.feedbackAR = 0_f64;
        self.feedbackBL = 0_f64;
        self.feedbackBR = 0_f64;
        self.feedbackCL = 0_f64;
        self.feedbackCR = 0_f64;
        self.feedbackDL = 0_f64;
        self.feedbackDR = 0_f64;
        {
            let mut count: i32 = 0;
            while (count < 6) {
                self.lastRefL[(count) as usize] = 0_f64;
                self.lastRefR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        self.thunderL = ((0) as f64);
        self.thunderR = ((0) as f64);
        self.countI = 1;
        self.countJ = 1;
        self.countK = 1;
        self.countL = 1;
        self.countA = 1;
        self.countB = 1;
        self.countC = 1;
        self.countD = 1;
        self.countE = 1;
        self.countF = 1;
        self.countG = 1;
        self.countH = 1;
        self.countM = 1;
        self.cycle = 0;
        self.vibM = 3_f64;
        self.oldfpd = 429496.72950000002_f64;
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

impl AirWin for Galactic {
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
                    vst_strncpy(text, "Replace");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Brightness");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Modulation");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Size");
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
        let mut regen: f64 = (0.0625_f64 + ((1_f64 - ((self.A) as f64)) * 0.0625_f64));
        let mut attenuate: f64 = ((1_f64 - (regen / 0.125_f64)) * 1.333_f64);
        let mut lowpass: f64 = (pow(
            (1.0000100000000001_f64 - (1_f64 - ((self.B) as f64))),
            2_f64,
        ) / sqrt(overallscale));
        let mut drift: f64 = (pow(((self.C) as f64), ((3) as f64)) * 0.001_f64);
        let mut size: f64 = ((((self.D) as f64) * 1.77_f64) + 0.10000000000000001_f64);
        let mut wet: f64 = (1_f64 - (pow((1_f64 - ((self.E) as f64)), ((3) as f64))));
        self.delayI = ((3407_f64 * size) as i32);
        self.delayJ = ((1823_f64 * size) as i32);
        self.delayK = ((859_f64 * size) as i32);
        self.delayL = ((331_f64 * size) as i32);
        self.delayA = ((4801_f64 * size) as i32);
        self.delayB = ((2909_f64 * size) as i32);
        self.delayC = ((1153_f64 * size) as i32);
        self.delayD = ((461_f64 * size) as i32);
        self.delayE = ((7607_f64 * size) as i32);
        self.delayF = ((4217_f64 * size) as i32);
        self.delayG = ((2269_f64 * size) as i32);
        self.delayH = ((1597_f64 * size) as i32);
        self.delayM = 256;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            self.vibM += (self.oldfpd * drift);
            if (self.vibM > (3.1415926535897931_f64 * 2_f64)) {
                self.vibM = 0_f64;
                self.oldfpd =
                    (0.42949672950000001_f64 + (((self.fpdL) as f64) * 6.1799999999999996E-11_f64));
            }
            self.aML[(self.countM) as usize] = (inputSampleL * attenuate);
            self.aMR[(self.countM) as usize] = (inputSampleR * attenuate);
            self.countM = self.countM.wrapping_add(1);
            if ((self.countM < 0) || (self.countM > self.delayM)) {
                self.countM = 0;
            }
            let mut offsetML: f64 = ((sin(self.vibM) + 1_f64) * ((127) as f64));
            let mut offsetMR: f64 =
                ((sin((self.vibM + (3.1415926535897931_f64 / 2_f64))) + 1_f64) * ((127) as f64));
            let mut workingML: i32 = ((((self.countM) as f64) + offsetML) as i32);
            let mut workingMR: i32 = ((((self.countM) as f64) + offsetMR) as i32);
            let mut interpolML: f64 = (self.aML[((workingML).wrapping_sub(
                (if (workingML > self.delayM) {
                    (self.delayM).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetML - floor(offsetML))));
            interpolML += (self.aML[(((workingML).wrapping_add(1)).wrapping_sub(
                (if ((workingML).wrapping_add(1) > self.delayM) {
                    (self.delayM).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetML - floor(offsetML)));
            let mut interpolMR: f64 = (self.aMR[((workingMR).wrapping_sub(
                (if (workingMR > self.delayM) {
                    (self.delayM).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (((1) as f64) - (offsetMR - floor(offsetMR))));
            interpolMR += (self.aMR[(((workingMR).wrapping_add(1)).wrapping_sub(
                (if ((workingMR).wrapping_add(1) > self.delayM) {
                    (self.delayM).wrapping_add(1)
                } else {
                    0
                }),
            )) as usize]
                * (offsetMR - floor(offsetMR)));
            inputSampleL = interpolML;
            inputSampleR = interpolMR;
            if (fabs(self.iirAL) < 1.18E-37_f64) {
                self.iirAL = 0_f64;
            }
            self.iirAL = ((self.iirAL * (1_f64 - lowpass)) + (inputSampleL * lowpass));
            inputSampleL = self.iirAL;
            if (fabs(self.iirAR) < 1.18E-37_f64) {
                self.iirAR = 0_f64;
            }
            self.iirAR = ((self.iirAR * (1_f64 - lowpass)) + (inputSampleR * lowpass));
            inputSampleR = self.iirAR;
            self.cycle = self.cycle.wrapping_add(1);
            if (self.cycle == cycleEnd) {
                self.aIL[(self.countI) as usize] = (inputSampleL + (self.feedbackAR * regen));
                self.aJL[(self.countJ) as usize] = (inputSampleL + (self.feedbackBR * regen));
                self.aKL[(self.countK) as usize] = (inputSampleL + (self.feedbackCR * regen));
                self.aLL[(self.countL) as usize] = (inputSampleL + (self.feedbackDR * regen));
                self.aIR[(self.countI) as usize] = (inputSampleR + (self.feedbackAL * regen));
                self.aJR[(self.countJ) as usize] = (inputSampleR + (self.feedbackBL * regen));
                self.aKR[(self.countK) as usize] = (inputSampleR + (self.feedbackCL * regen));
                self.aLR[(self.countL) as usize] = (inputSampleR + (self.feedbackDL * regen));
                self.countI = self.countI.wrapping_add(1);
                if ((self.countI < 0) || (self.countI > self.delayI)) {
                    self.countI = 0;
                }
                self.countJ = self.countJ.wrapping_add(1);
                if ((self.countJ < 0) || (self.countJ > self.delayJ)) {
                    self.countJ = 0;
                }
                self.countK = self.countK.wrapping_add(1);
                if ((self.countK < 0) || (self.countK > self.delayK)) {
                    self.countK = 0;
                }
                self.countL = self.countL.wrapping_add(1);
                if ((self.countL < 0) || (self.countL > self.delayL)) {
                    self.countL = 0;
                }
                let mut outIL: f64 = self.aIL[((self.countI).wrapping_sub(
                    (if (self.countI > self.delayI) {
                        (self.delayI).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outJL: f64 = self.aJL[((self.countJ).wrapping_sub(
                    (if (self.countJ > self.delayJ) {
                        (self.delayJ).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outKL: f64 = self.aKL[((self.countK).wrapping_sub(
                    (if (self.countK > self.delayK) {
                        (self.delayK).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outLL: f64 = self.aLL[((self.countL).wrapping_sub(
                    (if (self.countL > self.delayL) {
                        (self.delayL).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outIR: f64 = self.aIR[((self.countI).wrapping_sub(
                    (if (self.countI > self.delayI) {
                        (self.delayI).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outJR: f64 = self.aJR[((self.countJ).wrapping_sub(
                    (if (self.countJ > self.delayJ) {
                        (self.delayJ).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outKR: f64 = self.aKR[((self.countK).wrapping_sub(
                    (if (self.countK > self.delayK) {
                        (self.delayK).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outLR: f64 = self.aLR[((self.countL).wrapping_sub(
                    (if (self.countL > self.delayL) {
                        (self.delayL).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                self.aAL[(self.countA) as usize] = (outIL - ((outJL + outKL) + outLL));
                self.aBL[(self.countB) as usize] = (outJL - ((outIL + outKL) + outLL));
                self.aCL[(self.countC) as usize] = (outKL - ((outIL + outJL) + outLL));
                self.aDL[(self.countD) as usize] = (outLL - ((outIL + outJL) + outKL));
                self.aAR[(self.countA) as usize] = (outIR - ((outJR + outKR) + outLR));
                self.aBR[(self.countB) as usize] = (outJR - ((outIR + outKR) + outLR));
                self.aCR[(self.countC) as usize] = (outKR - ((outIR + outJR) + outLR));
                self.aDR[(self.countD) as usize] = (outLR - ((outIR + outJR) + outKR));
                self.countA = self.countA.wrapping_add(1);
                if ((self.countA < 0) || (self.countA > self.delayA)) {
                    self.countA = 0;
                }
                self.countB = self.countB.wrapping_add(1);
                if ((self.countB < 0) || (self.countB > self.delayB)) {
                    self.countB = 0;
                }
                self.countC = self.countC.wrapping_add(1);
                if ((self.countC < 0) || (self.countC > self.delayC)) {
                    self.countC = 0;
                }
                self.countD = self.countD.wrapping_add(1);
                if ((self.countD < 0) || (self.countD > self.delayD)) {
                    self.countD = 0;
                }
                let mut outAL: f64 = self.aAL[((self.countA).wrapping_sub(
                    (if (self.countA > self.delayA) {
                        (self.delayA).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outBL: f64 = self.aBL[((self.countB).wrapping_sub(
                    (if (self.countB > self.delayB) {
                        (self.delayB).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outCL: f64 = self.aCL[((self.countC).wrapping_sub(
                    (if (self.countC > self.delayC) {
                        (self.delayC).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outDL: f64 = self.aDL[((self.countD).wrapping_sub(
                    (if (self.countD > self.delayD) {
                        (self.delayD).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outAR: f64 = self.aAR[((self.countA).wrapping_sub(
                    (if (self.countA > self.delayA) {
                        (self.delayA).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outBR: f64 = self.aBR[((self.countB).wrapping_sub(
                    (if (self.countB > self.delayB) {
                        (self.delayB).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outCR: f64 = self.aCR[((self.countC).wrapping_sub(
                    (if (self.countC > self.delayC) {
                        (self.delayC).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outDR: f64 = self.aDR[((self.countD).wrapping_sub(
                    (if (self.countD > self.delayD) {
                        (self.delayD).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                self.aEL[(self.countE) as usize] = (outAL - ((outBL + outCL) + outDL));
                self.aFL[(self.countF) as usize] = (outBL - ((outAL + outCL) + outDL));
                self.aGL[(self.countG) as usize] = (outCL - ((outAL + outBL) + outDL));
                self.aHL[(self.countH) as usize] = (outDL - ((outAL + outBL) + outCL));
                self.aER[(self.countE) as usize] = (outAR - ((outBR + outCR) + outDR));
                self.aFR[(self.countF) as usize] = (outBR - ((outAR + outCR) + outDR));
                self.aGR[(self.countG) as usize] = (outCR - ((outAR + outBR) + outDR));
                self.aHR[(self.countH) as usize] = (outDR - ((outAR + outBR) + outCR));
                self.countE = self.countE.wrapping_add(1);
                if ((self.countE < 0) || (self.countE > self.delayE)) {
                    self.countE = 0;
                }
                self.countF = self.countF.wrapping_add(1);
                if ((self.countF < 0) || (self.countF > self.delayF)) {
                    self.countF = 0;
                }
                self.countG = self.countG.wrapping_add(1);
                if ((self.countG < 0) || (self.countG > self.delayG)) {
                    self.countG = 0;
                }
                self.countH = self.countH.wrapping_add(1);
                if ((self.countH < 0) || (self.countH > self.delayH)) {
                    self.countH = 0;
                }
                let mut outEL: f64 = self.aEL[((self.countE).wrapping_sub(
                    (if (self.countE > self.delayE) {
                        (self.delayE).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outFL: f64 = self.aFL[((self.countF).wrapping_sub(
                    (if (self.countF > self.delayF) {
                        (self.delayF).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outGL: f64 = self.aGL[((self.countG).wrapping_sub(
                    (if (self.countG > self.delayG) {
                        (self.delayG).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outHL: f64 = self.aHL[((self.countH).wrapping_sub(
                    (if (self.countH > self.delayH) {
                        (self.delayH).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outER: f64 = self.aER[((self.countE).wrapping_sub(
                    (if (self.countE > self.delayE) {
                        (self.delayE).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outFR: f64 = self.aFR[((self.countF).wrapping_sub(
                    (if (self.countF > self.delayF) {
                        (self.delayF).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outGR: f64 = self.aGR[((self.countG).wrapping_sub(
                    (if (self.countG > self.delayG) {
                        (self.delayG).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                let mut outHR: f64 = self.aHR[((self.countH).wrapping_sub(
                    (if (self.countH > self.delayH) {
                        (self.delayH).wrapping_add(1)
                    } else {
                        0
                    }),
                )) as usize];
                self.feedbackAL = (outEL - ((outFL + outGL) + outHL));
                self.feedbackBL = (outFL - ((outEL + outGL) + outHL));
                self.feedbackCL = (outGL - ((outEL + outFL) + outHL));
                self.feedbackDL = (outHL - ((outEL + outFL) + outGL));
                self.feedbackAR = (outER - ((outFR + outGR) + outHR));
                self.feedbackBR = (outFR - ((outER + outGR) + outHR));
                self.feedbackCR = (outGR - ((outER + outFR) + outHR));
                self.feedbackDR = (outHR - ((outER + outFR) + outGR));
                inputSampleL = ((((outEL + outFL) + outGL) + outHL) / 8_f64);
                inputSampleR = ((((outER + outFR) + outGR) + outHR) / 8_f64);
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
            if (fabs(self.iirBL) < 1.18E-37_f64) {
                self.iirBL = 0_f64;
            }
            self.iirBL = ((self.iirBL * (1_f64 - lowpass)) + (inputSampleL * lowpass));
            inputSampleL = self.iirBL;
            if (fabs(self.iirBR) < 1.18E-37_f64) {
                self.iirBR = 0_f64;
            }
            self.iirBR = ((self.iirBR * (1_f64 - lowpass)) + (inputSampleR * lowpass));
            inputSampleR = self.iirBR;
            if (wet < 1_f64) {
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
