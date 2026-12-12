// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Noise: port of `libs/airwindows/src/{Noise.h, Noise.cpp, NoiseProc.cpp}` as shipped in Surge XT.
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

pub struct Noise {
    pub base: AwBase,
    noiseAL: f64,
    noiseBL: f64,
    noiseCL: f64,
    rumbleAL: f64,
    rumbleBL: f64,
    surgeL: f64,
    noiseAR: f64,
    noiseBR: f64,
    noiseCR: f64,
    rumbleAR: f64,
    rumbleBR: f64,
    surgeR: f64,
    position: i32,
    quadratic: i32,
    flipL: bool,
    flipR: bool,
    filterflip: bool,
    bL: [f64; 11],
    bR: [f64; 11],
    f: [f64; 11],
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
    F: f32,
}

impl Noise {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Noise {
            base: AwBase::new(6),
            noiseAL: 0.0,
            noiseBL: 0.0,
            noiseCL: 0.0,
            rumbleAL: 0.0,
            rumbleBL: 0.0,
            surgeL: 0.0,
            noiseAR: 0.0,
            noiseBR: 0.0,
            noiseCR: 0.0,
            rumbleAR: 0.0,
            rumbleBR: 0.0,
            surgeR: 0.0,
            position: 0,
            quadratic: 0,
            flipL: false,
            flipR: false,
            filterflip: false,
            bL: [0.0; 11],
            bR: [0.0; 11],
            f: [0.0; 11],
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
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
        self.A = ((0.5_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0.5_f64) as f32);
        self.D = ((1_f64) as f32);
        self.E = ((0_f64) as f32);
        self.F = ((1_f64) as f32);
        self.position = 99999999;
        self.quadratic = 0;
        self.noiseAL = 0_f64;
        self.noiseBL = 0_f64;
        self.noiseCL = 0_f64;
        self.rumbleAL = 0_f64;
        self.rumbleBL = 0_f64;
        self.surgeL = 0_f64;
        self.noiseAR = 0_f64;
        self.noiseBR = 0_f64;
        self.noiseCR = 0_f64;
        self.rumbleAR = 0_f64;
        self.rumbleBR = 0_f64;
        self.surgeR = 0_f64;
        self.flipL = false;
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
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for Noise {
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
                    vst_strncpy(text, "High Cut");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Low Cut");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Low Cut Shape");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Decay");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Distance");
                    break 'sw1;
                }
                5 => {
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
                5 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.F }) as f64) * 100_f64) as f32),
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
        let mut cutoffL: f64 = 0.0;
        let mut cutoffR: f64 = 0.0;
        let mut cutofftarget: f64 = (((self.A) as f64) * 3.5_f64);
        let mut rumblecutoff: f64 = (cutofftarget * 0.0050000000000000001_f64);
        let mut invcutoffL: f64 = 0.0;
        let mut invcutoffR: f64 = 0.0;
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut highpass: f64 = (((self.C) as f64) * 38_f64);
        let mut lowcut: i32 = ((floor(highpass)) as i32);
        let mut dcut: i32 = 0;
        if (lowcut > 37) {
            dcut = 1151;
        }
        if (lowcut == 37) {
            dcut = 1091;
        }
        if (lowcut == 36) {
            dcut = 1087;
        }
        if (lowcut == 35) {
            dcut = 1031;
        }
        if (lowcut == 34) {
            dcut = 1013;
        }
        if (lowcut == 33) {
            dcut = 971;
        }
        if (lowcut == 32) {
            dcut = 907;
        }
        if (lowcut == 31) {
            dcut = 839;
        }
        if (lowcut == 30) {
            dcut = 797;
        }
        if (lowcut == 29) {
            dcut = 733;
        }
        if (lowcut == 28) {
            dcut = 719;
        }
        if (lowcut == 27) {
            dcut = 673;
        }
        if (lowcut == 26) {
            dcut = 613;
        }
        if (lowcut == 25) {
            dcut = 593;
        }
        if (lowcut == 24) {
            dcut = 541;
        }
        if (lowcut == 23) {
            dcut = 479;
        }
        if (lowcut == 22) {
            dcut = 431;
        }
        if (lowcut == 21) {
            dcut = 419;
        }
        if (lowcut == 20) {
            dcut = 373;
        }
        if (lowcut == 19) {
            dcut = 311;
        }
        if (lowcut == 18) {
            dcut = 293;
        }
        if (lowcut == 17) {
            dcut = 233;
        }
        if (lowcut == 16) {
            dcut = 191;
        }
        if (lowcut == 15) {
            dcut = 173;
        }
        if (lowcut == 14) {
            dcut = 131;
        }
        if (lowcut == 13) {
            dcut = 113;
        }
        if (lowcut == 12) {
            dcut = 71;
        }
        if (lowcut == 11) {
            dcut = 53;
        }
        if (lowcut == 10) {
            dcut = 31;
        }
        if (lowcut == 9) {
            dcut = 27;
        }
        if (lowcut == 8) {
            dcut = 23;
        }
        if (lowcut == 7) {
            dcut = 19;
        }
        if (lowcut == 6) {
            dcut = 17;
        }
        if (lowcut == 5) {
            dcut = 13;
        }
        if (lowcut == 4) {
            dcut = 11;
        }
        if (lowcut == 3) {
            dcut = 7;
        }
        if (lowcut == 2) {
            dcut = 5;
        }
        if (lowcut < 2) {
            dcut = 3;
        }
        highpass = (((self.B) as f64) * 22_f64);
        lowcut = ((floor(highpass) + ((1) as f64)) as i32);
        let mut decay: f64 =
            (0.001_f64 - ((1_f64 - pow((1_f64 - ((self.D) as f64)), ((3) as f64))) * 0.001_f64));
        if (decay == 0.001_f64) {
            decay = 0.10000000000000001_f64;
        }
        let mut wet: f64 = ((self.F) as f64);
        let mut dry: f64 = (1_f64 - wet);
        wet *= 0.01_f64;
        let mut correctionSample: f64 = 0.0;
        let mut accumulatorSampleL: f64 = 0.0;
        let mut accumulatorSampleR: f64 = 0.0;
        let mut overallscale: f64 = ((((self.E) as f64) * 9_f64) + 1_f64);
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
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            if (self.surgeL < fabs(inputSampleL)) {
                self.surgeL += ((((self.base.rand()) as f64) / ((2147483647) as f64))
                    * (fabs(inputSampleL) - self.surgeL));
                if (self.surgeL > 1_f64) {
                    self.surgeL = 1_f64;
                }
            } else {
                self.surgeL -= (((((self.base.rand()) as f64) / ((2147483647) as f64))
                    * (self.surgeL - fabs(inputSampleL)))
                    * decay);
                if (self.surgeL < 0_f64) {
                    self.surgeL = 0_f64;
                }
            }
            cutoffL = pow((cutofftarget * self.surgeL), ((5) as f64));
            if (cutoffL > 1_f64) {
                cutoffL = 1_f64;
            }
            invcutoffL = (1_f64 - cutoffL);
            if (self.surgeR < fabs(inputSampleR)) {
                self.surgeR += ((((self.base.rand()) as f64) / ((2147483647) as f64))
                    * (fabs(inputSampleR) - self.surgeR));
                if (self.surgeR > 1_f64) {
                    self.surgeR = 1_f64;
                }
            } else {
                self.surgeR -= (((((self.base.rand()) as f64) / ((2147483647) as f64))
                    * (self.surgeR - fabs(inputSampleR)))
                    * decay);
                if (self.surgeR < 0_f64) {
                    self.surgeR = 0_f64;
                }
            }
            cutoffR = pow((cutofftarget * self.surgeR), ((5) as f64));
            if (cutoffR > 1_f64) {
                cutoffR = 1_f64;
            }
            invcutoffR = (1_f64 - cutoffR);
            self.flipL = (!self.flipL);
            self.flipR = (!self.flipR);
            self.filterflip = (!self.filterflip);
            self.quadratic = (self.quadratic).wrapping_sub(1);
            if (self.quadratic < 0) {
                self.position = (self.position).wrapping_add(1);
                self.quadratic = (self.position).wrapping_mul(self.position);
                self.quadratic = (self.quadratic % 170003);
                self.quadratic = (self.quadratic).wrapping_mul(self.quadratic);
                self.quadratic = (self.quadratic % 17011);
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
                self.noiseBL *= invcutoffL;
                self.noiseBL += (self.noiseAL * cutoffL);
                inputSampleL = (self.noiseBL + self.noiseCL);
                self.rumbleAL *= (1_f64 - rumblecutoff);
                self.rumbleAL += (inputSampleL * rumblecutoff);
                self.noiseBR *= invcutoffR;
                self.noiseBR += (self.noiseAR * cutoffR);
                inputSampleR = (self.noiseBR + self.noiseCR);
                self.rumbleAR *= (1_f64 - rumblecutoff);
                self.rumbleAR += (inputSampleR * rumblecutoff);
            } else {
                self.noiseCL *= invcutoffL;
                self.noiseCL += (self.noiseAL * cutoffL);
                inputSampleL = (self.noiseBL + self.noiseCL);
                self.rumbleBL *= (1_f64 - rumblecutoff);
                self.rumbleBL += (inputSampleL * rumblecutoff);
                self.noiseCR *= invcutoffR;
                self.noiseCR += (self.noiseAR * cutoffR);
                inputSampleR = (self.noiseBR + self.noiseCR);
                self.rumbleBR *= (1_f64 - rumblecutoff);
                self.rumbleBR += (inputSampleR * rumblecutoff);
            }
            inputSampleL -= (self.rumbleAL + self.rumbleBL);
            inputSampleL *= (1_f64 - rumblecutoff);
            inputSampleR -= (self.rumbleAR + self.rumbleBR);
            inputSampleR *= (1_f64 - rumblecutoff);
            inputSampleL *= wet;
            inputSampleL += (drySampleL * dry);
            inputSampleR *= wet;
            inputSampleR += (drySampleR * dry);
            self.bL[9] = self.bL[8];
            self.bL[8] = self.bL[7];
            self.bL[7] = self.bL[6];
            self.bL[6] = self.bL[5];
            self.bL[5] = self.bL[4];
            self.bL[4] = self.bL[3];
            self.bL[3] = self.bL[2];
            self.bL[2] = self.bL[1];
            self.bL[1] = self.bL[0];
            self.bL[0] = {
                let __t = inputSampleL;
                accumulatorSampleL = __t;
                __t
            };
            self.bR[9] = self.bR[8];
            self.bR[8] = self.bR[7];
            self.bR[7] = self.bR[6];
            self.bR[6] = self.bR[5];
            self.bR[5] = self.bR[4];
            self.bR[4] = self.bR[3];
            self.bR[3] = self.bR[2];
            self.bR[2] = self.bR[1];
            self.bR[1] = self.bR[0];
            self.bR[0] = {
                let __t = inputSampleR;
                accumulatorSampleR = __t;
                __t
            };
            accumulatorSampleL *= self.f[0];
            accumulatorSampleL += (self.bL[1] * self.f[1]);
            accumulatorSampleL += (self.bL[2] * self.f[2]);
            accumulatorSampleL += (self.bL[3] * self.f[3]);
            accumulatorSampleL += (self.bL[4] * self.f[4]);
            accumulatorSampleL += (self.bL[5] * self.f[5]);
            accumulatorSampleL += (self.bL[6] * self.f[6]);
            accumulatorSampleL += (self.bL[7] * self.f[7]);
            accumulatorSampleL += (self.bL[8] * self.f[8]);
            accumulatorSampleL += (self.bL[9] * self.f[9]);
            accumulatorSampleR *= self.f[0];
            accumulatorSampleR += (self.bR[1] * self.f[1]);
            accumulatorSampleR += (self.bR[2] * self.f[2]);
            accumulatorSampleR += (self.bR[3] * self.f[3]);
            accumulatorSampleR += (self.bR[4] * self.f[4]);
            accumulatorSampleR += (self.bR[5] * self.f[5]);
            accumulatorSampleR += (self.bR[6] * self.f[6]);
            accumulatorSampleR += (self.bR[7] * self.f[7]);
            accumulatorSampleR += (self.bR[8] * self.f[8]);
            accumulatorSampleR += (self.bR[9] * self.f[9]);
            correctionSample = (inputSampleL - accumulatorSampleL);
            inputSampleL -= correctionSample;
            correctionSample = (inputSampleR - accumulatorSampleR);
            inputSampleR -= correctionSample;
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
