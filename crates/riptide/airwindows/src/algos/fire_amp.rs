// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows FireAmp: port of `libs/airwindows/src/{FireAmp.h, FireAmp.cpp, FireAmpProc.cpp}` as shipped in Surge XT.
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

pub struct FireAmp {
    pub base: AwBase,
    lastSampleL: f64,
    storeSampleL: f64,
    smoothAL: f64,
    smoothBL: f64,
    smoothCL: f64,
    smoothDL: f64,
    smoothEL: f64,
    smoothFL: f64,
    smoothGL: f64,
    smoothHL: f64,
    smoothIL: f64,
    smoothJL: f64,
    smoothKL: f64,
    smoothLL: f64,
    iirSampleAL: f64,
    iirSampleBL: f64,
    iirSampleCL: f64,
    iirSampleDL: f64,
    iirSampleEL: f64,
    iirSampleFL: f64,
    iirSampleGL: f64,
    iirSampleHL: f64,
    iirSampleIL: f64,
    iirSampleJL: f64,
    iirSampleKL: f64,
    iirSampleLL: f64,
    iirLowpassL: f64,
    iirSpkAL: f64,
    iirSpkBL: f64,
    iirSubL: f64,
    OddL: Vec<f64>,
    EvenL: Vec<f64>,
    lastSampleR: f64,
    storeSampleR: f64,
    smoothAR: f64,
    smoothBR: f64,
    smoothCR: f64,
    smoothDR: f64,
    smoothER: f64,
    smoothFR: f64,
    smoothGR: f64,
    smoothHR: f64,
    smoothIR: f64,
    smoothJR: f64,
    smoothKR: f64,
    smoothLR: f64,
    iirSampleAR: f64,
    iirSampleBR: f64,
    iirSampleCR: f64,
    iirSampleDR: f64,
    iirSampleER: f64,
    iirSampleFR: f64,
    iirSampleGR: f64,
    iirSampleHR: f64,
    iirSampleIR: f64,
    iirSampleJR: f64,
    iirSampleKR: f64,
    iirSampleLR: f64,
    iirLowpassR: f64,
    iirSpkAR: f64,
    iirSpkBR: f64,
    iirSubR: f64,
    OddR: Vec<f64>,
    EvenR: Vec<f64>,
    flip: bool,
    count: i32,
    bL: [f64; 90],
    lastCabSampleL: f64,
    smoothCabAL: f64,
    smoothCabBL: f64,
    bR: [f64; 90],
    lastCabSampleR: f64,
    smoothCabAR: f64,
    smoothCabBR: f64,
    lastRefL: [f64; 10],
    lastRefR: [f64; 10],
    cycle: i32,
    fixA: [f64; 11],
    fixB: [f64; 11],
    fixC: [f64; 11],
    fixD: [f64; 11],
    fixE: [f64; 11],
    fixF: [f64; 11],
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl FireAmp {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(FireAmp {
            base: AwBase::new(4),
            lastSampleL: 0.0,
            storeSampleL: 0.0,
            smoothAL: 0.0,
            smoothBL: 0.0,
            smoothCL: 0.0,
            smoothDL: 0.0,
            smoothEL: 0.0,
            smoothFL: 0.0,
            smoothGL: 0.0,
            smoothHL: 0.0,
            smoothIL: 0.0,
            smoothJL: 0.0,
            smoothKL: 0.0,
            smoothLL: 0.0,
            iirSampleAL: 0.0,
            iirSampleBL: 0.0,
            iirSampleCL: 0.0,
            iirSampleDL: 0.0,
            iirSampleEL: 0.0,
            iirSampleFL: 0.0,
            iirSampleGL: 0.0,
            iirSampleHL: 0.0,
            iirSampleIL: 0.0,
            iirSampleJL: 0.0,
            iirSampleKL: 0.0,
            iirSampleLL: 0.0,
            iirLowpassL: 0.0,
            iirSpkAL: 0.0,
            iirSpkBL: 0.0,
            iirSubL: 0.0,
            OddL: vec![0.0; 257],
            EvenL: vec![0.0; 257],
            lastSampleR: 0.0,
            storeSampleR: 0.0,
            smoothAR: 0.0,
            smoothBR: 0.0,
            smoothCR: 0.0,
            smoothDR: 0.0,
            smoothER: 0.0,
            smoothFR: 0.0,
            smoothGR: 0.0,
            smoothHR: 0.0,
            smoothIR: 0.0,
            smoothJR: 0.0,
            smoothKR: 0.0,
            smoothLR: 0.0,
            iirSampleAR: 0.0,
            iirSampleBR: 0.0,
            iirSampleCR: 0.0,
            iirSampleDR: 0.0,
            iirSampleER: 0.0,
            iirSampleFR: 0.0,
            iirSampleGR: 0.0,
            iirSampleHR: 0.0,
            iirSampleIR: 0.0,
            iirSampleJR: 0.0,
            iirSampleKR: 0.0,
            iirSampleLR: 0.0,
            iirLowpassR: 0.0,
            iirSpkAR: 0.0,
            iirSpkBR: 0.0,
            iirSubR: 0.0,
            OddR: vec![0.0; 257],
            EvenR: vec![0.0; 257],
            flip: false,
            count: 0,
            bL: [0.0; 90],
            lastCabSampleL: 0.0,
            smoothCabAL: 0.0,
            smoothCabBL: 0.0,
            bR: [0.0; 90],
            lastCabSampleR: 0.0,
            smoothCabAR: 0.0,
            smoothCabBR: 0.0,
            lastRefL: [0.0; 10],
            lastRefR: [0.0; 10],
            cycle: 0,
            fixA: [0.0; 11],
            fixB: [0.0; 11],
            fixC: [0.0; 11],
            fixD: [0.0; 11],
            fixE: [0.0; 11],
            fixF: [0.0; 11],
            fpdL: 0,
            fpdR: 0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.5_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((1_f64) as f32);
        self.lastSampleL = 0_f64;
        self.storeSampleL = 0_f64;
        self.smoothAL = 0_f64;
        self.smoothBL = 0_f64;
        self.smoothCL = 0_f64;
        self.smoothDL = 0_f64;
        self.smoothEL = 0_f64;
        self.smoothFL = 0_f64;
        self.smoothGL = 0_f64;
        self.smoothHL = 0_f64;
        self.smoothIL = 0_f64;
        self.smoothJL = 0_f64;
        self.smoothKL = 0_f64;
        self.smoothLL = 0_f64;
        self.iirSampleAL = 0_f64;
        self.iirSampleBL = 0_f64;
        self.iirSampleCL = 0_f64;
        self.iirSampleDL = 0_f64;
        self.iirSampleEL = 0_f64;
        self.iirSampleFL = 0_f64;
        self.iirSampleGL = 0_f64;
        self.iirSampleHL = 0_f64;
        self.iirSampleIL = 0_f64;
        self.iirSampleJL = 0_f64;
        self.iirSampleKL = 0_f64;
        self.iirSampleLL = 0_f64;
        self.iirLowpassL = 0_f64;
        self.iirSpkAL = 0_f64;
        self.iirSpkBL = 0_f64;
        self.iirSubL = 0_f64;
        self.lastSampleR = 0_f64;
        self.storeSampleR = 0_f64;
        self.smoothAR = 0_f64;
        self.smoothBR = 0_f64;
        self.smoothCR = 0_f64;
        self.smoothDR = 0_f64;
        self.smoothER = 0_f64;
        self.smoothFR = 0_f64;
        self.smoothGR = 0_f64;
        self.smoothHR = 0_f64;
        self.smoothIR = 0_f64;
        self.smoothJR = 0_f64;
        self.smoothKR = 0_f64;
        self.smoothLR = 0_f64;
        self.iirSampleAR = 0_f64;
        self.iirSampleBR = 0_f64;
        self.iirSampleCR = 0_f64;
        self.iirSampleDR = 0_f64;
        self.iirSampleER = 0_f64;
        self.iirSampleFR = 0_f64;
        self.iirSampleGR = 0_f64;
        self.iirSampleHR = 0_f64;
        self.iirSampleIR = 0_f64;
        self.iirSampleJR = 0_f64;
        self.iirSampleKR = 0_f64;
        self.iirSampleLR = 0_f64;
        self.iirLowpassR = 0_f64;
        self.iirSpkAR = 0_f64;
        self.iirSpkBR = 0_f64;
        self.iirSubR = 0_f64;
        {
            let mut fcount: i32 = 0;
            while (fcount < 257) {
                self.OddL[(fcount) as usize] = 0_f64;
                self.EvenL[(fcount) as usize] = 0_f64;
                self.OddR[(fcount) as usize] = 0_f64;
                self.EvenR[(fcount) as usize] = 0_f64;
                fcount = fcount.wrapping_add(1);
            }
        }
        self.count = 0;
        self.flip = false;
        {
            let mut fcount: i32 = 0;
            while (fcount < 90) {
                self.bL[(fcount) as usize] = ((0) as f64);
                self.bR[(fcount) as usize] = ((0) as f64);
                fcount = fcount.wrapping_add(1);
            }
        }
        self.smoothCabAL = 0_f64;
        self.smoothCabBL = 0_f64;
        self.lastCabSampleL = 0_f64;
        self.smoothCabAR = 0_f64;
        self.smoothCabBR = 0_f64;
        self.lastCabSampleR = 0_f64;
        {
            let mut fcount: i32 = 0;
            while (fcount < 9) {
                self.lastRefL[(fcount) as usize] = 0_f64;
                self.lastRefR[(fcount) as usize] = 0_f64;
                fcount = fcount.wrapping_add(1);
            }
        }
        self.cycle = 0;
        {
            let mut x: i32 = 0;
            while (x < 11) {
                self.fixA[(x) as usize] = 0_f64;
                self.fixB[(x) as usize] = 0_f64;
                self.fixC[(x) as usize] = 0_f64;
                self.fixD[(x) as usize] = 0_f64;
                self.fixE[(x) as usize] = 0_f64;
                self.fixF[(x) as usize] = 0_f64;
                x = x.wrapping_add(1);
            }
        }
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

impl AirWin for FireAmp {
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
                    vst_strncpy(text, "Gain");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Tone");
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
                2 => {
                    self.base.float2string(
                        ((if isExternal { extVal } else { self.C }) * ((100) as f32)),
                        text,
                    );
                    break 'sw1;
                }
                3 => {
                    self.base.float2string(
                        ((if isExternal { extVal } else { self.D }) * ((100) as f32)),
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
                0 | 1 | 2 | 3 => {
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
        let mut bassfill: f64 = ((self.A) as f64);
        let mut outputlevel: f64 = ((self.C) as f64);
        let mut wet: f64 = ((self.D) as f64);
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
        let mut startlevel: f64 = bassfill;
        let mut samplerate: f64 = self.base.sr;
        let mut basstrim: f64 = (bassfill / 16_f64);
        let mut toneEQ: f64 = ((((self.B) as f64) / samplerate) * 22050_f64);
        let mut EQ: f64 = ((basstrim / samplerate) * 22050_f64);
        let mut bleed: f64 = (outputlevel / 16_f64);
        let mut bassfactor: f64 = (1_f64 - (basstrim * basstrim));
        let mut BEQ: f64 = ((bleed / samplerate) * 22050_f64);
        let mut diagonal: i32 = ((8.6167800000000005E-4_f64 * samplerate) as i32);
        if (diagonal > 127) {
            diagonal = 127;
        }
        let mut side: i32 = ((((diagonal) as f64) / 1.4142135623730951_f64) as i32);
        let mut down: i32 = (((side).wrapping_add(diagonal)) / 2);
        let mut cutoff: f64 = ((15000_f64 + (((self.B) as f64) * 1.0E+4_f64)) / self.base.sr);
        if (cutoff > 0.48999999999999999_f64) {
            cutoff = 0.48999999999999999_f64;
        }
        if (cutoff < 0.001_f64) {
            cutoff = 0.001_f64;
        }
        self.fixF[0] = {
            let __t = {
                let __t = {
                    let __t = {
                        let __t = {
                            let __t = cutoff;
                            self.fixA[0] = __t;
                            __t
                        };
                        self.fixB[0] = __t;
                        __t
                    };
                    self.fixC[0] = __t;
                    __t
                };
                self.fixD[0] = __t;
                __t
            };
            self.fixE[0] = __t;
            __t
        };
        self.fixA[1] = 4.4657021400000003_f64;
        self.fixB[1] = 1.51387132_f64;
        self.fixC[1] = 0.93979296000000001_f64;
        self.fixD[1] = 0.70710678000000005_f64;
        self.fixE[1] = 0.52972649000000005_f64;
        self.fixF[1] = 0.50316379_f64;
        let mut K: f64 = tan((3.1415926535897931_f64 * self.fixA[0]));
        let mut norm: f64 = (1_f64 / ((1_f64 + (K / self.fixA[1])) + (K * K)));
        self.fixA[2] = ((K * K) * norm);
        self.fixA[3] = (2_f64 * self.fixA[2]);
        self.fixA[4] = self.fixA[2];
        self.fixA[5] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.fixA[6] = (((1_f64 - (K / self.fixA[1])) + (K * K)) * norm);
        K = tan((3.1415926535897931_f64 * self.fixB[0]));
        norm = (1_f64 / ((1_f64 + (K / self.fixB[1])) + (K * K)));
        self.fixB[2] = ((K * K) * norm);
        self.fixB[3] = (2_f64 * self.fixB[2]);
        self.fixB[4] = self.fixB[2];
        self.fixB[5] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.fixB[6] = (((1_f64 - (K / self.fixB[1])) + (K * K)) * norm);
        K = tan((3.1415926535897931_f64 * self.fixC[0]));
        norm = (1_f64 / ((1_f64 + (K / self.fixC[1])) + (K * K)));
        self.fixC[2] = ((K * K) * norm);
        self.fixC[3] = (2_f64 * self.fixC[2]);
        self.fixC[4] = self.fixC[2];
        self.fixC[5] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.fixC[6] = (((1_f64 - (K / self.fixC[1])) + (K * K)) * norm);
        K = tan((3.1415926535897931_f64 * self.fixD[0]));
        norm = (1_f64 / ((1_f64 + (K / self.fixD[1])) + (K * K)));
        self.fixD[2] = ((K * K) * norm);
        self.fixD[3] = (2_f64 * self.fixD[2]);
        self.fixD[4] = self.fixD[2];
        self.fixD[5] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.fixD[6] = (((1_f64 - (K / self.fixD[1])) + (K * K)) * norm);
        K = tan((3.1415926535897931_f64 * self.fixE[0]));
        norm = (1_f64 / ((1_f64 + (K / self.fixE[1])) + (K * K)));
        self.fixE[2] = ((K * K) * norm);
        self.fixE[3] = (2_f64 * self.fixE[2]);
        self.fixE[4] = self.fixE[2];
        self.fixE[5] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.fixE[6] = (((1_f64 - (K / self.fixE[1])) + (K * K)) * norm);
        K = tan((3.1415926535897931_f64 * self.fixF[0]));
        norm = (1_f64 / ((1_f64 + (K / self.fixF[1])) + (K * K)));
        self.fixF[2] = ((K * K) * norm);
        self.fixF[3] = (2_f64 * self.fixF[2]);
        self.fixF[4] = self.fixF[2];
        self.fixF[5] = ((2_f64 * ((K * K) - 1_f64)) * norm);
        self.fixF[6] = (((1_f64 - (K / self.fixF[1])) + (K * K)) * norm);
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
            let mut outSample: f64 = ((inputSampleL * self.fixA[2]) + self.fixA[7]);
            self.fixA[7] =
                (((inputSampleL * self.fixA[3]) - (outSample * self.fixA[5])) + self.fixA[8]);
            self.fixA[8] = ((inputSampleL * self.fixA[4]) - (outSample * self.fixA[6]));
            inputSampleL = outSample;
            outSample = ((inputSampleR * self.fixA[2]) + self.fixA[9]);
            self.fixA[9] =
                (((inputSampleR * self.fixA[3]) - (outSample * self.fixA[5])) + self.fixA[10]);
            self.fixA[10] = ((inputSampleR * self.fixA[4]) - (outSample * self.fixA[6]));
            inputSampleR = outSample;
            if (inputSampleL > 1_f64) {
                inputSampleL = 1_f64;
            }
            if (inputSampleL < (-1_f64)) {
                inputSampleL = (-1_f64);
            }
            let mut basscutL: f64 = 0.97999999999999998_f64;
            let mut inputlevelL: f64 = startlevel;
            inputSampleL *= inputlevelL;
            inputlevelL = (((inputlevelL * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleAL = ((self.iirSampleAL * (1_f64 - EQ)) + (inputSampleL * EQ));
            basscutL *= bassfactor;
            inputSampleL = (inputSampleL - (self.iirSampleAL * basscutL));
            inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * 0.65400000000000003_f64))
                * (fabs(inputSampleL) * 0.65400000000000003_f64));
            let mut bridgerectifier: f64 = (self.smoothAL + inputSampleL);
            self.smoothAL = inputSampleL;
            inputSampleL = bridgerectifier;
            inputSampleL *= inputlevelL;
            inputlevelL = (((inputlevelL * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleBL = ((self.iirSampleBL * (1_f64 - EQ)) + (inputSampleL * EQ));
            basscutL *= bassfactor;
            inputSampleL = (inputSampleL - (self.iirSampleBL * basscutL));
            inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * 0.65400000000000003_f64))
                * (fabs(inputSampleL) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothBL + inputSampleL);
            self.smoothBL = inputSampleL;
            inputSampleL = bridgerectifier;
            if (inputSampleR > 1_f64) {
                inputSampleR = 1_f64;
            }
            if (inputSampleR < (-1_f64)) {
                inputSampleR = (-1_f64);
            }
            let mut basscutR: f64 = 0.97999999999999998_f64;
            let mut inputlevelR: f64 = startlevel;
            inputSampleR *= inputlevelR;
            inputlevelR = (((inputlevelR * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleAR = ((self.iirSampleAR * (1_f64 - EQ)) + (inputSampleR * EQ));
            basscutR *= bassfactor;
            inputSampleR = (inputSampleR - (self.iirSampleAR * basscutR));
            inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * 0.65400000000000003_f64))
                * (fabs(inputSampleR) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothAR + inputSampleR);
            self.smoothAR = inputSampleR;
            inputSampleR = bridgerectifier;
            inputSampleR *= inputlevelR;
            inputlevelR = (((inputlevelR * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleBR = ((self.iirSampleBR * (1_f64 - EQ)) + (inputSampleR * EQ));
            basscutR *= bassfactor;
            inputSampleR = (inputSampleR - (self.iirSampleBR * basscutR));
            inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * 0.65400000000000003_f64))
                * (fabs(inputSampleR) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothBR + inputSampleR);
            self.smoothBR = inputSampleR;
            inputSampleR = bridgerectifier;
            outSample = ((inputSampleL * self.fixB[2]) + self.fixB[7]);
            self.fixB[7] =
                (((inputSampleL * self.fixB[3]) - (outSample * self.fixB[5])) + self.fixB[8]);
            self.fixB[8] = ((inputSampleL * self.fixB[4]) - (outSample * self.fixB[6]));
            inputSampleL = outSample;
            outSample = ((inputSampleR * self.fixB[2]) + self.fixB[9]);
            self.fixB[9] =
                (((inputSampleR * self.fixB[3]) - (outSample * self.fixB[5])) + self.fixB[10]);
            self.fixB[10] = ((inputSampleR * self.fixB[4]) - (outSample * self.fixB[6]));
            inputSampleR = outSample;
            inputSampleL *= inputlevelL;
            inputlevelL = (((inputlevelL * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleCL = ((self.iirSampleCL * (1_f64 - EQ)) + (inputSampleL * EQ));
            basscutL *= bassfactor;
            inputSampleL = (inputSampleL - (self.iirSampleCL * basscutL));
            inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * 0.65400000000000003_f64))
                * (fabs(inputSampleL) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothCL + inputSampleL);
            self.smoothCL = inputSampleL;
            inputSampleL = bridgerectifier;
            inputSampleL *= inputlevelL;
            inputlevelL = (((inputlevelL * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleDL = ((self.iirSampleDL * (1_f64 - EQ)) + (inputSampleL * EQ));
            basscutL *= bassfactor;
            inputSampleL = (inputSampleL - (self.iirSampleDL * basscutL));
            inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * 0.65400000000000003_f64))
                * (fabs(inputSampleL) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothDL + inputSampleL);
            self.smoothDL = inputSampleL;
            inputSampleL = bridgerectifier;
            inputSampleR *= inputlevelR;
            inputlevelR = (((inputlevelR * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleCR = ((self.iirSampleCR * (1_f64 - EQ)) + (inputSampleR * EQ));
            basscutR *= bassfactor;
            inputSampleR = (inputSampleR - (self.iirSampleCR * basscutR));
            inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * 0.65400000000000003_f64))
                * (fabs(inputSampleR) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothCR + inputSampleR);
            self.smoothCR = inputSampleR;
            inputSampleR = bridgerectifier;
            inputSampleR *= inputlevelR;
            inputlevelR = (((inputlevelR * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleDR = ((self.iirSampleDR * (1_f64 - EQ)) + (inputSampleR * EQ));
            basscutR *= bassfactor;
            inputSampleR = (inputSampleR - (self.iirSampleDR * basscutR));
            inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * 0.65400000000000003_f64))
                * (fabs(inputSampleR) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothDR + inputSampleR);
            self.smoothDR = inputSampleR;
            inputSampleR = bridgerectifier;
            outSample = ((inputSampleL * self.fixC[2]) + self.fixC[7]);
            self.fixC[7] =
                (((inputSampleL * self.fixC[3]) - (outSample * self.fixC[5])) + self.fixC[8]);
            self.fixC[8] = ((inputSampleL * self.fixC[4]) - (outSample * self.fixC[6]));
            inputSampleL = outSample;
            outSample = ((inputSampleR * self.fixC[2]) + self.fixC[9]);
            self.fixC[9] =
                (((inputSampleR * self.fixC[3]) - (outSample * self.fixC[5])) + self.fixC[10]);
            self.fixC[10] = ((inputSampleR * self.fixC[4]) - (outSample * self.fixC[6]));
            inputSampleR = outSample;
            inputSampleL *= inputlevelL;
            inputlevelL = (((inputlevelL * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleEL = ((self.iirSampleEL * (1_f64 - EQ)) + (inputSampleL * EQ));
            basscutL *= bassfactor;
            inputSampleL = (inputSampleL - (self.iirSampleEL * basscutL));
            inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * 0.65400000000000003_f64))
                * (fabs(inputSampleL) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothEL + inputSampleL);
            self.smoothEL = inputSampleL;
            inputSampleL = bridgerectifier;
            inputSampleL *= inputlevelL;
            inputlevelL = (((inputlevelL * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleFL = ((self.iirSampleFL * (1_f64 - EQ)) + (inputSampleL * EQ));
            basscutL *= bassfactor;
            inputSampleL = (inputSampleL - (self.iirSampleFL * basscutL));
            inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * 0.65400000000000003_f64))
                * (fabs(inputSampleL) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothFL + inputSampleL);
            self.smoothFL = inputSampleL;
            inputSampleL = bridgerectifier;
            inputSampleR *= inputlevelR;
            inputlevelR = (((inputlevelR * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleER = ((self.iirSampleER * (1_f64 - EQ)) + (inputSampleR * EQ));
            basscutR *= bassfactor;
            inputSampleR = (inputSampleR - (self.iirSampleER * basscutR));
            inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * 0.65400000000000003_f64))
                * (fabs(inputSampleR) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothER + inputSampleR);
            self.smoothER = inputSampleR;
            inputSampleR = bridgerectifier;
            inputSampleR *= inputlevelR;
            inputlevelR = (((inputlevelR * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleFR = ((self.iirSampleFR * (1_f64 - EQ)) + (inputSampleR * EQ));
            basscutR *= bassfactor;
            inputSampleR = (inputSampleR - (self.iirSampleFR * basscutR));
            inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * 0.65400000000000003_f64))
                * (fabs(inputSampleR) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothFR + inputSampleR);
            self.smoothFR = inputSampleR;
            inputSampleR = bridgerectifier;
            outSample = ((inputSampleL * self.fixD[2]) + self.fixD[7]);
            self.fixD[7] =
                (((inputSampleL * self.fixD[3]) - (outSample * self.fixD[5])) + self.fixD[8]);
            self.fixD[8] = ((inputSampleL * self.fixD[4]) - (outSample * self.fixD[6]));
            inputSampleL = outSample;
            outSample = ((inputSampleR * self.fixD[2]) + self.fixD[9]);
            self.fixD[9] =
                (((inputSampleR * self.fixD[3]) - (outSample * self.fixD[5])) + self.fixD[10]);
            self.fixD[10] = ((inputSampleR * self.fixD[4]) - (outSample * self.fixD[6]));
            inputSampleR = outSample;
            inputSampleL *= inputlevelL;
            inputlevelL = (((inputlevelL * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleGL = ((self.iirSampleGL * (1_f64 - EQ)) + (inputSampleL * EQ));
            basscutL *= bassfactor;
            inputSampleL = (inputSampleL - (self.iirSampleGL * basscutL));
            inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * 0.65400000000000003_f64))
                * (fabs(inputSampleL) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothGL + inputSampleL);
            self.smoothGL = inputSampleL;
            inputSampleL = bridgerectifier;
            inputSampleL *= inputlevelL;
            inputlevelL = (((inputlevelL * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleHL = ((self.iirSampleHL * (1_f64 - EQ)) + (inputSampleL * EQ));
            basscutL *= bassfactor;
            inputSampleL = (inputSampleL - (self.iirSampleHL * basscutL));
            inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * 0.65400000000000003_f64))
                * (fabs(inputSampleL) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothHL + inputSampleL);
            self.smoothHL = inputSampleL;
            inputSampleL = bridgerectifier;
            inputSampleR *= inputlevelR;
            inputlevelR = (((inputlevelR * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleGR = ((self.iirSampleGR * (1_f64 - EQ)) + (inputSampleR * EQ));
            basscutR *= bassfactor;
            inputSampleR = (inputSampleR - (self.iirSampleGR * basscutR));
            inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * 0.65400000000000003_f64))
                * (fabs(inputSampleR) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothGR + inputSampleR);
            self.smoothGR = inputSampleR;
            inputSampleR = bridgerectifier;
            inputSampleR *= inputlevelR;
            inputlevelR = (((inputlevelR * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleHR = ((self.iirSampleHR * (1_f64 - EQ)) + (inputSampleR * EQ));
            basscutR *= bassfactor;
            inputSampleR = (inputSampleR - (self.iirSampleHR * basscutR));
            inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * 0.65400000000000003_f64))
                * (fabs(inputSampleR) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothHR + inputSampleR);
            self.smoothHR = inputSampleR;
            inputSampleR = bridgerectifier;
            outSample = ((inputSampleL * self.fixE[2]) + self.fixE[7]);
            self.fixE[7] =
                (((inputSampleL * self.fixE[3]) - (outSample * self.fixE[5])) + self.fixE[8]);
            self.fixE[8] = ((inputSampleL * self.fixE[4]) - (outSample * self.fixE[6]));
            inputSampleL = outSample;
            outSample = ((inputSampleR * self.fixE[2]) + self.fixE[9]);
            self.fixE[9] =
                (((inputSampleR * self.fixE[3]) - (outSample * self.fixE[5])) + self.fixE[10]);
            self.fixE[10] = ((inputSampleR * self.fixE[4]) - (outSample * self.fixE[6]));
            inputSampleR = outSample;
            inputSampleL *= inputlevelL;
            inputlevelL = (((inputlevelL * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleIL = ((self.iirSampleIL * (1_f64 - EQ)) + (inputSampleL * EQ));
            basscutL *= bassfactor;
            inputSampleL = (inputSampleL - (self.iirSampleIL * basscutL));
            inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * 0.65400000000000003_f64))
                * (fabs(inputSampleL) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothIL + inputSampleL);
            self.smoothIL = inputSampleL;
            inputSampleL = bridgerectifier;
            inputSampleL *= inputlevelL;
            inputlevelL = (((inputlevelL * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleJL = ((self.iirSampleJL * (1_f64 - EQ)) + (inputSampleL * EQ));
            basscutL *= bassfactor;
            inputSampleL = (inputSampleL - (self.iirSampleJL * basscutL));
            inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * 0.65400000000000003_f64))
                * (fabs(inputSampleL) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothJL + inputSampleL);
            self.smoothJL = inputSampleL;
            inputSampleL = bridgerectifier;
            inputSampleR *= inputlevelR;
            inputlevelR = (((inputlevelR * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleIR = ((self.iirSampleIR * (1_f64 - EQ)) + (inputSampleR * EQ));
            basscutR *= bassfactor;
            inputSampleR = (inputSampleR - (self.iirSampleIR * basscutR));
            inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * 0.65400000000000003_f64))
                * (fabs(inputSampleR) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothIR + inputSampleR);
            self.smoothIR = inputSampleR;
            inputSampleR = bridgerectifier;
            inputSampleR *= inputlevelR;
            inputlevelR = (((inputlevelR * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleJR = ((self.iirSampleJR * (1_f64 - EQ)) + (inputSampleR * EQ));
            basscutR *= bassfactor;
            inputSampleR = (inputSampleR - (self.iirSampleJR * basscutR));
            inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * 0.65400000000000003_f64))
                * (fabs(inputSampleR) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothJR + inputSampleR);
            self.smoothJR = inputSampleR;
            inputSampleR = bridgerectifier;
            outSample = ((inputSampleL * self.fixF[2]) + self.fixF[7]);
            self.fixF[7] =
                (((inputSampleL * self.fixF[3]) - (outSample * self.fixF[5])) + self.fixF[8]);
            self.fixF[8] = ((inputSampleL * self.fixF[4]) - (outSample * self.fixF[6]));
            inputSampleL = outSample;
            outSample = ((inputSampleR * self.fixF[2]) + self.fixF[9]);
            self.fixF[9] =
                (((inputSampleR * self.fixF[3]) - (outSample * self.fixF[5])) + self.fixF[10]);
            self.fixF[10] = ((inputSampleR * self.fixF[4]) - (outSample * self.fixF[6]));
            inputSampleR = outSample;
            inputSampleL *= inputlevelL;
            inputlevelL = (((inputlevelL * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleKL = ((self.iirSampleKL * (1_f64 - EQ)) + (inputSampleL * EQ));
            basscutL *= bassfactor;
            inputSampleL = (inputSampleL - (self.iirSampleKL * basscutL));
            inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * 0.65400000000000003_f64))
                * (fabs(inputSampleL) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothKL + inputSampleL);
            self.smoothKL = inputSampleL;
            inputSampleL = bridgerectifier;
            inputSampleL *= inputlevelL;
            inputlevelL = (((inputlevelL * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleLL = ((self.iirSampleLL * (1_f64 - EQ)) + (inputSampleL * EQ));
            basscutL *= bassfactor;
            inputSampleL = (inputSampleL - (self.iirSampleLL * basscutL));
            inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * 0.65400000000000003_f64))
                * (fabs(inputSampleL) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothLL + inputSampleL);
            self.smoothLL = inputSampleL;
            inputSampleL = bridgerectifier;
            inputSampleR *= inputlevelR;
            inputlevelR = (((inputlevelR * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleKR = ((self.iirSampleKR * (1_f64 - EQ)) + (inputSampleR * EQ));
            basscutR *= bassfactor;
            inputSampleR = (inputSampleR - (self.iirSampleKR * basscutR));
            inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * 0.65400000000000003_f64))
                * (fabs(inputSampleR) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothKR + inputSampleR);
            self.smoothKR = inputSampleR;
            inputSampleR = bridgerectifier;
            inputSampleR *= inputlevelR;
            inputlevelR = (((inputlevelR * 7_f64) + 1_f64) / 8_f64);
            self.iirSampleLR = ((self.iirSampleLR * (1_f64 - EQ)) + (inputSampleR * EQ));
            basscutR *= bassfactor;
            inputSampleR = (inputSampleR - (self.iirSampleLR * basscutR));
            inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * 0.65400000000000003_f64))
                * (fabs(inputSampleR) * 0.65400000000000003_f64));
            bridgerectifier = (self.smoothLR + inputSampleR);
            self.smoothLR = inputSampleR;
            inputSampleR = bridgerectifier;
            self.iirLowpassL = ((self.iirLowpassL * (1_f64 - toneEQ)) + (inputSampleL * toneEQ));
            inputSampleL = self.iirLowpassL;
            self.iirLowpassR = ((self.iirLowpassR * (1_f64 - toneEQ)) + (inputSampleR * toneEQ));
            inputSampleR = self.iirLowpassR;
            self.iirSpkAL = ((self.iirSpkAL * (1_f64 - BEQ)) + (inputSampleL * BEQ));
            self.iirSpkAR = ((self.iirSpkAR * (1_f64 - BEQ)) + (inputSampleR * BEQ));
            if ((self.count < 0) || (self.count > 128)) {
                self.count = 128;
            }
            let mut resultBL: f64 = 0_f64;
            let mut resultBR: f64 = 0_f64;
            if self.flip {
                self.OddL[((self.count).wrapping_add(128)) as usize] = {
                    let __t = self.iirSpkAL;
                    self.OddL[(self.count) as usize] = __t;
                    __t
                };
                resultBL = ((self.OddL[((self.count).wrapping_add(down)) as usize]
                    + self.OddL[((self.count).wrapping_add(side)) as usize])
                    + self.OddL[((self.count).wrapping_add(diagonal)) as usize]);
                self.OddR[((self.count).wrapping_add(128)) as usize] = {
                    let __t = self.iirSpkAR;
                    self.OddR[(self.count) as usize] = __t;
                    __t
                };
                resultBR = ((self.OddR[((self.count).wrapping_add(down)) as usize]
                    + self.OddR[((self.count).wrapping_add(side)) as usize])
                    + self.OddR[((self.count).wrapping_add(diagonal)) as usize]);
            } else {
                self.EvenL[((self.count).wrapping_add(128)) as usize] = {
                    let __t = self.iirSpkAL;
                    self.EvenL[(self.count) as usize] = __t;
                    __t
                };
                resultBL = ((self.EvenL[((self.count).wrapping_add(down)) as usize]
                    + self.EvenL[((self.count).wrapping_add(side)) as usize])
                    + self.EvenL[((self.count).wrapping_add(diagonal)) as usize]);
                self.EvenR[((self.count).wrapping_add(128)) as usize] = {
                    let __t = self.iirSpkAR;
                    self.EvenR[(self.count) as usize] = __t;
                    __t
                };
                resultBR = ((self.EvenR[((self.count).wrapping_add(down)) as usize]
                    + self.EvenR[((self.count).wrapping_add(side)) as usize])
                    + self.EvenR[((self.count).wrapping_add(diagonal)) as usize]);
            }
            self.count = self.count.wrapping_sub(1);
            self.iirSpkBL = ((self.iirSpkBL * (1_f64 - BEQ)) + (resultBL * BEQ));
            inputSampleL += (self.iirSpkBL * bleed);
            self.iirSpkBR = ((self.iirSpkBR * (1_f64 - BEQ)) + (resultBR * BEQ));
            inputSampleR += (self.iirSpkBR * bleed);
            bridgerectifier = fabs((inputSampleL * outputlevel));
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleL > ((0) as f64)) {
                inputSampleL = bridgerectifier;
            } else {
                inputSampleL = (-bridgerectifier);
            }
            bridgerectifier = fabs((inputSampleR * outputlevel));
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleR > ((0) as f64)) {
                inputSampleR = bridgerectifier;
            } else {
                inputSampleR = (-bridgerectifier);
            }
            self.iirSubL = ((self.iirSubL * (1_f64 - BEQ)) + (inputSampleL * BEQ));
            inputSampleL += ((self.iirSubL * bassfill) * outputlevel);
            self.iirSubR = ((self.iirSubR * (1_f64 - BEQ)) + (inputSampleR * BEQ));
            inputSampleR += ((self.iirSubR * bassfill) * outputlevel);
            let mut randy: f64 =
                ((((self.fpdL) as f64) / ((4294967295_u32) as f64)) * 0.052999999999999999_f64);
            inputSampleL =
                (((inputSampleL * (1_f64 - randy)) + (self.storeSampleL * randy)) * outputlevel);
            self.storeSampleL = inputSampleL;
            randy = ((((self.fpdR) as f64) / ((4294967295_u32) as f64)) * 0.052999999999999999_f64);
            inputSampleR =
                (((inputSampleR * (1_f64 - randy)) + (self.storeSampleR * randy)) * outputlevel);
            self.storeSampleR = inputSampleR;
            self.flip = (!self.flip);
            if (wet != 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * (1_f64 - wet)));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * (1_f64 - wet)));
            }
            self.cycle = self.cycle.wrapping_add(1);
            if (self.cycle == cycleEnd) {
                let mut temp: f64 = ((inputSampleL + self.smoothCabAL) / 3_f64);
                self.smoothCabAL = inputSampleL;
                inputSampleL = temp;
                self.bL[84] = self.bL[83];
                self.bL[83] = self.bL[82];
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
                inputSampleL += (self.bL[1]
                    * (1.316982503133084_f64 - (0.081406164976216333_f64 * fabs(self.bL[1]))));
                inputSampleL += (self.bL[2]
                    * (1.4722901694991533_f64 - (0.27680278993637253_f64 * fabs(self.bL[2]))));
                inputSampleL += (self.bL[3]
                    * (1.3041010908604496_f64 - (0.35629113432046489_f64 * fabs(self.bL[3]))));
                inputSampleL += (self.bL[4]
                    * (0.81766210474551259_f64 - (0.26808782337659753_f64 * fabs(self.bL[4]))));
                inputSampleL += (self.bL[5]
                    * (0.19868872545506663_f64 - (0.11105517193919669_f64 * fabs(self.bL[5]))));
                inputSampleL -= (self.bL[6]
                    * (0.39115909132567039_f64 - (0.12630622002682679_f64 * fabs(self.bL[6]))));
                inputSampleL -= (self.bL[7]
                    * (0.76881891559343573_f64 - (0.40879849500403143_f64 * fabs(self.bL[7]))));
                inputSampleL -= (self.bL[8]
                    * (0.8714686178268034_f64 - (0.59529560488000599_f64 * fabs(self.bL[8]))));
                inputSampleL -= (self.bL[9]
                    * (0.7950457593256367_f64 - (0.60877047551611796_f64 * fabs(self.bL[9]))));
                inputSampleL -= (self.bL[10]
                    * (0.61653017622406314_f64 - (0.47662851438557335_f64 * fabs(self.bL[10]))));
                inputSampleL -= (self.bL[11]
                    * (0.40718195794382067_f64 - (0.24955839378539713_f64 * fabs(self.bL[11]))));
                inputSampleL -= (self.bL[12]
                    * (0.31794900040616203_f64 - (0.041697922596006132_f64 * fabs(self.bL[12]))));
                inputSampleL -= (self.bL[13]
                    * (0.41075032540217843_f64 + (0.0036848399607628001_f64 * fabs(self.bL[13]))));
                inputSampleL -= (self.bL[14]
                    * (0.56901352922170667_f64 - (0.11027360805893105_f64 * fabs(self.bL[14]))));
                inputSampleL -= (self.bL[15]
                    * (0.62443222391889264_f64 - (0.22198075154245228_f64 * fabs(self.bL[15]))));
                inputSampleL -= (self.bL[16]
                    * (0.53462856723129204_f64 - (0.22933544545324852_f64 * fabs(self.bL[16]))));
                inputSampleL -= (self.bL[17]
                    * (0.34441703361995046_f64 - (0.12956809502269492_f64 * fabs(self.bL[17]))));
                inputSampleL -= (self.bL[18]
                    * (0.13947052337867882_f64 + (0.0033977505596279899_f64 * fabs(self.bL[18]))));
                inputSampleL += (self.bL[19]
                    * (0.037712526489284838_f64 - (0.10863931549251718_f64 * fabs(self.bL[19]))));
                inputSampleL += (self.bL[20]
                    * (0.18280210770271693_f64 - (0.17413646599296417_f64 * fabs(self.bL[20]))));
                inputSampleL += (self.bL[21]
                    * (0.24621986701761467_f64 - (0.14547053270435095_f64 * fabs(self.bL[21]))));
                inputSampleL += (self.bL[22]
                    * (0.2234707514273736_f64 - (0.024938694901040309_f64 * fabs(self.bL[22]))));
                inputSampleL += (self.bL[23]
                    * (0.14346348482123716_f64 + (0.11284054747963246_f64 * fabs(self.bL[23]))));
                inputSampleL += (self.bL[24]
                    * (0.0083436486291602798_f64 + (0.24284684053733926_f64 * fabs(self.bL[24]))));
                inputSampleL -= (self.bL[25]
                    * (0.11559740296078347_f64 - (0.32623054435304538_f64 * fabs(self.bL[25]))));
                inputSampleL -= (self.bL[26]
                    * (0.1806760456128306_f64 - (0.32311481551122478_f64 * fabs(self.bL[26]))));
                inputSampleL -= (self.bL[27]
                    * (0.22927997789035612_f64 - (0.26991539052832925_f64 * fabs(self.bL[27]))));
                inputSampleL -= (self.bL[28]
                    * (0.28487666578669446_f64 - (0.22437227250279349_f64 * fabs(self.bL[28]))));
                inputSampleL -= (self.bL[29]
                    * (0.31992973037153838_f64 - (0.15289876100963865_f64 * fabs(self.bL[29]))));
                inputSampleL -= (self.bL[30]
                    * (0.35174606303520733_f64 - (0.056562930230866282_f64 * fabs(self.bL[30]))));
                inputSampleL -= (self.bL[31]
                    * (0.36894898011375254_f64 + (0.043339254214635581_f64 * fabs(self.bL[31]))));
                inputSampleL -= (self.bL[32]
                    * (0.32567576055307507_f64 + (0.14594589410921388_f64 * fabs(self.bL[32]))));
                inputSampleL -= (self.bL[33]
                    * (0.27440135050585784_f64 + (0.15529667398122521_f64 * fabs(self.bL[33]))));
                inputSampleL -= (self.bL[34]
                    * (0.21998973785078091_f64 + (0.050835537371571038_f64 * fabs(self.bL[34]))));
                inputSampleL -= (self.bL[35]
                    * (0.10323624876862457_f64 - (0.046518295941999632_f64 * fabs(self.bL[35]))));
                inputSampleL += (self.bL[36]
                    * (0.020916036878510739_f64 + (0.12000046818439322_f64 * fabs(self.bL[36]))));
                inputSampleL += (self.bL[37]
                    * (0.11344930914138468_f64 + (0.17697142512225839_f64 * fabs(self.bL[37]))));
                inputSampleL += (self.bL[38]
                    * (0.22766779627643968_f64 + (0.13645102964003858_f64 * fabs(self.bL[38]))));
                inputSampleL += (self.bL[39]
                    * (0.38378309953638229_f64 - (0.01997653307333791_f64 * fabs(self.bL[39]))));
                inputSampleL += (self.bL[40]
                    * (0.52789400804568076_f64 - (0.21409137428422448_f64 * fabs(self.bL[40]))));
                inputSampleL += (self.bL[41]
                    * (0.5544463029693828_f64 - (0.32331980931576626_f64 * fabs(self.bL[41]))));
                inputSampleL += (self.bL[42]
                    * (0.42333237669264601_f64 - (0.2685584746304428_f64 * fabs(self.bL[42]))));
                inputSampleL += (self.bL[43]
                    * (0.21942831522035078_f64 - (0.12051365248820624_f64 * fabs(self.bL[43]))));
                inputSampleL -= (self.bL[44]
                    * (0.0058416942783063299_f64 - (0.037069701712803292_f64 * fabs(self.bL[44]))));
                inputSampleL -= (self.bL[45]
                    * (0.24279799124660351_f64 - (0.17296440491477982_f64 * fabs(self.bL[45]))));
                inputSampleL -= (self.bL[46]
                    * (0.40173760787507085_f64 - (0.21717989835163351_f64 * fabs(self.bL[46]))));
                inputSampleL -= (self.bL[47]
                    * (0.43930035724188155_f64 - (0.16425928481378199_f64 * fabs(self.bL[47]))));
                inputSampleL -= (self.bL[48]
                    * (0.41067765934041811_f64 - (0.10390115786636855_f64 * fabs(self.bL[48]))));
                inputSampleL -= (self.bL[49]
                    * (0.34409235547165967_f64 - (0.072681593774119202_f64 * fabs(self.bL[49]))));
                inputSampleL -= (self.bL[50]
                    * (0.26542883122568151_f64 - (0.054834574973657853_f64 * fabs(self.bL[50]))));
                inputSampleL -= (self.bL[51]
                    * (0.220247547761388_f64 - (0.064848979500875981_f64 * fabs(self.bL[51]))));
                inputSampleL -= (self.bL[52]
                    * (0.20394367993632415_f64 - (0.087463097319521801_f64 * fabs(self.bL[52]))));
                inputSampleL -= (self.bL[53]
                    * (0.17565242431124092_f64 - (0.076113095380787602_f64 * fabs(self.bL[53]))));
                inputSampleL -= (self.bL[54]
                    * (0.10116623231246825_f64 - (0.0064281870629511201_f64 * fabs(self.bL[54]))));
                inputSampleL -= (self.bL[55]
                    * (0.0078264827205363208_f64 + (0.080041412676850041_f64 * fabs(self.bL[55]))));
                inputSampleL += (self.bL[56]
                    * (0.050590460067473232_f64 - (0.1243667638754849_f64 * fabs(self.bL[56]))));
                inputSampleL += (self.bL[57]
                    * (0.062415315532544667_f64 - (0.11530779547021434_f64 * fabs(self.bL[57]))));
                inputSampleL += (self.bL[58]
                    * (0.049526945871018357_f64 - (0.08340945324333944_f64 * fabs(self.bL[58]))));
                inputSampleL += (self.bL[59]
                    * (0.0084387329440168707_f64 - (0.032796590525629027_f64 * fabs(self.bL[59]))));
                inputSampleL -= (self.bL[60]
                    * (0.05161338949440241_f64 - (0.034281811491637983_f64 * fabs(self.bL[60]))));
                inputSampleL -= (self.bL[61]
                    * (0.081655201469020125_f64 - (0.081967460922831095_f64 * fabs(self.bL[61]))));
                inputSampleL -= (self.bL[62]
                    * (0.066395328499353201_f64 - (0.097974627818963294_f64 * fabs(self.bL[62]))));
                inputSampleL -= (self.bL[63]
                    * (0.029534309106616211_f64 - (0.091756129385157634_f64 * fabs(self.bL[63]))));
                inputSampleL += (self.bL[64]
                    * (0.0074105854744293802_f64 + (0.054420910487319667_f64 * fabs(self.bL[64]))));
                inputSampleL += (self.bL[65]
                    * (0.018328661253917269_f64 + (0.0030624369364368699_f64 * fabs(self.bL[65]))));
                inputSampleL += (self.bL[66]
                    * (0.0052696423037357299_f64 - (0.043641026611364098_f64 * fabs(self.bL[66]))));
                inputSampleL -= (self.bL[67]
                    * (0.0030098437384819998_f64 + (0.097427378412788798_f64 * fabs(self.bL[67]))));
                inputSampleL -= (self.bL[68]
                    * (0.0041361676957669402_f64 + (0.14380661694523073_f64 * fabs(self.bL[68]))));
                inputSampleL -= (self.bL[69]
                    * (0.0058876903493141897_f64 + (0.16012843578892538_f64 * fabs(self.bL[69]))));
                inputSampleL -= (self.bL[70]
                    * (0.0068858823945058103_f64 + (0.14074464279305798_f64 * fabs(self.bL[70]))));
                inputSampleL -= (self.bL[71]
                    * (0.022773079929263151_f64 + (0.079147521918013664_f64 * fabs(self.bL[71]))));
                inputSampleL -= (self.bL[72]
                    * (0.046271660911808767_f64 - (0.0019278726806720801_f64 * fabs(self.bL[72]))));
                inputSampleL -= (self.bL[73]
                    * (0.055620458974557863_f64 - (0.059328687276657473_f64 * fabs(self.bL[73]))));
                inputSampleL -= (self.bL[74]
                    * (0.051342437849221649_f64 - (0.082453347988680897_f64 * fabs(self.bL[74]))));
                inputSampleL -= (self.bL[75]
                    * (0.047194094722399188_f64 - (0.074986806292538247_f64 * fabs(self.bL[75]))));
                inputSampleL -= (self.bL[76]
                    * (0.058897389142664153_f64 - (0.061161270180436968_f64 * fabs(self.bL[76]))));
                inputSampleL -= (self.bL[77]
                    * (0.09428363535111127_f64 - (0.065358688678638338_f64 * fabs(self.bL[77]))));
                inputSampleL -= (self.bL[78]
                    * (0.15181756953225126_f64 - (0.08982979655234427_f64 * fabs(self.bL[78]))));
                inputSampleL -= (self.bL[79]
                    * (0.2087896945603667_f64 - (0.10761070891499538_f64 * fabs(self.bL[79]))));
                inputSampleL -= (self.bL[80]
                    * (0.2264788558181379_f64 - (0.084625425103491247_f64 * fabs(self.bL[80]))));
                inputSampleL -= (self.bL[81]
                    * (0.19723482443646323_f64 - (0.02665160920736287_f64 * fabs(self.bL[81]))));
                inputSampleL -= (self.bL[82]
                    * (0.16441643451155163_f64 + (0.02314691954338197_f64 * fabs(self.bL[82]))));
                inputSampleL -= (self.bL[83]
                    * (0.15201914054931515_f64 + (0.044249034938868392_f64 * fabs(self.bL[83]))));
                inputSampleL -= (self.bL[84]
                    * (0.15454370641307855_f64 + (0.042232037979130083_f64 * fabs(self.bL[84]))));
                temp = ((inputSampleL + self.smoothCabBL) / 3_f64);
                self.smoothCabBL = inputSampleL;
                inputSampleL = (temp / 4_f64);
                randy =
                    ((((self.fpdL) as f64) / ((4294967295_u32) as f64)) * 0.057000000000000002_f64);
                drySampleL = (((((inputSampleL * (((1) as f64) - randy))
                    + (self.lastCabSampleL * randy))
                    * wet)
                    + (drySampleL * (1_f64 - wet)))
                    * outputlevel);
                self.lastCabSampleL = inputSampleL;
                inputSampleL = drySampleL;
                temp = ((inputSampleR + self.smoothCabAR) / 3_f64);
                self.smoothCabAR = inputSampleR;
                inputSampleR = temp;
                self.bR[84] = self.bR[83];
                self.bR[83] = self.bR[82];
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
                inputSampleR += (self.bR[1]
                    * (1.316982503133084_f64 - (0.081406164976216333_f64 * fabs(self.bR[1]))));
                inputSampleR += (self.bR[2]
                    * (1.4722901694991533_f64 - (0.27680278993637253_f64 * fabs(self.bR[2]))));
                inputSampleR += (self.bR[3]
                    * (1.3041010908604496_f64 - (0.35629113432046489_f64 * fabs(self.bR[3]))));
                inputSampleR += (self.bR[4]
                    * (0.81766210474551259_f64 - (0.26808782337659753_f64 * fabs(self.bR[4]))));
                inputSampleR += (self.bR[5]
                    * (0.19868872545506663_f64 - (0.11105517193919669_f64 * fabs(self.bR[5]))));
                inputSampleR -= (self.bR[6]
                    * (0.39115909132567039_f64 - (0.12630622002682679_f64 * fabs(self.bR[6]))));
                inputSampleR -= (self.bR[7]
                    * (0.76881891559343573_f64 - (0.40879849500403143_f64 * fabs(self.bR[7]))));
                inputSampleR -= (self.bR[8]
                    * (0.8714686178268034_f64 - (0.59529560488000599_f64 * fabs(self.bR[8]))));
                inputSampleR -= (self.bR[9]
                    * (0.7950457593256367_f64 - (0.60877047551611796_f64 * fabs(self.bR[9]))));
                inputSampleR -= (self.bR[10]
                    * (0.61653017622406314_f64 - (0.47662851438557335_f64 * fabs(self.bR[10]))));
                inputSampleR -= (self.bR[11]
                    * (0.40718195794382067_f64 - (0.24955839378539713_f64 * fabs(self.bR[11]))));
                inputSampleR -= (self.bR[12]
                    * (0.31794900040616203_f64 - (0.041697922596006132_f64 * fabs(self.bR[12]))));
                inputSampleR -= (self.bR[13]
                    * (0.41075032540217843_f64 + (0.0036848399607628001_f64 * fabs(self.bR[13]))));
                inputSampleR -= (self.bR[14]
                    * (0.56901352922170667_f64 - (0.11027360805893105_f64 * fabs(self.bR[14]))));
                inputSampleR -= (self.bR[15]
                    * (0.62443222391889264_f64 - (0.22198075154245228_f64 * fabs(self.bR[15]))));
                inputSampleR -= (self.bR[16]
                    * (0.53462856723129204_f64 - (0.22933544545324852_f64 * fabs(self.bR[16]))));
                inputSampleR -= (self.bR[17]
                    * (0.34441703361995046_f64 - (0.12956809502269492_f64 * fabs(self.bR[17]))));
                inputSampleR -= (self.bR[18]
                    * (0.13947052337867882_f64 + (0.0033977505596279899_f64 * fabs(self.bR[18]))));
                inputSampleR += (self.bR[19]
                    * (0.037712526489284838_f64 - (0.10863931549251718_f64 * fabs(self.bR[19]))));
                inputSampleR += (self.bR[20]
                    * (0.18280210770271693_f64 - (0.17413646599296417_f64 * fabs(self.bR[20]))));
                inputSampleR += (self.bR[21]
                    * (0.24621986701761467_f64 - (0.14547053270435095_f64 * fabs(self.bR[21]))));
                inputSampleR += (self.bR[22]
                    * (0.2234707514273736_f64 - (0.024938694901040309_f64 * fabs(self.bR[22]))));
                inputSampleR += (self.bR[23]
                    * (0.14346348482123716_f64 + (0.11284054747963246_f64 * fabs(self.bR[23]))));
                inputSampleR += (self.bR[24]
                    * (0.0083436486291602798_f64 + (0.24284684053733926_f64 * fabs(self.bR[24]))));
                inputSampleR -= (self.bR[25]
                    * (0.11559740296078347_f64 - (0.32623054435304538_f64 * fabs(self.bR[25]))));
                inputSampleR -= (self.bR[26]
                    * (0.1806760456128306_f64 - (0.32311481551122478_f64 * fabs(self.bR[26]))));
                inputSampleR -= (self.bR[27]
                    * (0.22927997789035612_f64 - (0.26991539052832925_f64 * fabs(self.bR[27]))));
                inputSampleR -= (self.bR[28]
                    * (0.28487666578669446_f64 - (0.22437227250279349_f64 * fabs(self.bR[28]))));
                inputSampleR -= (self.bR[29]
                    * (0.31992973037153838_f64 - (0.15289876100963865_f64 * fabs(self.bR[29]))));
                inputSampleR -= (self.bR[30]
                    * (0.35174606303520733_f64 - (0.056562930230866282_f64 * fabs(self.bR[30]))));
                inputSampleR -= (self.bR[31]
                    * (0.36894898011375254_f64 + (0.043339254214635581_f64 * fabs(self.bR[31]))));
                inputSampleR -= (self.bR[32]
                    * (0.32567576055307507_f64 + (0.14594589410921388_f64 * fabs(self.bR[32]))));
                inputSampleR -= (self.bR[33]
                    * (0.27440135050585784_f64 + (0.15529667398122521_f64 * fabs(self.bR[33]))));
                inputSampleR -= (self.bR[34]
                    * (0.21998973785078091_f64 + (0.050835537371571038_f64 * fabs(self.bR[34]))));
                inputSampleR -= (self.bR[35]
                    * (0.10323624876862457_f64 - (0.046518295941999632_f64 * fabs(self.bR[35]))));
                inputSampleR += (self.bR[36]
                    * (0.020916036878510739_f64 + (0.12000046818439322_f64 * fabs(self.bR[36]))));
                inputSampleR += (self.bR[37]
                    * (0.11344930914138468_f64 + (0.17697142512225839_f64 * fabs(self.bR[37]))));
                inputSampleR += (self.bR[38]
                    * (0.22766779627643968_f64 + (0.13645102964003858_f64 * fabs(self.bR[38]))));
                inputSampleR += (self.bR[39]
                    * (0.38378309953638229_f64 - (0.01997653307333791_f64 * fabs(self.bR[39]))));
                inputSampleR += (self.bR[40]
                    * (0.52789400804568076_f64 - (0.21409137428422448_f64 * fabs(self.bR[40]))));
                inputSampleR += (self.bR[41]
                    * (0.5544463029693828_f64 - (0.32331980931576626_f64 * fabs(self.bR[41]))));
                inputSampleR += (self.bR[42]
                    * (0.42333237669264601_f64 - (0.2685584746304428_f64 * fabs(self.bR[42]))));
                inputSampleR += (self.bR[43]
                    * (0.21942831522035078_f64 - (0.12051365248820624_f64 * fabs(self.bR[43]))));
                inputSampleR -= (self.bR[44]
                    * (0.0058416942783063299_f64 - (0.037069701712803292_f64 * fabs(self.bR[44]))));
                inputSampleR -= (self.bR[45]
                    * (0.24279799124660351_f64 - (0.17296440491477982_f64 * fabs(self.bR[45]))));
                inputSampleR -= (self.bR[46]
                    * (0.40173760787507085_f64 - (0.21717989835163351_f64 * fabs(self.bR[46]))));
                inputSampleR -= (self.bR[47]
                    * (0.43930035724188155_f64 - (0.16425928481378199_f64 * fabs(self.bR[47]))));
                inputSampleR -= (self.bR[48]
                    * (0.41067765934041811_f64 - (0.10390115786636855_f64 * fabs(self.bR[48]))));
                inputSampleR -= (self.bR[49]
                    * (0.34409235547165967_f64 - (0.072681593774119202_f64 * fabs(self.bR[49]))));
                inputSampleR -= (self.bR[50]
                    * (0.26542883122568151_f64 - (0.054834574973657853_f64 * fabs(self.bR[50]))));
                inputSampleR -= (self.bR[51]
                    * (0.220247547761388_f64 - (0.064848979500875981_f64 * fabs(self.bR[51]))));
                inputSampleR -= (self.bR[52]
                    * (0.20394367993632415_f64 - (0.087463097319521801_f64 * fabs(self.bR[52]))));
                inputSampleR -= (self.bR[53]
                    * (0.17565242431124092_f64 - (0.076113095380787602_f64 * fabs(self.bR[53]))));
                inputSampleR -= (self.bR[54]
                    * (0.10116623231246825_f64 - (0.0064281870629511201_f64 * fabs(self.bR[54]))));
                inputSampleR -= (self.bR[55]
                    * (0.0078264827205363208_f64 + (0.080041412676850041_f64 * fabs(self.bR[55]))));
                inputSampleR += (self.bR[56]
                    * (0.050590460067473232_f64 - (0.1243667638754849_f64 * fabs(self.bR[56]))));
                inputSampleR += (self.bR[57]
                    * (0.062415315532544667_f64 - (0.11530779547021434_f64 * fabs(self.bR[57]))));
                inputSampleR += (self.bR[58]
                    * (0.049526945871018357_f64 - (0.08340945324333944_f64 * fabs(self.bR[58]))));
                inputSampleR += (self.bR[59]
                    * (0.0084387329440168707_f64 - (0.032796590525629027_f64 * fabs(self.bR[59]))));
                inputSampleR -= (self.bR[60]
                    * (0.05161338949440241_f64 - (0.034281811491637983_f64 * fabs(self.bR[60]))));
                inputSampleR -= (self.bR[61]
                    * (0.081655201469020125_f64 - (0.081967460922831095_f64 * fabs(self.bR[61]))));
                inputSampleR -= (self.bR[62]
                    * (0.066395328499353201_f64 - (0.097974627818963294_f64 * fabs(self.bR[62]))));
                inputSampleR -= (self.bR[63]
                    * (0.029534309106616211_f64 - (0.091756129385157634_f64 * fabs(self.bR[63]))));
                inputSampleR += (self.bR[64]
                    * (0.0074105854744293802_f64 + (0.054420910487319667_f64 * fabs(self.bR[64]))));
                inputSampleR += (self.bR[65]
                    * (0.018328661253917269_f64 + (0.0030624369364368699_f64 * fabs(self.bR[65]))));
                inputSampleR += (self.bR[66]
                    * (0.0052696423037357299_f64 - (0.043641026611364098_f64 * fabs(self.bR[66]))));
                inputSampleR -= (self.bR[67]
                    * (0.0030098437384819998_f64 + (0.097427378412788798_f64 * fabs(self.bR[67]))));
                inputSampleR -= (self.bR[68]
                    * (0.0041361676957669402_f64 + (0.14380661694523073_f64 * fabs(self.bR[68]))));
                inputSampleR -= (self.bR[69]
                    * (0.0058876903493141897_f64 + (0.16012843578892538_f64 * fabs(self.bR[69]))));
                inputSampleR -= (self.bR[70]
                    * (0.0068858823945058103_f64 + (0.14074464279305798_f64 * fabs(self.bR[70]))));
                inputSampleR -= (self.bR[71]
                    * (0.022773079929263151_f64 + (0.079147521918013664_f64 * fabs(self.bR[71]))));
                inputSampleR -= (self.bR[72]
                    * (0.046271660911808767_f64 - (0.0019278726806720801_f64 * fabs(self.bR[72]))));
                inputSampleR -= (self.bR[73]
                    * (0.055620458974557863_f64 - (0.059328687276657473_f64 * fabs(self.bR[73]))));
                inputSampleR -= (self.bR[74]
                    * (0.051342437849221649_f64 - (0.082453347988680897_f64 * fabs(self.bR[74]))));
                inputSampleR -= (self.bR[75]
                    * (0.047194094722399188_f64 - (0.074986806292538247_f64 * fabs(self.bR[75]))));
                inputSampleR -= (self.bR[76]
                    * (0.058897389142664153_f64 - (0.061161270180436968_f64 * fabs(self.bR[76]))));
                inputSampleR -= (self.bR[77]
                    * (0.09428363535111127_f64 - (0.065358688678638338_f64 * fabs(self.bR[77]))));
                inputSampleR -= (self.bR[78]
                    * (0.15181756953225126_f64 - (0.08982979655234427_f64 * fabs(self.bR[78]))));
                inputSampleR -= (self.bR[79]
                    * (0.2087896945603667_f64 - (0.10761070891499538_f64 * fabs(self.bR[79]))));
                inputSampleR -= (self.bR[80]
                    * (0.2264788558181379_f64 - (0.084625425103491247_f64 * fabs(self.bR[80]))));
                inputSampleR -= (self.bR[81]
                    * (0.19723482443646323_f64 - (0.02665160920736287_f64 * fabs(self.bR[81]))));
                inputSampleR -= (self.bR[82]
                    * (0.16441643451155163_f64 + (0.02314691954338197_f64 * fabs(self.bR[82]))));
                inputSampleR -= (self.bR[83]
                    * (0.15201914054931515_f64 + (0.044249034938868392_f64 * fabs(self.bR[83]))));
                inputSampleR -= (self.bR[84]
                    * (0.15454370641307855_f64 + (0.042232037979130083_f64 * fabs(self.bR[84]))));
                temp = ((inputSampleR + self.smoothCabBR) / 3_f64);
                self.smoothCabBR = inputSampleR;
                inputSampleR = (temp / 4_f64);
                randy =
                    ((((self.fpdR) as f64) / ((4294967295_u32) as f64)) * 0.057000000000000002_f64);
                drySampleR =
                    (((((inputSampleR * (1_f64 - randy)) + (self.lastCabSampleR * randy)) * wet)
                        + (drySampleR * (1_f64 - wet)))
                        * outputlevel);
                self.lastCabSampleR = inputSampleR;
                inputSampleR = drySampleR;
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
            'sw1: {
                let __sw = cycleEnd;
                let mut __ft = false;
                let __any = matches!(__sw, 4 | 3 | 2 | 1);
                if __ft || matches!(__sw, 4) {
                    __ft = true;
                    self.lastRefL[8] = inputSampleL;
                    inputSampleL = ((inputSampleL + self.lastRefL[7]) * 0.5_f64);
                    self.lastRefL[7] = self.lastRefL[8];
                    self.lastRefR[8] = inputSampleR;
                    inputSampleR = ((inputSampleR + self.lastRefR[7]) * 0.5_f64);
                    self.lastRefR[7] = self.lastRefR[8];
                }
                if __ft || matches!(__sw, 3) {
                    __ft = true;
                    self.lastRefL[8] = inputSampleL;
                    inputSampleL = ((inputSampleL + self.lastRefL[6]) * 0.5_f64);
                    self.lastRefL[6] = self.lastRefL[8];
                    self.lastRefR[8] = inputSampleR;
                    inputSampleR = ((inputSampleR + self.lastRefR[6]) * 0.5_f64);
                    self.lastRefR[6] = self.lastRefR[8];
                }
                if __ft || matches!(__sw, 2) {
                    __ft = true;
                    self.lastRefL[8] = inputSampleL;
                    inputSampleL = ((inputSampleL + self.lastRefL[5]) * 0.5_f64);
                    self.lastRefL[5] = self.lastRefL[8];
                    self.lastRefR[8] = inputSampleR;
                    inputSampleR = ((inputSampleR + self.lastRefR[5]) * 0.5_f64);
                    self.lastRefR[5] = self.lastRefR[8];
                }
                if __ft || matches!(__sw, 1) {
                    __ft = true;
                    break 'sw1;
                }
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
