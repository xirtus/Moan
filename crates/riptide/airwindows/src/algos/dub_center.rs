// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows DubCenter: port of `libs/airwindows/src/{DubCenter.h, DubCenter.cpp, DubCenterProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 10;

pub struct DubCenter {
    pub base: AwBase,
    iirDriveSampleAL: f64,
    iirDriveSampleBL: f64,
    iirDriveSampleCL: f64,
    iirDriveSampleDL: f64,
    iirDriveSampleEL: f64,
    iirDriveSampleFL: f64,
    iirDriveSampleAR: f64,
    iirDriveSampleBR: f64,
    iirDriveSampleCR: f64,
    iirDriveSampleDR: f64,
    iirDriveSampleER: f64,
    iirDriveSampleFR: f64,
    flip: bool,
    bflip: i32,
    WasNegative: bool,
    SubOctave: bool,
    iirHeadBumpA: f64,
    iirHeadBumpB: f64,
    iirHeadBumpC: f64,
    iirSubBumpA: f64,
    iirSubBumpB: f64,
    iirSubBumpC: f64,
    lastHeadBump: f64,
    lastSubBump: f64,
    iirSampleA: f64,
    iirSampleB: f64,
    iirSampleC: f64,
    iirSampleD: f64,
    iirSampleE: f64,
    iirSampleF: f64,
    iirSampleG: f64,
    iirSampleH: f64,
    iirSampleI: f64,
    iirSampleJ: f64,
    iirSampleK: f64,
    iirSampleL: f64,
    iirSampleM: f64,
    iirSampleN: f64,
    iirSampleO: f64,
    iirSampleP: f64,
    iirSampleQ: f64,
    iirSampleR: f64,
    iirSampleS: f64,
    iirSampleT: f64,
    iirSampleU: f64,
    iirSampleV: f64,
    iirSampleW: f64,
    iirSampleX: f64,
    iirSampleY: f64,
    iirSampleZ: f64,
    oscGate: f64,
    fpNShapeL: f64,
    fpNShapeR: f64,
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
    static_noisesourceL: i32,
    static_noisesourceR: i32,
}

