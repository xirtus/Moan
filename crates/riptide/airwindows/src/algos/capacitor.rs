// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows Capacitor: port of `libs/airwindows/src/{Capacitor.h, Capacitor.cpp, CapacitorProc.cpp}` as shipped in Surge XT.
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

pub struct Capacitor {
    pub base: AwBase,
    iirHighpassAL: f64,
    iirHighpassBL: f64,
    iirHighpassCL: f64,
    iirHighpassDL: f64,
    iirHighpassEL: f64,
    iirHighpassFL: f64,
    iirLowpassAL: f64,
    iirLowpassBL: f64,
    iirLowpassCL: f64,
    iirLowpassDL: f64,
    iirLowpassEL: f64,
    iirLowpassFL: f64,
    iirHighpassAR: f64,
    iirHighpassBR: f64,
    iirHighpassCR: f64,
    iirHighpassDR: f64,
    iirHighpassER: f64,
    iirHighpassFR: f64,
    iirLowpassAR: f64,
    iirLowpassBR: f64,
    iirLowpassCR: f64,
    iirLowpassDR: f64,
    iirLowpassER: f64,
    iirLowpassFR: f64,
    count: i32,
    lowpassChase: f64,
    highpassChase: f64,
    wetChase: f64,
    lowpassAmount: f64,
    highpassAmount: f64,
    wet: f64,
    lastLowpass: f64,
    lastHighpass: f64,
    lastWet: f64,
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
    C: f32,
}

