// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows UnBox: port of `libs/airwindows/src/{UnBox.h, UnBox.cpp, UnBoxProc.cpp}` as shipped in Surge XT.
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

pub const NUM_PARAMETERS: usize = 3;

pub struct UnBox {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    aL: [f64; 5],
    bL: [f64; 5],
    cL: [f64; 11],
    aR: [f64; 5],
    bR: [f64; 5],
    cR: [f64; 11],
    e: [f64; 5],
    f: [f64; 11],
    iirSampleAL: f64,
    iirSampleBL: f64,
    iirSampleAR: f64,
    iirSampleBR: f64,
    A: f32,
    B: f32,
    C: f32,
}

impl UnBox {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(UnBox {
            base: AwBase::new(3),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            aL: [0.0; 5],
            bL: [0.0; 5],
            cL: [0.0; 11],
            aR: [0.0; 5],
            bR: [0.0; 5],
            cR: [0.0; 11],
            e: [0.0; 5],
            f: [0.0; 11],
            iirSampleAL: 0.0,
            iirSampleBL: 0.0,
            iirSampleAR: 0.0,
            iirSampleBR: 0.0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0.5_f64) as f32);
        self.B = ((0_f64) as f32);
        self.C = ((0.5_f64) as f32);
        {
            let mut count: i32 = 0;
            while (count < 5) {
                self.aL[(count) as usize] = 0_f64;
                self.bL[(count) as usize] = 0_f64;
                self.aR[(count) as usize] = 0_f64;
                self.bR[(count) as usize] = 0_f64;
                self.e[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            let mut count: i32 = 0;
            while (count < 11) {
                self.cL[(count) as usize] = 0_f64;
                self.cR[(count) as usize] = 0_f64;
                self.f[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        self.iirSampleAL = 0_f64;
        self.iirSampleBL = 0_f64;
        self.iirSampleAR = 0_f64;
        self.iirSampleBR = 0_f64;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for UnBox {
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
                    vst_strncpy(text, "Input");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Amount");
                    break 'sw1;
                }
                2 => {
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
        if (index == 1) {
            self.base.float2string(
                ((((if isExternal { extVal } else { self.B }) as f64) * 100_f64) as f32),
                text,
            );
        } else {
            let mut v: f32 = ((((if (index == 0) {
                (if isExternal { extVal } else { self.A })
            } else {
                (if isExternal { extVal } else { self.C })
            }) as f64)
                * 2_f64) as f32);
            if (((v) as f64) > 1.996_f64) {
                v = ((1.996_f64) as f32);
            }
            self.base.db2string(v, text);
        }
    }

    fn parse_parameter_value_from_string(
        &mut self,
        mut index: i32,
        str: &str,
        f: &mut f32,
    ) -> bool {
        let mut v: f64 = atof(str);
        if (index == 1) {
            (*f) = ((v / 100_f64) as f32);
        } else {
            (*f) = ((((string2db(str, ((v) as f32))) as f64) * 0.5_f64) as f32);
        }
        return true;
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        if (index == 1) {
            vst_strncpy(text, "%");
        } else {
            vst_strncpy(text, "dB");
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
        let mut input: f64 = (((self.A) as f64) * 2_f64);
        let mut unbox: f64 = (((self.B) as f64) + 1_f64);
        unbox *= unbox;
        let mut iirAmount: f64 = ((unbox * 5.1999999999999995E-4_f64) / overallscale);
        let mut output: f64 = (((self.C) as f64) * 2_f64);
        let mut treble: f64 = unbox;
        let mut gain: f64 = treble;
        if (gain > 1_f64) {
            self.e[0] = 1_f64;
            gain -= 1_f64;
        } else {
            self.e[0] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.e[1] = 1_f64;
            gain -= 1_f64;
        } else {
            self.e[1] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.e[2] = 1_f64;
            gain -= 1_f64;
        } else {
            self.e[2] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.e[3] = 1_f64;
            gain -= 1_f64;
        } else {
            self.e[3] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.e[4] = 1_f64;
            gain -= 1_f64;
        } else {
            self.e[4] = gain;
            gain = 0_f64;
        }
        if (treble < 1_f64) {
            treble = 1_f64;
        }
        self.e[0] /= treble;
        self.e[1] /= treble;
        self.e[2] /= treble;
        self.e[3] /= treble;
        self.e[4] /= treble;
        treble = (unbox * 2_f64);
        gain = treble;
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
        if (treble < 1_f64) {
            treble = 1_f64;
        }
        self.f[0] /= treble;
        self.f[1] /= treble;
        self.f[2] /= treble;
        self.f[3] /= treble;
        self.f[4] /= treble;
        self.f[5] /= treble;
        self.f[6] /= treble;
        self.f[7] /= treble;
        self.f[8] /= treble;
        self.f[9] /= treble;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            if (input != 1_f64) {
                inputSampleL *= input;
                inputSampleR *= input;
            }
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            self.aL[4] = self.aL[3];
            self.aL[3] = self.aL[2];
            self.aL[2] = self.aL[1];
            self.aL[1] = self.aL[0];
            self.aL[0] = inputSampleL;
            inputSampleL *= self.e[0];
            inputSampleL += (self.aL[1] * self.e[1]);
            inputSampleL += (self.aL[2] * self.e[2]);
            inputSampleL += (self.aL[3] * self.e[3]);
            inputSampleL += (self.aL[4] * self.e[4]);
            self.aR[4] = self.aR[3];
            self.aR[3] = self.aR[2];
            self.aR[2] = self.aR[1];
            self.aR[1] = self.aR[0];
            self.aR[0] = inputSampleR;
            inputSampleR *= self.e[0];
            inputSampleR += (self.aR[1] * self.e[1]);
            inputSampleR += (self.aR[2] * self.e[2]);
            inputSampleR += (self.aR[3] * self.e[3]);
            inputSampleR += (self.aR[4] * self.e[4]);
            self.bL[4] = self.bL[3];
            self.bL[3] = self.bL[2];
            self.bL[2] = self.bL[1];
            self.bL[1] = self.bL[0];
            self.bL[0] = inputSampleL;
            inputSampleL *= self.e[0];
            inputSampleL += (self.bL[1] * self.e[1]);
            inputSampleL += (self.bL[2] * self.e[2]);
            inputSampleL += (self.bL[3] * self.e[3]);
            inputSampleL += (self.bL[4] * self.e[4]);
            self.bR[4] = self.bR[3];
            self.bR[3] = self.bR[2];
            self.bR[2] = self.bR[1];
            self.bR[1] = self.bR[0];
            self.bR[0] = inputSampleR;
            inputSampleR *= self.e[0];
            inputSampleR += (self.bR[1] * self.e[1]);
            inputSampleR += (self.bR[2] * self.e[2]);
            inputSampleR += (self.bR[3] * self.e[3]);
            inputSampleR += (self.bR[4] * self.e[4]);
            inputSampleL *= unbox;
            inputSampleR *= unbox;
            if (inputSampleL > 1.2533141373154999_f64) {
                inputSampleL = 1.2533141373154999_f64;
            }
            if (inputSampleL < (-1.2533141373154999_f64)) {
                inputSampleL = (-1.2533141373154999_f64);
            }
            inputSampleL = (sin((inputSampleL * fabs(inputSampleL)))
                / (if (inputSampleL == 0_f64) {
                    ((1) as f64)
                } else {
                    fabs(inputSampleL)
                }));
            if (inputSampleR > 1.2533141373154999_f64) {
                inputSampleR = 1.2533141373154999_f64;
            }
            if (inputSampleR < (-1.2533141373154999_f64)) {
                inputSampleR = (-1.2533141373154999_f64);
            }
            inputSampleR = (sin((inputSampleR * fabs(inputSampleR)))
                / (if (inputSampleR == 0_f64) {
                    ((1) as f64)
                } else {
                    fabs(inputSampleR)
                }));
            inputSampleL /= unbox;
            inputSampleR /= unbox;
            let mut accumulatorSampleL: f64 = (drySampleL - inputSampleL);
            self.cL[9] = self.cL[8];
            self.cL[8] = self.cL[7];
            self.cL[7] = self.cL[6];
            self.cL[6] = self.cL[5];
            self.cL[5] = self.cL[4];
            self.cL[4] = self.cL[3];
            self.cL[3] = self.cL[2];
            self.cL[2] = self.cL[1];
            self.cL[1] = self.cL[0];
            self.cL[0] = accumulatorSampleL;
            accumulatorSampleL *= self.f[0];
            accumulatorSampleL += (self.cL[1] * self.f[1]);
            accumulatorSampleL += (self.cL[2] * self.f[2]);
            accumulatorSampleL += (self.cL[3] * self.f[3]);
            accumulatorSampleL += (self.cL[4] * self.f[4]);
            accumulatorSampleL += (self.cL[5] * self.f[5]);
            accumulatorSampleL += (self.cL[6] * self.f[6]);
            accumulatorSampleL += (self.cL[7] * self.f[7]);
            accumulatorSampleL += (self.cL[8] * self.f[8]);
            accumulatorSampleL += (self.cL[9] * self.f[9]);
            let mut accumulatorSampleR: f64 = (drySampleR - inputSampleR);
            self.cR[9] = self.cR[8];
            self.cR[8] = self.cR[7];
            self.cR[7] = self.cR[6];
            self.cR[6] = self.cR[5];
            self.cR[5] = self.cR[4];
            self.cR[4] = self.cR[3];
            self.cR[3] = self.cR[2];
            self.cR[2] = self.cR[1];
            self.cR[1] = self.cR[0];
            self.cR[0] = accumulatorSampleR;
            accumulatorSampleR *= self.f[0];
            accumulatorSampleR += (self.cR[1] * self.f[1]);
            accumulatorSampleR += (self.cR[2] * self.f[2]);
            accumulatorSampleR += (self.cR[3] * self.f[3]);
            accumulatorSampleR += (self.cR[4] * self.f[4]);
            accumulatorSampleR += (self.cR[5] * self.f[5]);
            accumulatorSampleR += (self.cR[6] * self.f[6]);
            accumulatorSampleR += (self.cR[7] * self.f[7]);
            accumulatorSampleR += (self.cR[8] * self.f[8]);
            accumulatorSampleR += (self.cR[9] * self.f[9]);
            self.iirSampleAL = ((self.iirSampleAL * (((1) as f64) - iirAmount))
                + (accumulatorSampleL * iirAmount));
            accumulatorSampleL -= self.iirSampleAL;
            self.iirSampleAR = ((self.iirSampleAR * (((1) as f64) - iirAmount))
                + (accumulatorSampleR * iirAmount));
            accumulatorSampleR -= self.iirSampleAR;
            self.iirSampleBL = ((self.iirSampleBL * (((1) as f64) - iirAmount))
                + (accumulatorSampleL * iirAmount));
            accumulatorSampleL -= self.iirSampleBL;
            self.iirSampleBR = ((self.iirSampleBR * (((1) as f64) - iirAmount))
                + (accumulatorSampleR * iirAmount));
            accumulatorSampleR -= self.iirSampleBR;
            inputSampleL = (drySampleL - accumulatorSampleL);
            inputSampleR = (drySampleR - accumulatorSampleR);
            if (output != 1_f64) {
                inputSampleL *= output;
                inputSampleR *= output;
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