impl DubCenter {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(DubCenter {
            base: AwBase::new(10),
            iirDriveSampleAL: 0.0,
            iirDriveSampleBL: 0.0,
            iirDriveSampleCL: 0.0,
            iirDriveSampleDL: 0.0,
            iirDriveSampleEL: 0.0,
            iirDriveSampleFL: 0.0,
            iirDriveSampleAR: 0.0,
            iirDriveSampleBR: 0.0,
            iirDriveSampleCR: 0.0,
            iirDriveSampleDR: 0.0,
            iirDriveSampleER: 0.0,
            iirDriveSampleFR: 0.0,
            flip: false,
            bflip: 0,
            WasNegative: false,
            SubOctave: false,
            iirHeadBumpA: 0.0,
            iirHeadBumpB: 0.0,
            iirHeadBumpC: 0.0,
            iirSubBumpA: 0.0,
            iirSubBumpB: 0.0,
            iirSubBumpC: 0.0,
            lastHeadBump: 0.0,
            lastSubBump: 0.0,
            iirSampleA: 0.0,
            iirSampleB: 0.0,
            iirSampleC: 0.0,
            iirSampleD: 0.0,
            iirSampleE: 0.0,
            iirSampleF: 0.0,
            iirSampleG: 0.0,
            iirSampleH: 0.0,
            iirSampleI: 0.0,
            iirSampleJ: 0.0,
            iirSampleK: 0.0,
            iirSampleL: 0.0,
            iirSampleM: 0.0,
            iirSampleN: 0.0,
            iirSampleO: 0.0,
            iirSampleP: 0.0,
            iirSampleQ: 0.0,
            iirSampleR: 0.0,
            iirSampleS: 0.0,
            iirSampleT: 0.0,
            iirSampleU: 0.0,
            iirSampleV: 0.0,
            iirSampleW: 0.0,
            iirSampleX: 0.0,
            iirSampleY: 0.0,
            iirSampleZ: 0.0,
            oscGate: 0.0,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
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
            static_noisesourceL: 0,
            static_noisesourceR: 850010,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.75_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((0.5_f64) as f32);
        self.E = ((0.5_f64) as f32);
        self.F = ((0.5_f64) as f32);
        self.G = ((0.25_f64) as f32);
        self.H = ((0.25_f64) as f32);
        self.I = ((0.75_f64) as f32);
        self.J = ((0.5_f64) as f32);
        self.WasNegative = false;
        self.SubOctave = false;
        self.flip = false;
        self.bflip = 0;
        self.iirDriveSampleAL = 0_f64;
        self.iirDriveSampleBL = 0_f64;
        self.iirDriveSampleCL = 0_f64;
        self.iirDriveSampleDL = 0_f64;
        self.iirDriveSampleEL = 0_f64;
        self.iirDriveSampleFL = 0_f64;
        self.iirDriveSampleAR = 0_f64;
        self.iirDriveSampleBR = 0_f64;
        self.iirDriveSampleCR = 0_f64;
        self.iirDriveSampleDR = 0_f64;
        self.iirDriveSampleER = 0_f64;
        self.iirDriveSampleFR = 0_f64;
        self.iirHeadBumpA = 0_f64;
        self.iirHeadBumpB = 0_f64;
        self.iirHeadBumpC = 0_f64;
        self.iirSubBumpA = 0_f64;
        self.iirSubBumpB = 0_f64;
        self.iirSubBumpC = 0_f64;
        self.lastHeadBump = 0_f64;
        self.lastSubBump = 0_f64;
        self.iirSampleA = 0_f64;
        self.iirSampleB = 0_f64;
        self.iirSampleC = 0_f64;
        self.iirSampleD = 0_f64;
        self.iirSampleE = 0_f64;
        self.iirSampleF = 0_f64;
        self.iirSampleG = 0_f64;
        self.iirSampleH = 0_f64;
        self.iirSampleI = 0_f64;
        self.iirSampleJ = 0_f64;
        self.iirSampleK = 0_f64;
        self.iirSampleL = 0_f64;
        self.iirSampleM = 0_f64;
        self.iirSampleN = 0_f64;
        self.iirSampleO = 0_f64;
        self.iirSampleP = 0_f64;
        self.iirSampleQ = 0_f64;
        self.iirSampleR = 0_f64;
        self.iirSampleS = 0_f64;
        self.iirSampleT = 0_f64;
        self.iirSampleU = 0_f64;
        self.iirSampleV = 0_f64;
        self.iirSampleW = 0_f64;
        self.iirSampleX = 0_f64;
        self.iirSampleY = 0_f64;
        self.iirSampleZ = 0_f64;
        self.oscGate = 1_f64;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for DubCenter {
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
                    vst_strncpy(text, "Treble Grind");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Grind Output");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Crossover");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Bass Drive");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Bass Voicing");
                    break 'sw1;
                }
                5 => {
                    vst_strncpy(text, "Bass Output");
                    break 'sw1;
                }
                6 => {
                    vst_strncpy(text, "Sub Drive");
                    break 'sw1;
                }
                7 => {
                    vst_strncpy(text, "Sub Voicing");
                    break 'sw1;
                }
                8 => {
                    vst_strncpy(text, "Sub Output");
                    break 'sw1;
                }
                9 => {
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
                5 => {
                    self.base.float2string(
                        ((((((if isExternal { extVal } else { self.F }) as f64) * 2_f64) - 1_f64)
                            * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                6 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.G }) as f64) * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                7 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.H }) as f64) * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                8 => {
                    self.base.float2string(
                        ((((((if isExternal { extVal } else { self.I }) as f64) * 2_f64) - 1_f64)
                            * 100_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                9 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.J }) as f64) * 100_f64) as f32),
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
                0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 => {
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
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut driveone: f64 = pow((((self.A) as f64) * 3_f64), ((2) as f64));
        let mut driveoutput: f64 = ((((self.B) as f64) * 2_f64) - 1_f64);
        let mut iirAmount: f64 = (((((self.C) as f64) * 0.33000000000000002_f64)
            + 0.10000000000000001_f64)
            / overallscale);
        let mut ataLowpassL: f64 = 0.0;
        let mut ataLowpassR: f64 = 0.0;
        let mut ataLowpass: f64 = 0.0;
        let mut randy: f64 = 0.0;
        let mut invrandy: f64 = 0.0;
        let mut HeadBump: f64 = 0_f64;
        let mut BassGain: f64 = (((self.D) as f64) * 0.10000000000000001_f64);
        let mut HeadBumpFreq: f64 =
            (((((self.E) as f64) * 0.10000000000000001_f64) + 1.0E-4_f64) / overallscale);
        let mut iirBmount: f64 = (HeadBumpFreq / 44.100000000000001_f64);
        let mut altBmount: f64 = (1_f64 - iirBmount);
        let mut BassOutGain: f64 = ((((self.F) as f64) * 2_f64) - 1_f64);
        let mut SubBump: f64 = 0_f64;
        let mut SubGain: f64 = (((self.G) as f64) * 0.10000000000000001_f64);
        let mut SubBumpFreq: f64 =
            (((((self.H) as f64) * 0.10000000000000001_f64) + 1.0E-4_f64) / overallscale);
        let mut iirCmount: f64 = (SubBumpFreq / 44.100000000000001_f64);
        let mut altCmount: f64 = (1_f64 - iirCmount);
        let mut SubOutGain: f64 = ((((self.I) as f64) * 2_f64) - 1_f64);
        let mut clamp: f64 = 0_f64;
        let mut out: f64 = 0.0;
        let mut fuzz: f64 = 0.111_f64;
        let mut wet: f64 = ((self.J) as f64);
        let mut dry: f64 = (1_f64 - wet);
        let mut glitch: f64 = 0.59999999999999998_f64;
        let mut tempSample: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut residue: i32 = 0;
            let mut applyresidue: f64 = 0.0;
            self.static_noisesourceL = (self.static_noisesourceL % 1700021);
            self.static_noisesourceL = self.static_noisesourceL.wrapping_add(1);
            residue = (self.static_noisesourceL).wrapping_mul(self.static_noisesourceL);
            residue = (residue % 170003);
            residue = (residue).wrapping_mul(residue);
            residue = (residue % 17011);
            residue = (residue).wrapping_mul(residue);
            residue = (residue % 1709);
            residue = (residue).wrapping_mul(residue);
            residue = (residue % 173);
            residue = (residue).wrapping_mul(residue);
            residue = (residue % 17);
            applyresidue = ((residue) as f64);
            applyresidue *= 1.0E-8_f64;
            applyresidue *= 1.0E-8_f64;
            inputSampleL += applyresidue;
            if ((inputSampleL < 1.2000000000000001E-38_f64)
                && ((-inputSampleL) < 1.2000000000000001E-38_f64))
            {
                inputSampleL -= applyresidue;
            }
            self.static_noisesourceR = (self.static_noisesourceR % 1700021);
            self.static_noisesourceR = self.static_noisesourceR.wrapping_add(1);
            residue = (self.static_noisesourceR).wrapping_mul(self.static_noisesourceR);
            residue = (residue % 170003);
            residue = (residue).wrapping_mul(residue);
            residue = (residue % 17011);
            residue = (residue).wrapping_mul(residue);
            residue = (residue % 1709);
            residue = (residue).wrapping_mul(residue);
            residue = (residue % 173);
            residue = (residue).wrapping_mul(residue);
            residue = (residue % 17);
            applyresidue = ((residue) as f64);
            applyresidue *= 1.0E-8_f64;
            applyresidue *= 1.0E-8_f64;
            inputSampleR += applyresidue;
            if ((inputSampleR < 1.2000000000000001E-38_f64)
                && ((-inputSampleR) < 1.2000000000000001E-38_f64))
            {
                inputSampleR -= applyresidue;
            }
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            self.oscGate += fabs(((inputSampleL + inputSampleR) * 5_f64));
            self.oscGate -= 0.001_f64;
            if (self.oscGate > 1_f64) {
                self.oscGate = 1_f64;
            }
            if (self.oscGate < ((0) as f64)) {
                self.oscGate = ((0) as f64);
            }
            clamp = (1_f64 - self.oscGate);
            clamp *= 1.0000000000000001E-5_f64;
            if self.flip {
                tempSample = inputSampleL;
                self.iirDriveSampleAL = ((self.iirDriveSampleAL * (((1) as f64) - iirAmount))
                    + (inputSampleL * iirAmount));
                inputSampleL -= self.iirDriveSampleAL;
                self.iirDriveSampleCL = ((self.iirDriveSampleCL * (((1) as f64) - iirAmount))
                    + (inputSampleL * iirAmount));
                inputSampleL -= self.iirDriveSampleCL;
                self.iirDriveSampleEL = ((self.iirDriveSampleEL * (((1) as f64) - iirAmount))
                    + (inputSampleL * iirAmount));
                inputSampleL -= self.iirDriveSampleEL;
                ataLowpassL = (tempSample - inputSampleL);
                tempSample = inputSampleR;
                self.iirDriveSampleAR = ((self.iirDriveSampleAR * (((1) as f64) - iirAmount))
                    + (inputSampleR * iirAmount));
                inputSampleR -= self.iirDriveSampleAR;
                self.iirDriveSampleCR = ((self.iirDriveSampleCR * (((1) as f64) - iirAmount))
                    + (inputSampleR * iirAmount));
                inputSampleR -= self.iirDriveSampleCR;
                self.iirDriveSampleER = ((self.iirDriveSampleER * (((1) as f64) - iirAmount))
                    + (inputSampleR * iirAmount));
                inputSampleR -= self.iirDriveSampleER;
                ataLowpassR = (tempSample - inputSampleR);
            } else {
                tempSample = inputSampleL;
                self.iirDriveSampleBL = ((self.iirDriveSampleBL * (((1) as f64) - iirAmount))
                    + (inputSampleL * iirAmount));
                inputSampleL -= self.iirDriveSampleBL;
                self.iirDriveSampleDL = ((self.iirDriveSampleDL * (((1) as f64) - iirAmount))
                    + (inputSampleL * iirAmount));
                inputSampleL -= self.iirDriveSampleDL;
                self.iirDriveSampleFL = ((self.iirDriveSampleFL * (((1) as f64) - iirAmount))
                    + (inputSampleL * iirAmount));
                inputSampleL -= self.iirDriveSampleFL;
                ataLowpassL = (tempSample - inputSampleL);
                tempSample = inputSampleR;
                self.iirDriveSampleBR = ((self.iirDriveSampleBR * (((1) as f64) - iirAmount))
                    + (inputSampleR * iirAmount));
                inputSampleR -= self.iirDriveSampleBR;
                self.iirDriveSampleDR = ((self.iirDriveSampleDR * (((1) as f64) - iirAmount))
                    + (inputSampleR * iirAmount));
                inputSampleR -= self.iirDriveSampleDR;
                self.iirDriveSampleFR = ((self.iirDriveSampleFR * (((1) as f64) - iirAmount))
                    + (inputSampleR * iirAmount));
                inputSampleR -= self.iirDriveSampleFR;
                ataLowpassR = (tempSample - inputSampleR);
            }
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
            out = driveone;
            while (out > glitch) {
                out -= glitch;
                inputSampleL -= ((inputSampleL * (fabs(inputSampleL) * glitch))
                    * (fabs(inputSampleL) * glitch));
                inputSampleL *= (1_f64 + glitch);
            }
            inputSampleL -=
                ((inputSampleL * (fabs(inputSampleL) * out)) * (fabs(inputSampleL) * out));
            inputSampleL *= (1_f64 + out);
            out = driveone;
            while (out > glitch) {
                out -= glitch;
                inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * glitch))
                    * (fabs(inputSampleR) * glitch));
                inputSampleR *= (1_f64 + glitch);
            }
            inputSampleR -=
                ((inputSampleR * (fabs(inputSampleR) * out)) * (fabs(inputSampleR) * out));
            inputSampleR *= (1_f64 + out);
            ataLowpass = ((ataLowpassL + ataLowpassR) / 2_f64);
            if (ataLowpass > ((0) as f64)) {
                if self.WasNegative {
                    self.SubOctave = (!self.SubOctave);
                }
                self.WasNegative = false;
            } else {
                self.WasNegative = true;
            }
            randy = ((((self.base.rand()) as f64) / ((2147483647) as f64)) * fuzz);
            invrandy = (1_f64 - randy);
            randy /= 2_f64;
            self.iirSampleA = ((self.iirSampleA * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleA;
            self.iirSampleB = ((self.iirSampleB * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleB;
            self.iirSampleC = ((self.iirSampleC * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleC;
            self.iirSampleD = ((self.iirSampleD * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleD;
            self.iirSampleE = ((self.iirSampleE * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleE;
            self.iirSampleF = ((self.iirSampleF * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleF;
            self.iirSampleG = ((self.iirSampleG * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleG;
            self.iirSampleH = ((self.iirSampleH * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleH;
            self.iirSampleI = ((self.iirSampleI * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleI;
            self.iirSampleJ = ((self.iirSampleJ * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleJ;
            self.iirSampleK = ((self.iirSampleK * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleK;
            self.iirSampleL = ((self.iirSampleL * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleL;
            self.iirSampleM = ((self.iirSampleM * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleM;
            self.iirSampleN = ((self.iirSampleN * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleN;
            self.iirSampleO = ((self.iirSampleO * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleO;
            self.iirSampleP = ((self.iirSampleP * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleP;
            self.iirSampleQ = ((self.iirSampleQ * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleQ;
            self.iirSampleR = ((self.iirSampleR * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleR;
            self.iirSampleS = ((self.iirSampleS * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleS;
            self.iirSampleT = ((self.iirSampleT * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleT;
            self.iirSampleU = ((self.iirSampleU * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleU;
            self.iirSampleV = ((self.iirSampleV * altBmount) + (ataLowpass * iirBmount));
            ataLowpass -= self.iirSampleV;
            'sw1: {
                let __sw = self.bflip;
                match __sw {
                    1 => {
                        self.iirHeadBumpA += (ataLowpass * BassGain);
                        self.iirHeadBumpA -= (((self.iirHeadBumpA * self.iirHeadBumpA)
                            * self.iirHeadBumpA)
                            * HeadBumpFreq);
                        self.iirHeadBumpA = (((invrandy * self.iirHeadBumpA)
                            + (randy * self.iirHeadBumpB))
                            + (randy * self.iirHeadBumpC));
                        if (self.iirHeadBumpA > ((0) as f64)) {
                            self.iirHeadBumpA -= clamp;
                        }
                        if (self.iirHeadBumpA < ((0) as f64)) {
                            self.iirHeadBumpA += clamp;
                        }
                        HeadBump = self.iirHeadBumpA;
                        break 'sw1;
                    }
                    2 => {
                        self.iirHeadBumpB += (ataLowpass * BassGain);
                        self.iirHeadBumpB -= (((self.iirHeadBumpB * self.iirHeadBumpB)
                            * self.iirHeadBumpB)
                            * HeadBumpFreq);
                        self.iirHeadBumpB = (((randy * self.iirHeadBumpA)
                            + (invrandy * self.iirHeadBumpB))
                            + (randy * self.iirHeadBumpC));
                        if (self.iirHeadBumpB > ((0) as f64)) {
                            self.iirHeadBumpB -= clamp;
                        }
                        if (self.iirHeadBumpB < ((0) as f64)) {
                            self.iirHeadBumpB += clamp;
                        }
                        HeadBump = self.iirHeadBumpB;
                        break 'sw1;
                    }
                    3 => {
                        self.iirHeadBumpC += (ataLowpass * BassGain);
                        self.iirHeadBumpC -= (((self.iirHeadBumpC * self.iirHeadBumpC)
                            * self.iirHeadBumpC)
                            * HeadBumpFreq);
                        self.iirHeadBumpC = (((randy * self.iirHeadBumpA)
                            + (randy * self.iirHeadBumpB))
                            + (invrandy * self.iirHeadBumpC));
                        if (self.iirHeadBumpC > ((0) as f64)) {
                            self.iirHeadBumpC -= clamp;
                        }
                        if (self.iirHeadBumpC < ((0) as f64)) {
                            self.iirHeadBumpC += clamp;
                        }
                        HeadBump = self.iirHeadBumpC;
                        break 'sw1;
                    }
                    _ => {}
                }
            }
            self.iirSampleW = ((self.iirSampleW * altBmount) + (HeadBump * iirBmount));
            HeadBump -= self.iirSampleW;
            self.iirSampleX = ((self.iirSampleX * altBmount) + (HeadBump * iirBmount));
            HeadBump -= self.iirSampleX;
            SubBump = HeadBump;
            self.iirSampleY = ((self.iirSampleY * altCmount) + (SubBump * iirCmount));
            SubBump -= self.iirSampleY;
            SubBump = fabs(SubBump);
            if (((self.SubOctave) as i32) == ((false) as i32)) {
                SubBump = (-SubBump);
            }
            'sw2: {
                let __sw = self.bflip;
                match __sw {
                    1 => {
                        self.iirSubBumpA += (SubBump * SubGain);
                        self.iirSubBumpA -= (((self.iirSubBumpA * self.iirSubBumpA)
                            * self.iirSubBumpA)
                            * SubBumpFreq);
                        self.iirSubBumpA = (((invrandy * self.iirSubBumpA)
                            + (randy * self.iirSubBumpB))
                            + (randy * self.iirSubBumpC));
                        if (self.iirSubBumpA > ((0) as f64)) {
                            self.iirSubBumpA -= clamp;
                        }
                        if (self.iirSubBumpA < ((0) as f64)) {
                            self.iirSubBumpA += clamp;
                        }
                        SubBump = self.iirSubBumpA;
                        break 'sw2;
                    }
                    2 => {
                        self.iirSubBumpB += (SubBump * SubGain);
                        self.iirSubBumpB -= (((self.iirSubBumpB * self.iirSubBumpB)
                            * self.iirSubBumpB)
                            * SubBumpFreq);
                        self.iirSubBumpB = (((randy * self.iirSubBumpA)
                            + (invrandy * self.iirSubBumpB))
                            + (randy * self.iirSubBumpC));
                        if (self.iirSubBumpB > ((0) as f64)) {
                            self.iirSubBumpB -= clamp;
                        }
                        if (self.iirSubBumpB < ((0) as f64)) {
                            self.iirSubBumpB += clamp;
                        }
                        SubBump = self.iirSubBumpB;
                        break 'sw2;
                    }
                    3 => {
                        self.iirSubBumpC += (SubBump * SubGain);
                        self.iirSubBumpC -= (((self.iirSubBumpC * self.iirSubBumpC)
                            * self.iirSubBumpC)
                            * SubBumpFreq);
                        self.iirSubBumpC = (((randy * self.iirSubBumpA)
                            + (randy * self.iirSubBumpB))
                            + (invrandy * self.iirSubBumpC));
                        if (self.iirSubBumpC > ((0) as f64)) {
                            self.iirSubBumpC -= clamp;
                        }
                        if (self.iirSubBumpC < ((0) as f64)) {
                            self.iirSubBumpC += clamp;
                        }
                        SubBump = self.iirSubBumpC;
                        break 'sw2;
                    }
                    _ => {}
                }
            }
            self.iirSampleZ = ((self.iirSampleZ * altCmount) + (SubBump * iirCmount));
            SubBump -= self.iirSampleZ;
            inputSampleL *= driveoutput;
            inputSampleR *= driveoutput;
            inputSampleL += ((HeadBump + self.lastHeadBump) * BassOutGain);
            inputSampleL += ((SubBump + self.lastSubBump) * SubOutGain);
            inputSampleR += ((HeadBump + self.lastHeadBump) * BassOutGain);
            inputSampleR += ((SubBump + self.lastSubBump) * SubOutGain);
            self.lastHeadBump = HeadBump;
            self.lastSubBump = SubBump;
            if (wet != 1_f64) {
                inputSampleL = ((inputSampleL * wet) + (drySampleL * dry));
                inputSampleR = ((inputSampleR * wet) + (drySampleR * dry));
            }
            self.flip = (!self.flip);
            self.bflip = self.bflip.wrapping_add(1);
            if ((self.bflip < 1) || (self.bflip > 3)) {
                self.bflip = 1;
            }
            let mut expon: i32 = 0;
            let _ = frexpf(((inputSampleL) as f32), &mut expon);
            let mut dither: f64 = ((((self.base.rand()) as f64)
                / (((2147483647) as f64) * 7.7371252455336267E+25_f64))
                * pow(((2) as f64), (((expon).wrapping_add(62)) as f64)));
            inputSampleL += (dither - self.fpNShapeL);
            self.fpNShapeL = dither;
            let _ = frexpf(((inputSampleR) as f32), &mut expon);
            dither = ((((self.base.rand()) as f64)
                / (((2147483647) as f64) * 7.7371252455336267E+25_f64))
                * pow(((2) as f64), (((expon).wrapping_add(62)) as f64)));
            inputSampleR += (dither - self.fpNShapeR);
            self.fpNShapeR = dither;
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
