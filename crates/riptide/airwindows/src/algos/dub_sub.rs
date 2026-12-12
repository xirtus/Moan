// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows DubSub: port of `libs/airwindows/src/{DubSub.h, DubSub.cpp, DubSubProc.cpp}` as shipped in Surge XT.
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

pub struct DubSub {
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
    WasNegativeL: bool,
    SubOctaveL: bool,
    WasNegativeR: bool,
    SubOctaveR: bool,
    iirHeadBumpAL: f64,
    iirHeadBumpBL: f64,
    iirHeadBumpCL: f64,
    iirHeadBumpAR: f64,
    iirHeadBumpBR: f64,
    iirHeadBumpCR: f64,
    iirSubBumpAL: f64,
    iirSubBumpBL: f64,
    iirSubBumpCL: f64,
    iirSubBumpAR: f64,
    iirSubBumpBR: f64,
    iirSubBumpCR: f64,
    lastHeadBumpL: f64,
    lastSubBumpL: f64,
    lastHeadBumpR: f64,
    lastSubBumpR: f64,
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
    iirSampleML: f64,
    iirSampleNL: f64,
    iirSampleOL: f64,
    iirSamplePL: f64,
    iirSampleQL: f64,
    iirSampleRL: f64,
    iirSampleSL: f64,
    iirSampleTL: f64,
    iirSampleUL: f64,
    iirSampleVL: f64,
    iirSampleWL: f64,
    iirSampleXL: f64,
    iirSampleYL: f64,
    iirSampleZL: f64,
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
    iirSampleMR: f64,
    iirSampleNR: f64,
    iirSampleOR: f64,
    iirSamplePR: f64,
    iirSampleQR: f64,
    iirSampleRR: f64,
    iirSampleSR: f64,
    iirSampleTR: f64,
    iirSampleUR: f64,
    iirSampleVR: f64,
    iirSampleWR: f64,
    iirSampleXR: f64,
    iirSampleYR: f64,
    iirSampleZR: f64,
    oscGateL: f64,
    oscGateR: f64,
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

impl DubSub {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(DubSub {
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
            WasNegativeL: false,
            SubOctaveL: false,
            WasNegativeR: false,
            SubOctaveR: false,
            iirHeadBumpAL: 0.0,
            iirHeadBumpBL: 0.0,
            iirHeadBumpCL: 0.0,
            iirHeadBumpAR: 0.0,
            iirHeadBumpBR: 0.0,
            iirHeadBumpCR: 0.0,
            iirSubBumpAL: 0.0,
            iirSubBumpBL: 0.0,
            iirSubBumpCL: 0.0,
            iirSubBumpAR: 0.0,
            iirSubBumpBR: 0.0,
            iirSubBumpCR: 0.0,
            lastHeadBumpL: 0.0,
            lastSubBumpL: 0.0,
            lastHeadBumpR: 0.0,
            lastSubBumpR: 0.0,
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
            iirSampleML: 0.0,
            iirSampleNL: 0.0,
            iirSampleOL: 0.0,
            iirSamplePL: 0.0,
            iirSampleQL: 0.0,
            iirSampleRL: 0.0,
            iirSampleSL: 0.0,
            iirSampleTL: 0.0,
            iirSampleUL: 0.0,
            iirSampleVL: 0.0,
            iirSampleWL: 0.0,
            iirSampleXL: 0.0,
            iirSampleYL: 0.0,
            iirSampleZL: 0.0,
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
            iirSampleMR: 0.0,
            iirSampleNR: 0.0,
            iirSampleOR: 0.0,
            iirSamplePR: 0.0,
            iirSampleQR: 0.0,
            iirSampleRR: 0.0,
            iirSampleSR: 0.0,
            iirSampleTR: 0.0,
            iirSampleUR: 0.0,
            iirSampleVR: 0.0,
            iirSampleWR: 0.0,
            iirSampleXR: 0.0,
            iirSampleYR: 0.0,
            iirSampleZR: 0.0,
            oscGateL: 0.0,
            oscGateR: 0.0,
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
        self.WasNegativeL = false;
        self.SubOctaveL = false;
        self.WasNegativeR = false;
        self.SubOctaveR = false;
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
        self.iirHeadBumpAL = 0_f64;
        self.iirHeadBumpBL = 0_f64;
        self.iirHeadBumpCL = 0_f64;
        self.iirHeadBumpAR = 0_f64;
        self.iirHeadBumpBR = 0_f64;
        self.iirHeadBumpCR = 0_f64;
        self.iirSubBumpAL = 0_f64;
        self.iirSubBumpBL = 0_f64;
        self.iirSubBumpCL = 0_f64;
        self.iirSubBumpAR = 0_f64;
        self.iirSubBumpBR = 0_f64;
        self.iirSubBumpCR = 0_f64;
        self.lastHeadBumpL = 0_f64;
        self.lastSubBumpL = 0_f64;
        self.lastHeadBumpR = 0_f64;
        self.lastSubBumpR = 0_f64;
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
        self.iirSampleML = 0_f64;
        self.iirSampleNL = 0_f64;
        self.iirSampleOL = 0_f64;
        self.iirSamplePL = 0_f64;
        self.iirSampleQL = 0_f64;
        self.iirSampleRL = 0_f64;
        self.iirSampleSL = 0_f64;
        self.iirSampleTL = 0_f64;
        self.iirSampleUL = 0_f64;
        self.iirSampleVL = 0_f64;
        self.iirSampleWL = 0_f64;
        self.iirSampleXL = 0_f64;
        self.iirSampleYL = 0_f64;
        self.iirSampleZL = 0_f64;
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
        self.iirSampleMR = 0_f64;
        self.iirSampleNR = 0_f64;
        self.iirSampleOR = 0_f64;
        self.iirSamplePR = 0_f64;
        self.iirSampleQR = 0_f64;
        self.iirSampleRR = 0_f64;
        self.iirSampleSR = 0_f64;
        self.iirSampleTR = 0_f64;
        self.iirSampleUR = 0_f64;
        self.iirSampleVR = 0_f64;
        self.iirSampleWR = 0_f64;
        self.iirSampleXR = 0_f64;
        self.iirSampleYR = 0_f64;
        self.iirSampleZR = 0_f64;
        self.oscGateL = 1_f64;
        self.oscGateR = 1_f64;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for DubSub {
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
        let mut randyL: f64 = 0.0;
        let mut invrandyL: f64 = 0.0;
        let mut randyR: f64 = 0.0;
        let mut invrandyR: f64 = 0.0;
        let mut HeadBumpL: f64 = 0_f64;
        let mut HeadBumpR: f64 = 0_f64;
        let mut BassGain: f64 = (((self.D) as f64) * 0.10000000000000001_f64);
        let mut HeadBumpFreq: f64 =
            (((((self.E) as f64) * 0.10000000000000001_f64) + 1.0E-4_f64) / overallscale);
        let mut iirBmount: f64 = (HeadBumpFreq / 44.100000000000001_f64);
        let mut altBmount: f64 = (1_f64 - iirBmount);
        let mut BassOutGain: f64 = ((((self.F) as f64) * 2_f64) - 1_f64);
        let mut SubBumpL: f64 = 0_f64;
        let mut SubBumpR: f64 = 0_f64;
        let mut SubGain: f64 = (((self.G) as f64) * 0.10000000000000001_f64);
        let mut SubBumpFreq: f64 =
            (((((self.H) as f64) * 0.10000000000000001_f64) + 1.0E-4_f64) / overallscale);
        let mut iirCmount: f64 = (SubBumpFreq / 44.100000000000001_f64);
        let mut altCmount: f64 = (1_f64 - iirCmount);
        let mut SubOutGain: f64 = ((((self.I) as f64) * 2_f64) - 1_f64);
        let mut clampL: f64 = 0_f64;
        let mut clampR: f64 = 0_f64;
        let mut out: f64 = 0.0;
        let mut fuzz: f64 = 0.111_f64;
        let mut wet: f64 = ((self.J) as f64);
        let mut dry: f64 = (1_f64 - wet);
        let mut glitch: f64 = 0.59999999999999998_f64;
        let mut tempSampleL: f64 = 0.0;
        let mut tempSampleR: f64 = 0.0;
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
            self.oscGateL += fabs((inputSampleL * 10_f64));
            self.oscGateL -= 0.001_f64;
            if (self.oscGateL > 1_f64) {
                self.oscGateL = 1_f64;
            }
            if (self.oscGateL < ((0) as f64)) {
                self.oscGateL = ((0) as f64);
            }
            self.oscGateR += fabs((inputSampleR * 10_f64));
            self.oscGateR -= 0.001_f64;
            if (self.oscGateR > 1_f64) {
                self.oscGateR = 1_f64;
            }
            if (self.oscGateR < ((0) as f64)) {
                self.oscGateR = ((0) as f64);
            }
            clampL = (1_f64 - self.oscGateL);
            clampL *= 1.0000000000000001E-5_f64;
            clampR = (1_f64 - self.oscGateR);
            clampR *= 1.0000000000000001E-5_f64;
            if self.flip {
                tempSampleL = inputSampleL;
                self.iirDriveSampleAL = ((self.iirDriveSampleAL * (((1) as f64) - iirAmount))
                    + (inputSampleL * iirAmount));
                inputSampleL -= self.iirDriveSampleAL;
                self.iirDriveSampleCL = ((self.iirDriveSampleCL * (((1) as f64) - iirAmount))
                    + (inputSampleL * iirAmount));
                inputSampleL -= self.iirDriveSampleCL;
                self.iirDriveSampleEL = ((self.iirDriveSampleEL * (((1) as f64) - iirAmount))
                    + (inputSampleL * iirAmount));
                inputSampleL -= self.iirDriveSampleEL;
                ataLowpassL = (tempSampleL - inputSampleL);
                tempSampleR = inputSampleR;
                self.iirDriveSampleAR = ((self.iirDriveSampleAR * (((1) as f64) - iirAmount))
                    + (inputSampleR * iirAmount));
                inputSampleR -= self.iirDriveSampleAR;
                self.iirDriveSampleCR = ((self.iirDriveSampleCR * (((1) as f64) - iirAmount))
                    + (inputSampleR * iirAmount));
                inputSampleR -= self.iirDriveSampleCR;
                self.iirDriveSampleER = ((self.iirDriveSampleER * (((1) as f64) - iirAmount))
                    + (inputSampleR * iirAmount));
                inputSampleR -= self.iirDriveSampleER;
                ataLowpassR = (tempSampleR - inputSampleR);
            } else {
                tempSampleL = inputSampleL;
                self.iirDriveSampleBL = ((self.iirDriveSampleBL * (((1) as f64) - iirAmount))
                    + (inputSampleL * iirAmount));
                inputSampleL -= self.iirDriveSampleBL;
                self.iirDriveSampleDL = ((self.iirDriveSampleDL * (((1) as f64) - iirAmount))
                    + (inputSampleL * iirAmount));
                inputSampleL -= self.iirDriveSampleDL;
                self.iirDriveSampleFL = ((self.iirDriveSampleFL * (((1) as f64) - iirAmount))
                    + (inputSampleL * iirAmount));
                inputSampleL -= self.iirDriveSampleFL;
                ataLowpassL = (tempSampleL - inputSampleL);
                tempSampleR = inputSampleR;
                self.iirDriveSampleBR = ((self.iirDriveSampleBR * (((1) as f64) - iirAmount))
                    + (inputSampleR * iirAmount));
                inputSampleR -= self.iirDriveSampleBR;
                self.iirDriveSampleDR = ((self.iirDriveSampleDR * (((1) as f64) - iirAmount))
                    + (inputSampleR * iirAmount));
                inputSampleR -= self.iirDriveSampleDR;
                self.iirDriveSampleFR = ((self.iirDriveSampleFR * (((1) as f64) - iirAmount))
                    + (inputSampleR * iirAmount));
                inputSampleR -= self.iirDriveSampleFR;
                ataLowpassR = (tempSampleR - inputSampleR);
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
                inputSampleR -= ((inputSampleR * (fabs(inputSampleR) * glitch))
                    * (fabs(inputSampleR) * glitch));
                inputSampleL *= (1_f64 + glitch);
                inputSampleR *= (1_f64 + glitch);
            }
            inputSampleL -=
                ((inputSampleL * (fabs(inputSampleL) * out)) * (fabs(inputSampleL) * out));
            inputSampleR -=
                ((inputSampleR * (fabs(inputSampleR) * out)) * (fabs(inputSampleR) * out));
            inputSampleL *= (1_f64 + out);
            inputSampleR *= (1_f64 + out);
            if (ataLowpassL > ((0) as f64)) {
                if self.WasNegativeL {
                    self.SubOctaveL = (!self.SubOctaveL);
                }
                self.WasNegativeL = false;
            } else {
                self.WasNegativeL = true;
            }
            if (ataLowpassR > ((0) as f64)) {
                if self.WasNegativeR {
                    self.SubOctaveR = (!self.SubOctaveR);
                }
                self.WasNegativeR = false;
            } else {
                self.WasNegativeR = true;
            }
            randyL = ((((self.base.rand()) as f64) / ((2147483647) as f64)) * fuzz);
            invrandyL = (1_f64 - randyL);
            randyL /= 2_f64;
            randyR = ((((self.base.rand()) as f64) / ((2147483647) as f64)) * fuzz);
            invrandyR = (1_f64 - randyR);
            randyR /= 2_f64;
            self.iirSampleAL = ((self.iirSampleAL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleAL;
            self.iirSampleBL = ((self.iirSampleBL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleBL;
            self.iirSampleCL = ((self.iirSampleCL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleCL;
            self.iirSampleDL = ((self.iirSampleDL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleDL;
            self.iirSampleEL = ((self.iirSampleEL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleEL;
            self.iirSampleFL = ((self.iirSampleFL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleFL;
            self.iirSampleGL = ((self.iirSampleGL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleGL;
            self.iirSampleHL = ((self.iirSampleHL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleHL;
            self.iirSampleIL = ((self.iirSampleIL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleIL;
            self.iirSampleJL = ((self.iirSampleJL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleJL;
            self.iirSampleKL = ((self.iirSampleKL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleKL;
            self.iirSampleLL = ((self.iirSampleLL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleLL;
            self.iirSampleML = ((self.iirSampleML * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleML;
            self.iirSampleNL = ((self.iirSampleNL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleNL;
            self.iirSampleOL = ((self.iirSampleOL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleOL;
            self.iirSamplePL = ((self.iirSamplePL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSamplePL;
            self.iirSampleQL = ((self.iirSampleQL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleQL;
            self.iirSampleRL = ((self.iirSampleRL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleRL;
            self.iirSampleSL = ((self.iirSampleSL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleSL;
            self.iirSampleTL = ((self.iirSampleTL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleTL;
            self.iirSampleUL = ((self.iirSampleUL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleUL;
            self.iirSampleVL = ((self.iirSampleVL * altBmount) + (ataLowpassL * iirBmount));
            ataLowpassL -= self.iirSampleVL;
            self.iirSampleAR = ((self.iirSampleAR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleAR;
            self.iirSampleBR = ((self.iirSampleBR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleBR;
            self.iirSampleCR = ((self.iirSampleCR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleCR;
            self.iirSampleDR = ((self.iirSampleDR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleDR;
            self.iirSampleER = ((self.iirSampleER * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleER;
            self.iirSampleFR = ((self.iirSampleFR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleFR;
            self.iirSampleGR = ((self.iirSampleGR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleGR;
            self.iirSampleHR = ((self.iirSampleHR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleHR;
            self.iirSampleIR = ((self.iirSampleIR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleIR;
            self.iirSampleJR = ((self.iirSampleJR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleJR;
            self.iirSampleKR = ((self.iirSampleKR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleKR;
            self.iirSampleLR = ((self.iirSampleLR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleLR;
            self.iirSampleMR = ((self.iirSampleMR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleMR;
            self.iirSampleNR = ((self.iirSampleNR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleNR;
            self.iirSampleOR = ((self.iirSampleOR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleOR;
            self.iirSamplePR = ((self.iirSamplePR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSamplePR;
            self.iirSampleQR = ((self.iirSampleQR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleQR;
            self.iirSampleRR = ((self.iirSampleRR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleRR;
            self.iirSampleSR = ((self.iirSampleSR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleSR;
            self.iirSampleTR = ((self.iirSampleTR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleTR;
            self.iirSampleUR = ((self.iirSampleUR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleUR;
            self.iirSampleVR = ((self.iirSampleVR * altBmount) + (ataLowpassR * iirBmount));
            ataLowpassR -= self.iirSampleVR;
            'sw1: {
                let __sw = self.bflip;
                match __sw {
                    1 => {
                        self.iirHeadBumpAL += (ataLowpassL * BassGain);
                        self.iirHeadBumpAL -= (((self.iirHeadBumpAL * self.iirHeadBumpAL)
                            * self.iirHeadBumpAL)
                            * HeadBumpFreq);
                        self.iirHeadBumpAL = (((invrandyL * self.iirHeadBumpAL)
                            + (randyL * self.iirHeadBumpBL))
                            + (randyL * self.iirHeadBumpCL));
                        if (self.iirHeadBumpAL > ((0) as f64)) {
                            self.iirHeadBumpAL -= clampL;
                        }
                        if (self.iirHeadBumpAL < ((0) as f64)) {
                            self.iirHeadBumpAL += clampL;
                        }
                        HeadBumpL = self.iirHeadBumpAL;
                        self.iirHeadBumpAR += (ataLowpassR * BassGain);
                        self.iirHeadBumpAR -= (((self.iirHeadBumpAR * self.iirHeadBumpAR)
                            * self.iirHeadBumpAR)
                            * HeadBumpFreq);
                        self.iirHeadBumpAR = (((invrandyR * self.iirHeadBumpAR)
                            + (randyR * self.iirHeadBumpBR))
                            + (randyR * self.iirHeadBumpCR));
                        if (self.iirHeadBumpAR > ((0) as f64)) {
                            self.iirHeadBumpAR -= clampR;
                        }
                        if (self.iirHeadBumpAR < ((0) as f64)) {
                            self.iirHeadBumpAR += clampR;
                        }
                        HeadBumpR = self.iirHeadBumpAR;
                        break 'sw1;
                    }
                    2 => {
                        self.iirHeadBumpBL += (ataLowpassL * BassGain);
                        self.iirHeadBumpBL -= (((self.iirHeadBumpBL * self.iirHeadBumpBL)
                            * self.iirHeadBumpBL)
                            * HeadBumpFreq);
                        self.iirHeadBumpBL = (((randyL * self.iirHeadBumpAL)
                            + (invrandyL * self.iirHeadBumpBL))
                            + (randyL * self.iirHeadBumpCL));
                        if (self.iirHeadBumpBL > ((0) as f64)) {
                            self.iirHeadBumpBL -= clampL;
                        }
                        if (self.iirHeadBumpBL < ((0) as f64)) {
                            self.iirHeadBumpBL += clampL;
                        }
                        HeadBumpL = self.iirHeadBumpBL;
                        self.iirHeadBumpBR += (ataLowpassR * BassGain);
                        self.iirHeadBumpBR -= (((self.iirHeadBumpBR * self.iirHeadBumpBR)
                            * self.iirHeadBumpBR)
                            * HeadBumpFreq);
                        self.iirHeadBumpBR = (((randyR * self.iirHeadBumpAR)
                            + (invrandyR * self.iirHeadBumpBR))
                            + (randyR * self.iirHeadBumpCR));
                        if (self.iirHeadBumpBR > ((0) as f64)) {
                            self.iirHeadBumpBR -= clampR;
                        }
                        if (self.iirHeadBumpBR < ((0) as f64)) {
                            self.iirHeadBumpBR += clampR;
                        }
                        HeadBumpR = self.iirHeadBumpBR;
                        break 'sw1;
                    }
                    3 => {
                        self.iirHeadBumpCL += (ataLowpassL * BassGain);
                        self.iirHeadBumpCL -= (((self.iirHeadBumpCL * self.iirHeadBumpCL)
                            * self.iirHeadBumpCL)
                            * HeadBumpFreq);
                        self.iirHeadBumpCL = (((randyL * self.iirHeadBumpAL)
                            + (randyL * self.iirHeadBumpBL))
                            + (invrandyL * self.iirHeadBumpCL));
                        if (self.iirHeadBumpCL > ((0) as f64)) {
                            self.iirHeadBumpCL -= clampL;
                        }
                        if (self.iirHeadBumpCL < ((0) as f64)) {
                            self.iirHeadBumpCL += clampL;
                        }
                        HeadBumpL = self.iirHeadBumpCL;
                        self.iirHeadBumpCR += (ataLowpassR * BassGain);
                        self.iirHeadBumpCR -= (((self.iirHeadBumpCR * self.iirHeadBumpCR)
                            * self.iirHeadBumpCR)
                            * HeadBumpFreq);
                        self.iirHeadBumpCR = (((randyR * self.iirHeadBumpAR)
                            + (randyR * self.iirHeadBumpBR))
                            + (invrandyR * self.iirHeadBumpCR));
                        if (self.iirHeadBumpCR > ((0) as f64)) {
                            self.iirHeadBumpCR -= clampR;
                        }
                        if (self.iirHeadBumpCR < ((0) as f64)) {
                            self.iirHeadBumpCR += clampR;
                        }
                        HeadBumpR = self.iirHeadBumpCR;
                        break 'sw1;
                    }
                    _ => {}
                }
            }
            self.iirSampleWL = ((self.iirSampleWL * altBmount) + (HeadBumpL * iirBmount));
            HeadBumpL -= self.iirSampleWL;
            self.iirSampleXL = ((self.iirSampleXL * altBmount) + (HeadBumpL * iirBmount));
            HeadBumpL -= self.iirSampleXL;
            self.iirSampleWR = ((self.iirSampleWR * altBmount) + (HeadBumpR * iirBmount));
            HeadBumpR -= self.iirSampleWR;
            self.iirSampleXR = ((self.iirSampleXR * altBmount) + (HeadBumpR * iirBmount));
            HeadBumpR -= self.iirSampleXR;
            SubBumpL = HeadBumpL;
            self.iirSampleYL = ((self.iirSampleYL * altCmount) + (SubBumpL * iirCmount));
            SubBumpL -= self.iirSampleYL;
            SubBumpR = HeadBumpR;
            self.iirSampleYR = ((self.iirSampleYR * altCmount) + (SubBumpR * iirCmount));
            SubBumpR -= self.iirSampleYR;
            SubBumpL = fabs(SubBumpL);
            if (((self.SubOctaveL) as i32) == ((false) as i32)) {
                SubBumpL = (-SubBumpL);
            }
            SubBumpR = fabs(SubBumpR);
            if (((self.SubOctaveR) as i32) == ((false) as i32)) {
                SubBumpR = (-SubBumpR);
            }
            'sw2: {
                let __sw = self.bflip;
                match __sw {
                    1 => {
                        self.iirSubBumpAL += (SubBumpL * SubGain);
                        self.iirSubBumpAL -= (((self.iirSubBumpAL * self.iirSubBumpAL)
                            * self.iirSubBumpAL)
                            * SubBumpFreq);
                        self.iirSubBumpAL = (((invrandyL * self.iirSubBumpAL)
                            + (randyL * self.iirSubBumpBL))
                            + (randyL * self.iirSubBumpCL));
                        if (self.iirSubBumpAL > ((0) as f64)) {
                            self.iirSubBumpAL -= clampL;
                        }
                        if (self.iirSubBumpAL < ((0) as f64)) {
                            self.iirSubBumpAL += clampL;
                        }
                        SubBumpL = self.iirSubBumpAL;
                        self.iirSubBumpAR += (SubBumpR * SubGain);
                        self.iirSubBumpAR -= (((self.iirSubBumpAR * self.iirSubBumpAR)
                            * self.iirSubBumpAR)
                            * SubBumpFreq);
                        self.iirSubBumpAR = (((invrandyR * self.iirSubBumpAR)
                            + (randyR * self.iirSubBumpBR))
                            + (randyR * self.iirSubBumpCR));
                        if (self.iirSubBumpAR > ((0) as f64)) {
                            self.iirSubBumpAR -= clampR;
                        }
                        if (self.iirSubBumpAR < ((0) as f64)) {
                            self.iirSubBumpAR += clampR;
                        }
                        SubBumpR = self.iirSubBumpAR;
                        break 'sw2;
                    }
                    2 => {
                        self.iirSubBumpBL += (SubBumpL * SubGain);
                        self.iirSubBumpBL -= (((self.iirSubBumpBL * self.iirSubBumpBL)
                            * self.iirSubBumpBL)
                            * SubBumpFreq);
                        self.iirSubBumpBL = (((randyL * self.iirSubBumpAL)
                            + (invrandyL * self.iirSubBumpBL))
                            + (randyL * self.iirSubBumpCL));
                        if (self.iirSubBumpBL > ((0) as f64)) {
                            self.iirSubBumpBL -= clampL;
                        }
                        if (self.iirSubBumpBL < ((0) as f64)) {
                            self.iirSubBumpBL += clampL;
                        }
                        SubBumpL = self.iirSubBumpBL;
                        self.iirSubBumpBR += (SubBumpR * SubGain);
                        self.iirSubBumpBR -= (((self.iirSubBumpBR * self.iirSubBumpBR)
                            * self.iirSubBumpBR)
                            * SubBumpFreq);
                        self.iirSubBumpBR = (((randyR * self.iirSubBumpAR)
                            + (invrandyR * self.iirSubBumpBR))
                            + (randyR * self.iirSubBumpCR));
                        if (self.iirSubBumpBR > ((0) as f64)) {
                            self.iirSubBumpBR -= clampR;
                        }
                        if (self.iirSubBumpBR < ((0) as f64)) {
                            self.iirSubBumpBR += clampR;
                        }
                        SubBumpR = self.iirSubBumpBR;
                        break 'sw2;
                    }
                    3 => {
                        self.iirSubBumpCL += (SubBumpL * SubGain);
                        self.iirSubBumpCL -= (((self.iirSubBumpCL * self.iirSubBumpCL)
                            * self.iirSubBumpCL)
                            * SubBumpFreq);
                        self.iirSubBumpCL = (((randyL * self.iirSubBumpAL)
                            + (randyL * self.iirSubBumpBL))
                            + (invrandyL * self.iirSubBumpCL));
                        if (self.iirSubBumpCL > ((0) as f64)) {
                            self.iirSubBumpCL -= clampL;
                        }
                        if (self.iirSubBumpCL < ((0) as f64)) {
                            self.iirSubBumpCL += clampL;
                        }
                        SubBumpL = self.iirSubBumpCL;
                        self.iirSubBumpCR += (SubBumpR * SubGain);
                        self.iirSubBumpCR -= (((self.iirSubBumpCR * self.iirSubBumpCR)
                            * self.iirSubBumpCR)
                            * SubBumpFreq);
                        self.iirSubBumpCR = (((randyR * self.iirSubBumpAR)
                            + (randyR * self.iirSubBumpBR))
                            + (invrandyR * self.iirSubBumpCR));
                        if (self.iirSubBumpCR > ((0) as f64)) {
                            self.iirSubBumpCR -= clampR;
                        }
                        if (self.iirSubBumpCR < ((0) as f64)) {
                            self.iirSubBumpCR += clampR;
                        }
                        SubBumpR = self.iirSubBumpCR;
                        break 'sw2;
                    }
                    _ => {}
                }
            }
            self.iirSampleZL = ((self.iirSampleZL * altCmount) + (SubBumpL * iirCmount));
            SubBumpL -= self.iirSampleZL;
            self.iirSampleZR = ((self.iirSampleZR * altCmount) + (SubBumpR * iirCmount));
            SubBumpR -= self.iirSampleZR;
            inputSampleL *= driveoutput;
            inputSampleR *= driveoutput;
            inputSampleL += ((HeadBumpL + self.lastHeadBumpL) * BassOutGain);
            inputSampleL += ((SubBumpL + self.lastSubBumpL) * SubOutGain);
            inputSampleR += ((HeadBumpR + self.lastHeadBumpR) * BassOutGain);
            inputSampleR += ((SubBumpR + self.lastSubBumpR) * SubOutGain);
            self.lastHeadBumpL = HeadBumpL;
            self.lastSubBumpL = SubBumpL;
            self.lastHeadBumpR = HeadBumpR;
            self.lastSubBumpR = SubBumpR;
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
