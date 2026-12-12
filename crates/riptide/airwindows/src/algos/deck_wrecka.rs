// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows DeckWrecka: port of `libs/airwindows/src/{DeckWrecka.h, DeckWrecka.cpp, DeckWreckaProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 1;

pub struct Deckwrecka {
    pub base: AwBase,
    fpd: u32,
    bflip: i32,
    iirHeadBumpAL: f64,
    iirHeadBumpBL: f64,
    iirHeadBumpCL: f64,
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
    iirHeadBumpAR: f64,
    iirHeadBumpBR: f64,
    iirHeadBumpCR: f64,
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
    A: f32,
}

impl Deckwrecka {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Deckwrecka {
            base: AwBase::new(1),
            fpd: 0,
            bflip: 0,
            iirHeadBumpAL: 0.0,
            iirHeadBumpBL: 0.0,
            iirHeadBumpCL: 0.0,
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
            iirHeadBumpAR: 0.0,
            iirHeadBumpBR: 0.0,
            iirHeadBumpCR: 0.0,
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
            A: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0_f64) as f32);
        self.fpd = ((17) as u32);
        self.bflip = 1;
        self.iirHeadBumpAL = 0_f64;
        self.iirHeadBumpBL = 0_f64;
        self.iirHeadBumpCL = 0_f64;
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
        self.iirHeadBumpAR = 0_f64;
        self.iirHeadBumpBR = 0_f64;
        self.iirHeadBumpCR = 0_f64;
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
    }
}