impl Capacitor {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(Capacitor {
            base: AwBase::new(3),
            iirHighpassAL: 0.0,
            iirHighpassBL: 0.0,
            iirHighpassCL: 0.0,
            iirHighpassDL: 0.0,
            iirHighpassEL: 0.0,
            iirHighpassFL: 0.0,
            iirLowpassAL: 0.0,
            iirLowpassBL: 0.0,
            iirLowpassCL: 0.0,
            iirLowpassDL: 0.0,
            iirLowpassEL: 0.0,
            iirLowpassFL: 0.0,
            iirHighpassAR: 0.0,
            iirHighpassBR: 0.0,
            iirHighpassCR: 0.0,
            iirHighpassDR: 0.0,
            iirHighpassER: 0.0,
            iirHighpassFR: 0.0,
            iirLowpassAR: 0.0,
            iirLowpassBR: 0.0,
            iirLowpassCR: 0.0,
            iirLowpassDR: 0.0,
            iirLowpassER: 0.0,
            iirLowpassFR: 0.0,
            count: 0,
            lowpassChase: 0.0,
            highpassChase: 0.0,
            wetChase: 0.0,
            lowpassAmount: 0.0,
            highpassAmount: 0.0,
            wet: 0.0,
            lastLowpass: 0.0,
            lastHighpass: 0.0,
            lastWet: 0.0,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((1_f64) as f32);
        self.B = ((0_f64) as f32);
        self.C = ((1_f64) as f32);
        self.iirHighpassAL = 0_f64;
        self.iirHighpassBL = 0_f64;
        self.iirHighpassCL = 0_f64;
        self.iirHighpassDL = 0_f64;
        self.iirHighpassEL = 0_f64;
        self.iirHighpassFL = 0_f64;
        self.iirLowpassAL = 0_f64;
        self.iirLowpassBL = 0_f64;
        self.iirLowpassCL = 0_f64;
        self.iirLowpassDL = 0_f64;
        self.iirLowpassEL = 0_f64;
        self.iirLowpassFL = 0_f64;
        self.iirHighpassAR = 0_f64;
        self.iirHighpassBR = 0_f64;
        self.iirHighpassCR = 0_f64;
        self.iirHighpassDR = 0_f64;
        self.iirHighpassER = 0_f64;
        self.iirHighpassFR = 0_f64;
        self.iirLowpassAR = 0_f64;
        self.iirLowpassBR = 0_f64;
        self.iirLowpassCR = 0_f64;
        self.iirLowpassDR = 0_f64;
        self.iirLowpassER = 0_f64;
        self.iirLowpassFR = 0_f64;
        self.count = 0;
        self.lowpassChase = 0_f64;
        self.highpassChase = 0_f64;
        self.wetChase = 0_f64;
        self.lowpassAmount = 1_f64;
        self.highpassAmount = 0_f64;
        self.wet = 1_f64;
        self.lastLowpass = 1000_f64;
        self.lastHighpass = 1000_f64;
        self.lastWet = 1000_f64;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for Capacitor {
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
                    vst_strncpy(text, "Lowpass");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Highpass");
                    break 'sw1;
                }
                2 => {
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
        let mut v: f32 = ((atof(str)) as f32);
        (*f) = ((((v) as f64) / 100_f64) as f32);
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
        self.lowpassChase = pow(((self.A) as f64), ((2) as f64));
        self.highpassChase = pow(((self.B) as f64), ((2) as f64));
        self.wetChase = ((self.C) as f64);
        let mut lowpassSpeed: f64 =
            (((300) as f64) / (fabs((self.lastLowpass - self.lowpassChase)) + 1_f64));
        let mut highpassSpeed: f64 =
            (((300) as f64) / (fabs((self.lastHighpass - self.highpassChase)) + 1_f64));
        let mut wetSpeed: f64 = (((300) as f64) / (fabs((self.lastWet - self.wetChase)) + 1_f64));
        self.lastLowpass = self.lowpassChase;
        self.lastHighpass = self.highpassChase;
        self.lastWet = self.wetChase;
        let mut invLowpass: f64 = 0.0;
        let mut invHighpass: f64 = 0.0;
        let mut dry: f64 = 0.0;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut drySampleL: f32 = 0.0;
        let mut drySampleR: f32 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = ((inputSampleL) as f32);
            drySampleR = ((inputSampleR) as f32);
            self.lowpassAmount = (((self.lowpassAmount * lowpassSpeed) + self.lowpassChase)
                / (lowpassSpeed + 1_f64));
            invLowpass = (1_f64 - self.lowpassAmount);
            self.highpassAmount = (((self.highpassAmount * highpassSpeed) + self.highpassChase)
                / (highpassSpeed + 1_f64));
            invHighpass = (1_f64 - self.highpassAmount);
            self.wet = (((self.wet * wetSpeed) + self.wetChase) / (wetSpeed + 1_f64));
            dry = (1_f64 - self.wet);
            self.count = self.count.wrapping_add(1);
            if (self.count > 5) {
                self.count = 0;
            }
            'sw1: {
                let __sw = self.count;
                match __sw {
                    0 => {
                        self.iirHighpassAL = ((self.iirHighpassAL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassAL;
                        self.iirLowpassAL = ((self.iirLowpassAL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassAL;
                        self.iirHighpassBL = ((self.iirHighpassBL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassBL;
                        self.iirLowpassBL = ((self.iirLowpassBL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassBL;
                        self.iirHighpassDL = ((self.iirHighpassDL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassDL;
                        self.iirLowpassDL = ((self.iirLowpassDL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassDL;
                        self.iirHighpassAR = ((self.iirHighpassAR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassAR;
                        self.iirLowpassAR = ((self.iirLowpassAR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassAR;
                        self.iirHighpassBR = ((self.iirHighpassBR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassBR;
                        self.iirLowpassBR = ((self.iirLowpassBR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassBR;
                        self.iirHighpassDR = ((self.iirHighpassDR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassDR;
                        self.iirLowpassDR = ((self.iirLowpassDR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassDR;
                        break 'sw1;
                    }
                    1 => {
                        self.iirHighpassAL = ((self.iirHighpassAL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassAL;
                        self.iirLowpassAL = ((self.iirLowpassAL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassAL;
                        self.iirHighpassCL = ((self.iirHighpassCL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassCL;
                        self.iirLowpassCL = ((self.iirLowpassCL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassCL;
                        self.iirHighpassEL = ((self.iirHighpassEL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassEL;
                        self.iirLowpassEL = ((self.iirLowpassEL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassEL;
                        self.iirHighpassAR = ((self.iirHighpassAR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassAR;
                        self.iirLowpassAR = ((self.iirLowpassAR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassAR;
                        self.iirHighpassCR = ((self.iirHighpassCR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassCR;
                        self.iirLowpassCR = ((self.iirLowpassCR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassCR;
                        self.iirHighpassER = ((self.iirHighpassER * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassER;
                        self.iirLowpassER = ((self.iirLowpassER * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassER;
                        break 'sw1;
                    }
                    2 => {
                        self.iirHighpassAL = ((self.iirHighpassAL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassAL;
                        self.iirLowpassAL = ((self.iirLowpassAL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassAL;
                        self.iirHighpassBL = ((self.iirHighpassBL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassBL;
                        self.iirLowpassBL = ((self.iirLowpassBL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassBL;
                        self.iirHighpassFL = ((self.iirHighpassFL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassFL;
                        self.iirLowpassFL = ((self.iirLowpassFL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassFL;
                        self.iirHighpassAR = ((self.iirHighpassAR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassAR;
                        self.iirLowpassAR = ((self.iirLowpassAR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassAR;
                        self.iirHighpassBR = ((self.iirHighpassBR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassBR;
                        self.iirLowpassBR = ((self.iirLowpassBR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassBR;
                        self.iirHighpassFR = ((self.iirHighpassFR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassFR;
                        self.iirLowpassFR = ((self.iirLowpassFR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassFR;
                        break 'sw1;
                    }
                    3 => {
                        self.iirHighpassAL = ((self.iirHighpassAL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassAL;
                        self.iirLowpassAL = ((self.iirLowpassAL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassAL;
                        self.iirHighpassCL = ((self.iirHighpassCL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassCL;
                        self.iirLowpassCL = ((self.iirLowpassCL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassCL;
                        self.iirHighpassDL = ((self.iirHighpassDL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassDL;
                        self.iirLowpassDL = ((self.iirLowpassDL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassDL;
                        self.iirHighpassAR = ((self.iirHighpassAR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassAR;
                        self.iirLowpassAR = ((self.iirLowpassAR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassAR;
                        self.iirHighpassCR = ((self.iirHighpassCR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassCR;
                        self.iirLowpassCR = ((self.iirLowpassCR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassCR;
                        self.iirHighpassDR = ((self.iirHighpassDR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassDR;
                        self.iirLowpassDR = ((self.iirLowpassDR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassDR;
                        break 'sw1;
                    }
                    4 => {
                        self.iirHighpassAL = ((self.iirHighpassAL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassAL;
                        self.iirLowpassAL = ((self.iirLowpassAL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassAL;
                        self.iirHighpassBL = ((self.iirHighpassBL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassBL;
                        self.iirLowpassBL = ((self.iirLowpassBL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassBL;
                        self.iirHighpassEL = ((self.iirHighpassEL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassEL;
                        self.iirLowpassEL = ((self.iirLowpassEL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassEL;
                        self.iirHighpassAR = ((self.iirHighpassAR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassAR;
                        self.iirLowpassAR = ((self.iirLowpassAR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassAR;
                        self.iirHighpassBR = ((self.iirHighpassBR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassBR;
                        self.iirLowpassBR = ((self.iirLowpassBR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassBR;
                        self.iirHighpassER = ((self.iirHighpassER * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassER;
                        self.iirLowpassER = ((self.iirLowpassER * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassER;
                        break 'sw1;
                    }
                    5 => {
                        self.iirHighpassAL = ((self.iirHighpassAL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassAL;
                        self.iirLowpassAL = ((self.iirLowpassAL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassAL;
                        self.iirHighpassCL = ((self.iirHighpassCL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassCL;
                        self.iirLowpassCL = ((self.iirLowpassCL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassCL;
                        self.iirHighpassFL = ((self.iirHighpassFL * invHighpass)
                            + (inputSampleL * self.highpassAmount));
                        inputSampleL -= self.iirHighpassFL;
                        self.iirLowpassFL = ((self.iirLowpassFL * invLowpass)
                            + (inputSampleL * self.lowpassAmount));
                        inputSampleL = self.iirLowpassFL;
                        self.iirHighpassAR = ((self.iirHighpassAR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassAR;
                        self.iirLowpassAR = ((self.iirLowpassAR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassAR;
                        self.iirHighpassCR = ((self.iirHighpassCR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassCR;
                        self.iirLowpassCR = ((self.iirLowpassCR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassCR;
                        self.iirHighpassFR = ((self.iirHighpassFR * invHighpass)
                            + (inputSampleR * self.highpassAmount));
                        inputSampleR -= self.iirHighpassFR;
                        self.iirLowpassFR = ((self.iirLowpassFR * invLowpass)
                            + (inputSampleR * self.lowpassAmount));
                        inputSampleR = self.iirLowpassFR;
                        break 'sw1;
                    }
                    _ => {}
                }
            }
            inputSampleL = ((((drySampleL) as f64) * dry) + (inputSampleL * self.wet));
            inputSampleR = ((((drySampleR) as f64) * dry) + (inputSampleR * self.wet));
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
