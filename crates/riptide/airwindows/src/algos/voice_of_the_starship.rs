// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows VoiceOfTheStarship: port of `libs/airwindows/src/{VoiceOfTheStarship.h, VoiceOfTheStarship.cpp, VoiceOfTheStarshipProc.cpp}` as shipped in Surge XT.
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

pub struct VoiceOfTheStarship {
    pub base: AwBase,
    noiseAL: f64,
    noiseBL: f64,
    noiseCL: f64,
    noiseAR: f64,
    noiseBR: f64,
    noiseCR: f64,
    position: i32,
    quadratic: i32,
    flipL: bool,
    flipR: bool,
    filterflip: bool,
    bL: [f64; 11],
    bR: [f64; 11],
    f: [f64; 11],
    lastAlgorithm: i32,
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
}

impl VoiceOfTheStarship {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(VoiceOfTheStarship {
            base: AwBase::new(2),
            noiseAL: 0.0,
            noiseBL: 0.0,
            noiseCL: 0.0,
            noiseAR: 0.0,
            noiseBR: 0.0,
            noiseCR: 0.0,
            position: 0,
            quadratic: 0,
            flipL: false,
            flipR: false,
            filterflip: false,
            bL: [0.0; 11],
            bR: [0.0; 11],
            f: [0.0; 11],
            lastAlgorithm: 0,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            A: 0.0,
            B: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.5_f64) as f32);
        self.B = ((0_f64) as f32);
        self.position = 99999999;
        self.quadratic = 0;
        self.noiseAL = 0_f64;
        self.noiseBL = 0_f64;
        self.noiseCL = 0_f64;
        self.flipL = false;
        self.noiseAR = 0_f64;
        self.noiseBR = 0_f64;
        self.noiseCR = 0_f64;
        self.flipR = false;
        self.filterflip = false;
        {
            let mut count: i32 = 0;
            while (count < 11) {
                self.bL[(count) as usize] = 0_f64;
                self.bR[(count) as usize] = 0_f64;
                self.f[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        self.lastAlgorithm = 0;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for VoiceOfTheStarship {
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
                    vst_strncpy(text, "Filter");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Algorithm");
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
        match index {
            0 => self.base.float2string(
                (((if isExternal { extVal } else { self.A }) as f64) * 100.0) as f32,
                text,
            ),
            1 => {
                let ty =
                    floor(1.0_f64 + (((if isExternal { extVal } else { self.B }) as f64) * 16.0))
                        as i32;
                let txt = alloc::format!("Type {}", ty);
                vst_strncpy(text, &txt);
            }
            _ => {}
        }
    }

    fn is_parameter_integral(&mut self, mut index: i32) -> bool {
        return (index == 1);
    }

    fn parameter_integral_upper_bound(&mut self, mut index: i32) -> i32 {
        return 16;
    }

    fn get_integral_display_for_value(
        &mut self,
        mut index: i32,
        mut value: f32,
        text: &mut String,
    ) {
        let ty = floor(1.0_f64 + ((value as f64) * 16.0)) as i32;
        let txt = alloc::format!("Type {}", ty);
        vst_strncpy(text, &txt);
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        if (index == 0) {
            vst_strncpy(text, "%");
        } else {
            vst_strncpy(text, "");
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
        let mut cutoff: f64 = pow(
            ((((self.A) as f64) * 0.89000000000000001_f64) + 0.10000000000000001_f64),
            ((3) as f64),
        );
        if (cutoff > 1_f64) {
            cutoff = 1_f64;
        }
        let mut invcutoff: f64 = (1_f64 - cutoff);
        let mut overallscale: f64 = (((1_f64 - ((self.A) as f64)) * 9_f64) + 1_f64);
        let mut gain: f64 = overallscale;
        if (gain > 1_f64) {
            self.f[0] = 1_f64;
            gain -= 1_f64;
        } else {
            self.f[0] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.f[1] = 1_f64;
            gain -= 1_f64;
        } else {
            self.f[1] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.f[2] = 1_f64;
            gain -= 1_f64;
        } else {
            self.f[2] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.f[3] = 1_f64;
            gain -= 1_f64;
        } else {
            self.f[3] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.f[4] = 1_f64;
            gain -= 1_f64;
        } else {
            self.f[4] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.f[5] = 1_f64;
            gain -= 1_f64;
        } else {
            self.f[5] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.f[6] = 1_f64;
            gain -= 1_f64;
        } else {
            self.f[6] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.f[7] = 1_f64;
            gain -= 1_f64;
        } else {
            self.f[7] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.f[8] = 1_f64;
            gain -= 1_f64;
        } else {
            self.f[8] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.f[9] = 1_f64;
            gain -= 1_f64;
        } else {
            self.f[9] = gain;
            gain = 0_f64;
        }
        if (overallscale < 1_f64) {
            overallscale = 1_f64;
        }
        self.f[0] /= overallscale;
        self.f[1] /= overallscale;
        self.f[2] /= overallscale;
        self.f[3] /= overallscale;
        self.f[4] /= overallscale;
        self.f[5] /= overallscale;
        self.f[6] /= overallscale;
        self.f[7] /= overallscale;
        self.f[8] /= overallscale;
        self.f[9] /= overallscale;
        let mut lowcut: i32 = ((floor((((self.B) as f64) * 16.899999999999999_f64))) as i32);
        if (self.lastAlgorithm != lowcut) {
            self.noiseAL = 0_f64;
            self.noiseBL = 0_f64;
            self.noiseCL = 0_f64;
            self.noiseAR = 0_f64;
            self.noiseBR = 0_f64;
            self.noiseCR = 0_f64;
            {
                let mut count: i32 = 0;
                while (count < 11) {
                    self.bL[(count) as usize] = 0_f64;
                    self.bR[(count) as usize] = 0_f64;
                    count = count.wrapping_add(1);
                }
            }
            self.lastAlgorithm = lowcut;
        }
        let mut dcut: i32 = 0;
        if (lowcut > 15) {
            lowcut = 1151;
            dcut = 11517;
        }
        if (lowcut == 15) {
            lowcut = 113;
            dcut = 1151;
        }
        if (lowcut == 14) {
            lowcut = 71;
            dcut = 719;
        }
        if (lowcut == 13) {
            lowcut = 53;
            dcut = 541;
        }
        if (lowcut == 12) {
            lowcut = 31;
            dcut = 311;
        }
        if (lowcut == 11) {
            lowcut = 23;
            dcut = 233;
        }
        if (lowcut == 10) {
            lowcut = 19;
            dcut = 191;
        }
        if (lowcut == 9) {
            lowcut = 17;
            dcut = 173;
        }
        if (lowcut == 8) {
            lowcut = 13;
            dcut = 131;
        }
        if (lowcut == 7) {
            lowcut = 11;
            dcut = 113;
        }
        if (lowcut == 6) {
            lowcut = 7;
            dcut = 79;
        }
        if (lowcut == 5) {
            lowcut = 6;
            dcut = 67;
        }
        if (lowcut == 4) {
            lowcut = 5;
            dcut = 59;
        }
        if (lowcut == 3) {
            lowcut = 4;
            dcut = 43;
        }
        if (lowcut == 2) {
            lowcut = 3;
            dcut = 37;
        }
        if (lowcut == 1) {
            lowcut = 2;
            dcut = 23;
        }
        if (lowcut < 1) {
            lowcut = 1;
            dcut = 11;
        }
        let mut rumbletrim: f64 = sqrt(((lowcut) as f64));
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            self.quadratic = (self.quadratic).wrapping_sub(1);
            if (self.quadratic < 0) {
                self.position = (self.position).wrapping_add(1);
                self.quadratic = (self.position).wrapping_mul(self.position);
                self.quadratic = (self.quadratic % 170003);
                self.quadratic = (self.quadratic).wrapping_mul(self.quadratic);
                self.quadratic = (self.quadratic % 17011);
                self.quadratic = (self.quadratic).wrapping_mul(self.quadratic);
                self.quadratic = (self.quadratic % 1709);
                self.quadratic = (self.quadratic).wrapping_mul(self.quadratic);
                self.quadratic = (self.quadratic % dcut);
                self.quadratic = (self.quadratic).wrapping_mul(self.quadratic);
                self.quadratic = (self.quadratic % lowcut);
                if (self.noiseAL < ((0) as f64)) {
                    self.flipL = true;
                } else {
                    self.flipL = false;
                }
                if (self.noiseAR < ((0) as f64)) {
                    self.flipR = true;
                } else {
                    self.flipR = false;
                }
            }
            if self.flipL {
                self.noiseAL += (((self.base.rand()) as f64) / ((2147483647) as f64));
            } else {
                self.noiseAL -= (((self.base.rand()) as f64) / ((2147483647) as f64));
            }
            if self.flipR {
                self.noiseAR += (((self.base.rand()) as f64) / ((2147483647) as f64));
            } else {
                self.noiseAR -= (((self.base.rand()) as f64) / ((2147483647) as f64));
            }
            if self.filterflip {
                self.noiseBL *= invcutoff;
                self.noiseBL += (self.noiseAL * cutoff);
                inputSampleL = self.noiseBL;
                self.noiseBR *= invcutoff;
                self.noiseBR += (self.noiseAR * cutoff);
                inputSampleR = self.noiseBR;
            } else {
                self.noiseCL *= invcutoff;
                self.noiseCL += (self.noiseAL * cutoff);
                inputSampleL = self.noiseCL;
                self.noiseCR *= invcutoff;
                self.noiseCR += (self.noiseAR * cutoff);
                inputSampleR = self.noiseCR;
            }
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
            inputSampleL *= self.f[0];
            inputSampleL += (self.bL[1] * self.f[1]);
            inputSampleL += (self.bL[2] * self.f[2]);
            inputSampleL += (self.bL[3] * self.f[3]);
            inputSampleL += (self.bL[4] * self.f[4]);
            inputSampleL += (self.bL[5] * self.f[5]);
            inputSampleL += (self.bL[6] * self.f[6]);
            inputSampleL += (self.bL[7] * self.f[7]);
            inputSampleL += (self.bL[8] * self.f[8]);
            inputSampleL += (self.bL[9] * self.f[9]);
            inputSampleR *= self.f[0];
            inputSampleR += (self.bR[1] * self.f[1]);
            inputSampleR += (self.bR[2] * self.f[2]);
            inputSampleR += (self.bR[3] * self.f[3]);
            inputSampleR += (self.bR[4] * self.f[4]);
            inputSampleR += (self.bR[5] * self.f[5]);
            inputSampleR += (self.bR[6] * self.f[6]);
            inputSampleR += (self.bR[7] * self.f[7]);
            inputSampleR += (self.bR[8] * self.f[8]);
            inputSampleR += (self.bR[9] * self.f[9]);
            inputSampleL *= 0.10000000000000001_f64;
            inputSampleR *= 0.10000000000000001_f64;
            inputSampleL *= invcutoff;
            inputSampleR *= invcutoff;
            inputSampleL /= rumbletrim;
            inputSampleR /= rumbletrim;
            self.flipL = (!self.flipL);
            self.flipR = (!self.flipR);
            self.filterflip = (!self.filterflip);
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