impl AirWin for Deckwrecka {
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
                    vst_strncpy(text, "Amount");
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
        let mut wreck: f64 = pow(((self.A) as f64), ((2) as f64));
        let mut randyL: f64 = 0.0;
        let mut randyR: f64 = 0.0;
        let mut HeadBumpL: f64 = 0_f64;
        let mut HeadBumpR: f64 = 0_f64;
        let mut HeadBumpFreq: f64 = (0.01_f64 / overallscale);
        let mut iirHPAmount: f64 = (1.3999999999999999E-6_f64 / overallscale);
        let mut altHPAmount: f64 = (1_f64 - iirHPAmount);
        let mut tempSample: f64 = 0.0;
        let mut bridgerectifier: f64 = 0.0;
        let mut correction: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            self.bflip = self.bflip.wrapping_add(1);
            if ((self.bflip < 1) || (self.bflip > 3)) {
                self.bflip = 1;
            }
            randyL = (((self.base.rand()) as f64) / ((2147483647) as f64));
            randyL += (((self.base.rand()) as f64) / ((2147483647) as f64));
            randyL += (((self.base.rand()) as f64) / ((2147483647) as f64));
            randyL += (((self.base.rand()) as f64) / ((2147483647) as f64));
            randyL += (((self.base.rand()) as f64) / ((2147483647) as f64));
            randyL += (((self.base.rand()) as f64) / ((2147483647) as f64));
            randyL /= 6_f64;
            randyL *= wreck;
            randyR = (((self.base.rand()) as f64) / ((2147483647) as f64));
            randyR += (((self.base.rand()) as f64) / ((2147483647) as f64));
            randyR += (((self.base.rand()) as f64) / ((2147483647) as f64));
            randyR += (((self.base.rand()) as f64) / ((2147483647) as f64));
            randyR += (((self.base.rand()) as f64) / ((2147483647) as f64));
            randyR += (((self.base.rand()) as f64) / ((2147483647) as f64));
            randyR /= 6_f64;
            randyR *= wreck;
            'sw1: {
                let __sw = self.bflip;
                match __sw {
                    1 => {
                        self.iirHeadBumpAL += (inputSampleL * randyL);
                        self.iirHeadBumpAL -= (((self.iirHeadBumpAL * self.iirHeadBumpAL)
                            * self.iirHeadBumpAL)
                            * HeadBumpFreq);
                        self.iirHeadBumpAR += (inputSampleR * randyR);
                        self.iirHeadBumpAR -= (((self.iirHeadBumpAR * self.iirHeadBumpAR)
                            * self.iirHeadBumpAR)
                            * HeadBumpFreq);
                        break 'sw1;
                    }
                    2 => {
                        self.iirHeadBumpBL += (inputSampleL * randyL);
                        self.iirHeadBumpBL -= (((self.iirHeadBumpBL * self.iirHeadBumpBL)
                            * self.iirHeadBumpBL)
                            * HeadBumpFreq);
                        self.iirHeadBumpBR += (inputSampleR * randyR);
                        self.iirHeadBumpBR -= (((self.iirHeadBumpBR * self.iirHeadBumpBR)
                            * self.iirHeadBumpBR)
                            * HeadBumpFreq);
                        break 'sw1;
                    }
                    3 => {
                        self.iirHeadBumpCL += (inputSampleL * randyL);
                        self.iirHeadBumpCL -= (((self.iirHeadBumpCL * self.iirHeadBumpCL)
                            * self.iirHeadBumpCL)
                            * HeadBumpFreq);
                        self.iirHeadBumpCR += (inputSampleR * randyR);
                        self.iirHeadBumpCR -= (((self.iirHeadBumpCR * self.iirHeadBumpCR)
                            * self.iirHeadBumpCR)
                            * HeadBumpFreq);
                        break 'sw1;
                    }
                    _ => {}
                }
            }
            HeadBumpL = ((self.iirHeadBumpAL + self.iirHeadBumpBL) + self.iirHeadBumpCL);
            HeadBumpR = ((self.iirHeadBumpAR + self.iirHeadBumpBR) + self.iirHeadBumpCR);
            tempSample = HeadBumpL;
            self.iirSampleAL = ((self.iirSampleAL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleAL;
            correction = self.iirSampleAL;
            self.iirSampleBL = ((self.iirSampleBL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleBL;
            correction += self.iirSampleBL;
            self.iirSampleCL = ((self.iirSampleCL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleCL;
            correction += self.iirSampleCL;
            self.iirSampleDL = ((self.iirSampleDL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleDL;
            correction += self.iirSampleDL;
            self.iirSampleEL = ((self.iirSampleEL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleEL;
            correction += self.iirSampleEL;
            self.iirSampleFL = ((self.iirSampleFL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleFL;
            correction += self.iirSampleFL;
            self.iirSampleGL = ((self.iirSampleGL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleGL;
            correction += self.iirSampleGL;
            self.iirSampleHL = ((self.iirSampleHL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleHL;
            correction += self.iirSampleHL;
            self.iirSampleIL = ((self.iirSampleIL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleIL;
            correction += self.iirSampleIL;
            self.iirSampleJL = ((self.iirSampleJL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleJL;
            correction += self.iirSampleJL;
            self.iirSampleKL = ((self.iirSampleKL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleKL;
            correction += self.iirSampleKL;
            self.iirSampleLL = ((self.iirSampleLL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleLL;
            correction += self.iirSampleLL;
            self.iirSampleML = ((self.iirSampleML * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleML;
            correction += self.iirSampleML;
            self.iirSampleNL = ((self.iirSampleNL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleNL;
            correction += self.iirSampleNL;
            self.iirSampleOL = ((self.iirSampleOL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleOL;
            correction += self.iirSampleOL;
            self.iirSamplePL = ((self.iirSamplePL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSamplePL;
            correction += self.iirSamplePL;
            self.iirSampleQL = ((self.iirSampleQL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleQL;
            correction += self.iirSampleQL;
            self.iirSampleRL = ((self.iirSampleRL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleRL;
            correction += self.iirSampleRL;
            self.iirSampleSL = ((self.iirSampleSL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleSL;
            correction += self.iirSampleSL;
            self.iirSampleTL = ((self.iirSampleTL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleTL;
            correction += self.iirSampleTL;
            self.iirSampleUL = ((self.iirSampleUL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleUL;
            correction += self.iirSampleUL;
            self.iirSampleVL = ((self.iirSampleVL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleVL;
            correction += self.iirSampleVL;
            self.iirSampleWL = ((self.iirSampleWL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleWL;
            correction += self.iirSampleWL;
            self.iirSampleXL = ((self.iirSampleXL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleXL;
            correction += self.iirSampleXL;
            self.iirSampleYL = ((self.iirSampleYL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleYL;
            correction += self.iirSampleYL;
            self.iirSampleZL = ((self.iirSampleZL * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleZL;
            correction += self.iirSampleZL;
            HeadBumpL -= correction;
            HeadBumpL *= (1_f64 - (wreck / ((2) as f64)));
            tempSample = HeadBumpR;
            self.iirSampleAR = ((self.iirSampleAR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleAR;
            correction = self.iirSampleAR;
            self.iirSampleBR = ((self.iirSampleBR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleBR;
            correction += self.iirSampleBR;
            self.iirSampleCR = ((self.iirSampleCR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleCR;
            correction += self.iirSampleCR;
            self.iirSampleDR = ((self.iirSampleDR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleDR;
            correction += self.iirSampleDR;
            self.iirSampleER = ((self.iirSampleER * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleER;
            correction += self.iirSampleER;
            self.iirSampleFR = ((self.iirSampleFR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleFR;
            correction += self.iirSampleFR;
            self.iirSampleGR = ((self.iirSampleGR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleGR;
            correction += self.iirSampleGR;
            self.iirSampleHR = ((self.iirSampleHR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleHR;
            correction += self.iirSampleHR;
            self.iirSampleIR = ((self.iirSampleIR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleIR;
            correction += self.iirSampleIR;
            self.iirSampleJR = ((self.iirSampleJR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleJR;
            correction += self.iirSampleJR;
            self.iirSampleKR = ((self.iirSampleKR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleKR;
            correction += self.iirSampleKR;
            self.iirSampleLR = ((self.iirSampleLR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleLR;
            correction += self.iirSampleLR;
            self.iirSampleMR = ((self.iirSampleMR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleMR;
            correction += self.iirSampleMR;
            self.iirSampleNR = ((self.iirSampleNR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleNR;
            correction += self.iirSampleNR;
            self.iirSampleOR = ((self.iirSampleOR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleOR;
            correction += self.iirSampleOR;
            self.iirSamplePR = ((self.iirSamplePR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSamplePR;
            correction += self.iirSamplePR;
            self.iirSampleQR = ((self.iirSampleQR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleQR;
            correction += self.iirSampleQR;
            self.iirSampleRR = ((self.iirSampleRR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleRR;
            correction += self.iirSampleRR;
            self.iirSampleSR = ((self.iirSampleSR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleSR;
            correction += self.iirSampleSR;
            self.iirSampleTR = ((self.iirSampleTR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleTR;
            correction += self.iirSampleTR;
            self.iirSampleUR = ((self.iirSampleUR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleUR;
            correction += self.iirSampleUR;
            self.iirSampleVR = ((self.iirSampleVR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleVR;
            correction += self.iirSampleVR;
            self.iirSampleWR = ((self.iirSampleWR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleWR;
            correction += self.iirSampleWR;
            self.iirSampleXR = ((self.iirSampleXR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleXR;
            correction += self.iirSampleXR;
            self.iirSampleYR = ((self.iirSampleYR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleYR;
            correction += self.iirSampleYR;
            self.iirSampleZR = ((self.iirSampleZR * altHPAmount) + (tempSample * iirHPAmount));
            tempSample -= self.iirSampleZR;
            correction += self.iirSampleZR;
            HeadBumpR -= correction;
            HeadBumpR *= (1_f64 - (wreck / ((2) as f64)));
            bridgerectifier = fabs(HeadBumpL);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (HeadBumpL > 0_f64) {
                HeadBumpL = bridgerectifier;
            } else {
                HeadBumpL = (-bridgerectifier);
            }
            bridgerectifier = fabs(HeadBumpR);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (HeadBumpR > 0_f64) {
                HeadBumpR = bridgerectifier;
            } else {
                HeadBumpR = (-bridgerectifier);
            }
            inputSampleL *= (1_f64 - wreck);
            inputSampleL += (HeadBumpL * wreck);
            inputSampleR *= (1_f64 - wreck);
            inputSampleR += (HeadBumpR * wreck);
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
