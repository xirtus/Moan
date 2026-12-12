// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows ToVinyl4: port of `libs/airwindows/src/{ToVinyl4.h, ToVinyl4.cpp, ToVinyl4Proc.cpp}` as shipped in Surge XT.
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

pub struct ToVinyl4 {
    pub base: AwBase,
    ataLastOutL: f64,
    ataLastOutR: f64,
    s1L: f64,
    s2L: f64,
    s3L: f64,
    o1L: f64,
    o2L: f64,
    o3L: f64,
    m1L: f64,
    m2L: f64,
    s1R: f64,
    s2R: f64,
    s3R: f64,
    o1R: f64,
    o2R: f64,
    o3R: f64,
    m1R: f64,
    m2R: f64,
    desL: f64,
    desR: f64,
    midSampleA: f64,
    midSampleB: f64,
    midSampleC: f64,
    midSampleD: f64,
    midSampleE: f64,
    midSampleF: f64,
    midSampleG: f64,
    midSampleH: f64,
    midSampleI: f64,
    midSampleJ: f64,
    midSampleK: f64,
    midSampleL: f64,
    midSampleM: f64,
    midSampleN: f64,
    midSampleO: f64,
    midSampleP: f64,
    midSampleQ: f64,
    midSampleR: f64,
    midSampleS: f64,
    midSampleT: f64,
    midSampleU: f64,
    midSampleV: f64,
    midSampleW: f64,
    midSampleX: f64,
    midSampleY: f64,
    midSampleZ: f64,
    sideSampleA: f64,
    sideSampleB: f64,
    sideSampleC: f64,
    sideSampleD: f64,
    sideSampleE: f64,
    sideSampleF: f64,
    sideSampleG: f64,
    sideSampleH: f64,
    sideSampleI: f64,
    sideSampleJ: f64,
    sideSampleK: f64,
    sideSampleL: f64,
    sideSampleM: f64,
    sideSampleN: f64,
    sideSampleO: f64,
    sideSampleP: f64,
    sideSampleQ: f64,
    sideSampleR: f64,
    sideSampleS: f64,
    sideSampleT: f64,
    sideSampleU: f64,
    sideSampleV: f64,
    sideSampleW: f64,
    sideSampleX: f64,
    sideSampleY: f64,
    sideSampleZ: f64,
    aMid: [f64; 11],
    bMid: [f64; 11],
    fMid: [f64; 11],
    aSide: [f64; 11],
    bSide: [f64; 11],
    fSide: [f64; 11],
    aMidPrev: f64,
    aSidePrev: f64,
    bMidPrev: f64,
    bSidePrev: f64,
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl ToVinyl4 {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(ToVinyl4 {
            base: AwBase::new(4),
            ataLastOutL: 0.0,
            ataLastOutR: 0.0,
            s1L: 0.0,
            s2L: 0.0,
            s3L: 0.0,
            o1L: 0.0,
            o2L: 0.0,
            o3L: 0.0,
            m1L: 0.0,
            m2L: 0.0,
            s1R: 0.0,
            s2R: 0.0,
            s3R: 0.0,
            o1R: 0.0,
            o2R: 0.0,
            o3R: 0.0,
            m1R: 0.0,
            m2R: 0.0,
            desL: 0.0,
            desR: 0.0,
            midSampleA: 0.0,
            midSampleB: 0.0,
            midSampleC: 0.0,
            midSampleD: 0.0,
            midSampleE: 0.0,
            midSampleF: 0.0,
            midSampleG: 0.0,
            midSampleH: 0.0,
            midSampleI: 0.0,
            midSampleJ: 0.0,
            midSampleK: 0.0,
            midSampleL: 0.0,
            midSampleM: 0.0,
            midSampleN: 0.0,
            midSampleO: 0.0,
            midSampleP: 0.0,
            midSampleQ: 0.0,
            midSampleR: 0.0,
            midSampleS: 0.0,
            midSampleT: 0.0,
            midSampleU: 0.0,
            midSampleV: 0.0,
            midSampleW: 0.0,
            midSampleX: 0.0,
            midSampleY: 0.0,
            midSampleZ: 0.0,
            sideSampleA: 0.0,
            sideSampleB: 0.0,
            sideSampleC: 0.0,
            sideSampleD: 0.0,
            sideSampleE: 0.0,
            sideSampleF: 0.0,
            sideSampleG: 0.0,
            sideSampleH: 0.0,
            sideSampleI: 0.0,
            sideSampleJ: 0.0,
            sideSampleK: 0.0,
            sideSampleL: 0.0,
            sideSampleM: 0.0,
            sideSampleN: 0.0,
            sideSampleO: 0.0,
            sideSampleP: 0.0,
            sideSampleQ: 0.0,
            sideSampleR: 0.0,
            sideSampleS: 0.0,
            sideSampleT: 0.0,
            sideSampleU: 0.0,
            sideSampleV: 0.0,
            sideSampleW: 0.0,
            sideSampleX: 0.0,
            sideSampleY: 0.0,
            sideSampleZ: 0.0,
            aMid: [0.0; 11],
            bMid: [0.0; 11],
            fMid: [0.0; 11],
            aSide: [0.0; 11],
            bSide: [0.0; 11],
            fSide: [0.0; 11],
            aMidPrev: 0.0,
            aSidePrev: 0.0,
            bMidPrev: 0.0,
            bSidePrev: 0.0,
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
        {
            let mut count: i32 = 0;
            while (count < 11) {
                self.aMid[(count) as usize] = 0_f64;
                self.bMid[(count) as usize] = 0_f64;
                self.fMid[(count) as usize] = 0_f64;
                self.aSide[(count) as usize] = 0_f64;
                self.bSide[(count) as usize] = 0_f64;
                self.fSide[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        self.aMidPrev = 0_f64;
        self.aSidePrev = 0_f64;
        self.bMidPrev = 0_f64;
        self.bSidePrev = 0_f64;
        self.ataLastOutL = {
            let __t = 0_f64;
            self.ataLastOutR = __t;
            __t
        };
        self.midSampleA = 0_f64;
        self.midSampleB = 0_f64;
        self.midSampleC = 0_f64;
        self.midSampleD = 0_f64;
        self.midSampleE = 0_f64;
        self.midSampleF = 0_f64;
        self.midSampleG = 0_f64;
        self.midSampleH = 0_f64;
        self.midSampleI = 0_f64;
        self.midSampleJ = 0_f64;
        self.midSampleK = 0_f64;
        self.midSampleL = 0_f64;
        self.midSampleM = 0_f64;
        self.midSampleN = 0_f64;
        self.midSampleO = 0_f64;
        self.midSampleP = 0_f64;
        self.midSampleQ = 0_f64;
        self.midSampleR = 0_f64;
        self.midSampleS = 0_f64;
        self.midSampleT = 0_f64;
        self.midSampleU = 0_f64;
        self.midSampleV = 0_f64;
        self.midSampleW = 0_f64;
        self.midSampleX = 0_f64;
        self.midSampleY = 0_f64;
        self.midSampleZ = 0_f64;
        self.sideSampleA = 0_f64;
        self.sideSampleB = 0_f64;
        self.sideSampleC = 0_f64;
        self.sideSampleD = 0_f64;
        self.sideSampleE = 0_f64;
        self.sideSampleF = 0_f64;
        self.sideSampleG = 0_f64;
        self.sideSampleH = 0_f64;
        self.sideSampleI = 0_f64;
        self.sideSampleJ = 0_f64;
        self.sideSampleK = 0_f64;
        self.sideSampleL = 0_f64;
        self.sideSampleM = 0_f64;
        self.sideSampleN = 0_f64;
        self.sideSampleO = 0_f64;
        self.sideSampleP = 0_f64;
        self.sideSampleQ = 0_f64;
        self.sideSampleR = 0_f64;
        self.sideSampleS = 0_f64;
        self.sideSampleT = 0_f64;
        self.sideSampleU = 0_f64;
        self.sideSampleV = 0_f64;
        self.sideSampleW = 0_f64;
        self.sideSampleX = 0_f64;
        self.sideSampleY = 0_f64;
        self.sideSampleZ = 0_f64;
        self.s1L = {
            let __t = {
                let __t = 0_f64;
                self.s3L = __t;
                __t
            };
            self.s2L = __t;
            __t
        };
        self.o1L = {
            let __t = {
                let __t = 0_f64;
                self.o3L = __t;
                __t
            };
            self.o2L = __t;
            __t
        };
        self.m1L = {
            let __t = {
                let __t = 0_f64;
                self.desL = __t;
                __t
            };
            self.m2L = __t;
            __t
        };
        self.s1R = {
            let __t = {
                let __t = 0_f64;
                self.s3R = __t;
                __t
            };
            self.s2R = __t;
            __t
        };
        self.o1R = {
            let __t = {
                let __t = 0_f64;
                self.o3R = __t;
                __t
            };
            self.o2R = __t;
            __t
        };
        self.m1R = {
            let __t = {
                let __t = 0_f64;
                self.desR = __t;
                __t
            };
            self.m2R = __t;
            __t
        };
        self.A = ((0.20341899999999999_f64) as f32);
        self.B = ((0.34240510000000002_f64) as f32);
        self.C = ((0.33000000000000002_f64) as f32);
        self.D = ((0.10000000000000001_f64) as f32);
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

impl AirWin for ToVinyl4 {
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
                    vst_strncpy(text, "Mid Highpass");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Side Highpass");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "HF Limiter");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Groove Wear");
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
                        ((((((if isExternal { extVal } else { self.A })
                            * (if isExternal { extVal } else { self.A }))
                            as f64)
                            * 290_f64)
                            + 10_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                1 => {
                    self.base.float2string(
                        ((((((if isExternal { extVal } else { self.B })
                            * (if isExternal { extVal } else { self.B }))
                            as f64)
                            * 290_f64)
                            + 10_f64) as f32),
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
                0 => {
                    vst_strncpy(text, "Hz");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Hz");
                    break 'sw1;
                }
                2 | 3 => {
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
        let mut fusswithscale: f64 = ((50000) as f64);
        let mut cutofffreq: f64 = ((((self.A * self.A) as f64) * 290_f64) + 10_f64);
        let mut resonance: f64 = 0.99199999999999999_f64;
        let mut midAmount: f64 = (cutofffreq / fusswithscale);
        midAmount /= overallscale;
        let mut midAmountA: f64 = (midAmount * resonance);
        let mut midAmountB: f64 = (midAmountA * resonance);
        let mut midAmountC: f64 = (midAmountB * resonance);
        let mut midAmountD: f64 = (midAmountC * resonance);
        let mut midAmountE: f64 = (midAmountD * resonance);
        let mut midAmountF: f64 = (midAmountE * resonance);
        let mut midAmountG: f64 = (midAmountF * resonance);
        let mut midAmountH: f64 = (midAmountG * resonance);
        let mut midAmountI: f64 = (midAmountH * resonance);
        let mut midAmountJ: f64 = (midAmountI * resonance);
        let mut midAmountK: f64 = (midAmountJ * resonance);
        let mut midAmountL: f64 = (midAmountK * resonance);
        let mut midAmountM: f64 = (midAmountL * resonance);
        let mut midAmountN: f64 = (midAmountM * resonance);
        let mut midAmountO: f64 = (midAmountN * resonance);
        let mut midAmountP: f64 = (midAmountO * resonance);
        let mut midAmountQ: f64 = (midAmountP * resonance);
        let mut midAmountR: f64 = (midAmountQ * resonance);
        let mut midAmountS: f64 = (midAmountR * resonance);
        let mut midAmountT: f64 = (midAmountS * resonance);
        let mut midAmountU: f64 = (midAmountT * resonance);
        let mut midAmountV: f64 = (midAmountU * resonance);
        let mut midAmountW: f64 = (midAmountV * resonance);
        let mut midAmountX: f64 = (midAmountW * resonance);
        let mut midAmountY: f64 = (midAmountX * resonance);
        let mut midAmountZ: f64 = (midAmountY * resonance);
        let mut midaltAmountA: f64 = (1_f64 - midAmountA);
        let mut midaltAmountB: f64 = (1_f64 - midAmountB);
        let mut midaltAmountC: f64 = (1_f64 - midAmountC);
        let mut midaltAmountD: f64 = (1_f64 - midAmountD);
        let mut midaltAmountE: f64 = (1_f64 - midAmountE);
        let mut midaltAmountF: f64 = (1_f64 - midAmountF);
        let mut midaltAmountG: f64 = (1_f64 - midAmountG);
        let mut midaltAmountH: f64 = (1_f64 - midAmountH);
        let mut midaltAmountI: f64 = (1_f64 - midAmountI);
        let mut midaltAmountJ: f64 = (1_f64 - midAmountJ);
        let mut midaltAmountK: f64 = (1_f64 - midAmountK);
        let mut midaltAmountL: f64 = (1_f64 - midAmountL);
        let mut midaltAmountM: f64 = (1_f64 - midAmountM);
        let mut midaltAmountN: f64 = (1_f64 - midAmountN);
        let mut midaltAmountO: f64 = (1_f64 - midAmountO);
        let mut midaltAmountP: f64 = (1_f64 - midAmountP);
        let mut midaltAmountQ: f64 = (1_f64 - midAmountQ);
        let mut midaltAmountR: f64 = (1_f64 - midAmountR);
        let mut midaltAmountS: f64 = (1_f64 - midAmountS);
        let mut midaltAmountT: f64 = (1_f64 - midAmountT);
        let mut midaltAmountU: f64 = (1_f64 - midAmountU);
        let mut midaltAmountV: f64 = (1_f64 - midAmountV);
        let mut midaltAmountW: f64 = (1_f64 - midAmountW);
        let mut midaltAmountX: f64 = (1_f64 - midAmountX);
        let mut midaltAmountY: f64 = (1_f64 - midAmountY);
        let mut midaltAmountZ: f64 = (1_f64 - midAmountZ);
        cutofffreq = ((((self.B * self.B) as f64) * 290_f64) + 10_f64);
        let mut sideAmount: f64 = (cutofffreq / fusswithscale);
        sideAmount /= overallscale;
        let mut sideAmountA: f64 = (sideAmount * resonance);
        let mut sideAmountB: f64 = (sideAmountA * resonance);
        let mut sideAmountC: f64 = (sideAmountB * resonance);
        let mut sideAmountD: f64 = (sideAmountC * resonance);
        let mut sideAmountE: f64 = (sideAmountD * resonance);
        let mut sideAmountF: f64 = (sideAmountE * resonance);
        let mut sideAmountG: f64 = (sideAmountF * resonance);
        let mut sideAmountH: f64 = (sideAmountG * resonance);
        let mut sideAmountI: f64 = (sideAmountH * resonance);
        let mut sideAmountJ: f64 = (sideAmountI * resonance);
        let mut sideAmountK: f64 = (sideAmountJ * resonance);
        let mut sideAmountL: f64 = (sideAmountK * resonance);
        let mut sideAmountM: f64 = (sideAmountL * resonance);
        let mut sideAmountN: f64 = (sideAmountM * resonance);
        let mut sideAmountO: f64 = (sideAmountN * resonance);
        let mut sideAmountP: f64 = (sideAmountO * resonance);
        let mut sideAmountQ: f64 = (sideAmountP * resonance);
        let mut sideAmountR: f64 = (sideAmountQ * resonance);
        let mut sideAmountS: f64 = (sideAmountR * resonance);
        let mut sideAmountT: f64 = (sideAmountS * resonance);
        let mut sideAmountU: f64 = (sideAmountT * resonance);
        let mut sideAmountV: f64 = (sideAmountU * resonance);
        let mut sideAmountW: f64 = (sideAmountV * resonance);
        let mut sideAmountX: f64 = (sideAmountW * resonance);
        let mut sideAmountY: f64 = (sideAmountX * resonance);
        let mut sideAmountZ: f64 = (sideAmountY * resonance);
        let mut sidealtAmountA: f64 = (1_f64 - sideAmountA);
        let mut sidealtAmountB: f64 = (1_f64 - sideAmountB);
        let mut sidealtAmountC: f64 = (1_f64 - sideAmountC);
        let mut sidealtAmountD: f64 = (1_f64 - sideAmountD);
        let mut sidealtAmountE: f64 = (1_f64 - sideAmountE);
        let mut sidealtAmountF: f64 = (1_f64 - sideAmountF);
        let mut sidealtAmountG: f64 = (1_f64 - sideAmountG);
        let mut sidealtAmountH: f64 = (1_f64 - sideAmountH);
        let mut sidealtAmountI: f64 = (1_f64 - sideAmountI);
        let mut sidealtAmountJ: f64 = (1_f64 - sideAmountJ);
        let mut sidealtAmountK: f64 = (1_f64 - sideAmountK);
        let mut sidealtAmountL: f64 = (1_f64 - sideAmountL);
        let mut sidealtAmountM: f64 = (1_f64 - sideAmountM);
        let mut sidealtAmountN: f64 = (1_f64 - sideAmountN);
        let mut sidealtAmountO: f64 = (1_f64 - sideAmountO);
        let mut sidealtAmountP: f64 = (1_f64 - sideAmountP);
        let mut sidealtAmountQ: f64 = (1_f64 - sideAmountQ);
        let mut sidealtAmountR: f64 = (1_f64 - sideAmountR);
        let mut sidealtAmountS: f64 = (1_f64 - sideAmountS);
        let mut sidealtAmountT: f64 = (1_f64 - sideAmountT);
        let mut sidealtAmountU: f64 = (1_f64 - sideAmountU);
        let mut sidealtAmountV: f64 = (1_f64 - sideAmountV);
        let mut sidealtAmountW: f64 = (1_f64 - sideAmountW);
        let mut sidealtAmountX: f64 = (1_f64 - sideAmountX);
        let mut sidealtAmountY: f64 = (1_f64 - sideAmountY);
        let mut sidealtAmountZ: f64 = (1_f64 - sideAmountZ);
        let mut tempMid: f64 = 0.0;
        let mut tempSide: f64 = 0.0;
        let mut intensity: f64 =
            (pow(((self.C) as f64), ((3) as f64)) * (((32) as f64) / overallscale));
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut senseL: f64 = 0.0;
        let mut senseR: f64 = 0.0;
        let mut smoothL: f64 = 0.0;
        let mut smoothR: f64 = 0.0;
        let mut mid: f64 = 0.0;
        let mut side: f64 = 0.0;
        overallscale = ((((self.D) as f64) * 9_f64) + 1_f64);
        let mut gain: f64 = overallscale;
        if (gain > 1_f64) {
            self.fMid[0] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[0] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[1] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[1] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[2] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[2] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[3] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[3] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[4] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[4] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[5] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[5] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[6] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[6] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[7] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[7] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[8] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[8] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fMid[9] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fMid[9] = gain;
            gain = 0_f64;
        }
        if (overallscale < 1_f64) {
            overallscale = 1_f64;
        }
        self.fMid[0] /= overallscale;
        self.fMid[1] /= overallscale;
        self.fMid[2] /= overallscale;
        self.fMid[3] /= overallscale;
        self.fMid[4] /= overallscale;
        self.fMid[5] /= overallscale;
        self.fMid[6] /= overallscale;
        self.fMid[7] /= overallscale;
        self.fMid[8] /= overallscale;
        self.fMid[9] /= overallscale;
        overallscale = ((((self.D) as f64) * 4.5_f64) + 1_f64);
        gain = overallscale;
        if (gain > 1_f64) {
            self.fSide[0] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fSide[0] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fSide[1] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fSide[1] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fSide[2] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fSide[2] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fSide[3] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fSide[3] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fSide[4] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fSide[4] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fSide[5] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fSide[5] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fSide[6] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fSide[6] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fSide[7] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fSide[7] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fSide[8] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fSide[8] = gain;
            gain = 0_f64;
        }
        if (gain > 1_f64) {
            self.fSide[9] = 1_f64;
            gain -= 1_f64;
        } else {
            self.fSide[9] = gain;
            gain = 0_f64;
        }
        if (overallscale < 1_f64) {
            overallscale = 1_f64;
        }
        self.fSide[0] /= overallscale;
        self.fSide[1] /= overallscale;
        self.fSide[2] /= overallscale;
        self.fSide[3] /= overallscale;
        self.fSide[4] /= overallscale;
        self.fSide[5] /= overallscale;
        self.fSide[6] /= overallscale;
        self.fSide[7] /= overallscale;
        self.fSide[8] /= overallscale;
        self.fSide[9] /= overallscale;
        let mut tempSample: f64 = 0.0;
        let mut accumulatorSample: f64 = 0.0;
        let mut midCorrection: f64 = 0.0;
        let mut sideCorrection: f64 = 0.0;
        let mut correction: f64 = 0.0;
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            if (fabs(inputSampleL) < 1.18E-23_f64) {
                inputSampleL = (((self.fpdL) as f64) * 1.18E-17_f64);
            }
            if (fabs(inputSampleR) < 1.18E-23_f64) {
                inputSampleR = (((self.fpdR) as f64) * 1.18E-17_f64);
            }
            self.s3L = self.s2L;
            self.s2L = self.s1L;
            self.s1L = inputSampleL;
            smoothL = (((self.s3L + self.s2L) + self.s1L) / 3_f64);
            self.m1L = ((self.s1L - self.s2L) * ((self.s1L - self.s2L) / 1.3_f64));
            self.m2L = ((self.s2L - self.s3L) * ((self.s1L - self.s2L) / 1.3_f64));
            senseL = fabs((self.m1L - self.m2L));
            senseL = ((intensity * intensity) * senseL);
            self.o3L = self.o2L;
            self.o2L = self.o1L;
            self.o1L = senseL;
            if (self.o2L > senseL) {
                senseL = self.o2L;
            }
            if (self.o3L > senseL) {
                senseL = self.o3L;
            }
            self.s3R = self.s2R;
            self.s2R = self.s1R;
            self.s1R = inputSampleR;
            smoothR = (((self.s3R + self.s2R) + self.s1R) / 3_f64);
            self.m1R = ((self.s1R - self.s2R) * ((self.s1R - self.s2R) / 1.3_f64));
            self.m2R = ((self.s2R - self.s3R) * ((self.s1R - self.s2R) / 1.3_f64));
            senseR = fabs((self.m1R - self.m2R));
            senseR = ((intensity * intensity) * senseR);
            self.o3R = self.o2R;
            self.o2R = self.o1R;
            self.o1R = senseR;
            if (self.o2R > senseR) {
                senseR = self.o2R;
            }
            if (self.o3R > senseR) {
                senseR = self.o3R;
            }
            if (senseL > 1_f64) {
                senseL = 1_f64;
            }
            if (senseR > 1_f64) {
                senseR = 1_f64;
            }
            inputSampleL *= (1_f64 - senseL);
            inputSampleR *= (1_f64 - senseR);
            inputSampleL += (smoothL * senseL);
            inputSampleR += (smoothR * senseR);
            tempMid = {
                let __t = (inputSampleL + inputSampleR);
                mid = __t;
                __t
            };
            tempSide = {
                let __t = (inputSampleL - inputSampleR);
                side = __t;
                __t
            };
            tempSample = mid;
            self.midSampleA = ((self.midSampleA * midaltAmountA) + (tempSample * midAmountA));
            tempSample -= self.midSampleA;
            self.midSampleB = ((self.midSampleB * midaltAmountB) + (tempSample * midAmountB));
            tempSample -= self.midSampleB;
            self.midSampleC = ((self.midSampleC * midaltAmountC) + (tempSample * midAmountC));
            tempSample -= self.midSampleC;
            self.midSampleD = ((self.midSampleD * midaltAmountD) + (tempSample * midAmountD));
            tempSample -= self.midSampleD;
            self.midSampleE = ((self.midSampleE * midaltAmountE) + (tempSample * midAmountE));
            tempSample -= self.midSampleE;
            self.midSampleF = ((self.midSampleF * midaltAmountF) + (tempSample * midAmountF));
            tempSample -= self.midSampleF;
            self.midSampleG = ((self.midSampleG * midaltAmountG) + (tempSample * midAmountG));
            tempSample -= self.midSampleG;
            self.midSampleH = ((self.midSampleH * midaltAmountH) + (tempSample * midAmountH));
            tempSample -= self.midSampleH;
            self.midSampleI = ((self.midSampleI * midaltAmountI) + (tempSample * midAmountI));
            tempSample -= self.midSampleI;
            self.midSampleJ = ((self.midSampleJ * midaltAmountJ) + (tempSample * midAmountJ));
            tempSample -= self.midSampleJ;
            self.midSampleK = ((self.midSampleK * midaltAmountK) + (tempSample * midAmountK));
            tempSample -= self.midSampleK;
            self.midSampleL = ((self.midSampleL * midaltAmountL) + (tempSample * midAmountL));
            tempSample -= self.midSampleL;
            self.midSampleM = ((self.midSampleM * midaltAmountM) + (tempSample * midAmountM));
            tempSample -= self.midSampleM;
            self.midSampleN = ((self.midSampleN * midaltAmountN) + (tempSample * midAmountN));
            tempSample -= self.midSampleN;
            self.midSampleO = ((self.midSampleO * midaltAmountO) + (tempSample * midAmountO));
            tempSample -= self.midSampleO;
            self.midSampleP = ((self.midSampleP * midaltAmountP) + (tempSample * midAmountP));
            tempSample -= self.midSampleP;
            self.midSampleQ = ((self.midSampleQ * midaltAmountQ) + (tempSample * midAmountQ));
            tempSample -= self.midSampleQ;
            self.midSampleR = ((self.midSampleR * midaltAmountR) + (tempSample * midAmountR));
            tempSample -= self.midSampleR;
            self.midSampleS = ((self.midSampleS * midaltAmountS) + (tempSample * midAmountS));
            tempSample -= self.midSampleS;
            self.midSampleT = ((self.midSampleT * midaltAmountT) + (tempSample * midAmountT));
            tempSample -= self.midSampleT;
            self.midSampleU = ((self.midSampleU * midaltAmountU) + (tempSample * midAmountU));
            tempSample -= self.midSampleU;
            self.midSampleV = ((self.midSampleV * midaltAmountV) + (tempSample * midAmountV));
            tempSample -= self.midSampleV;
            self.midSampleW = ((self.midSampleW * midaltAmountW) + (tempSample * midAmountW));
            tempSample -= self.midSampleW;
            self.midSampleX = ((self.midSampleX * midaltAmountX) + (tempSample * midAmountX));
            tempSample -= self.midSampleX;
            self.midSampleY = ((self.midSampleY * midaltAmountY) + (tempSample * midAmountY));
            tempSample -= self.midSampleY;
            self.midSampleZ = ((self.midSampleZ * midaltAmountZ) + (tempSample * midAmountZ));
            tempSample -= self.midSampleZ;
            correction = {
                let __t = (mid - tempSample);
                midCorrection = __t;
                __t
            };
            mid -= correction;
            tempSample = side;
            self.sideSampleA = ((self.sideSampleA * sidealtAmountA) + (tempSample * sideAmountA));
            tempSample -= self.sideSampleA;
            self.sideSampleB = ((self.sideSampleB * sidealtAmountB) + (tempSample * sideAmountB));
            tempSample -= self.sideSampleB;
            self.sideSampleC = ((self.sideSampleC * sidealtAmountC) + (tempSample * sideAmountC));
            tempSample -= self.sideSampleC;
            self.sideSampleD = ((self.sideSampleD * sidealtAmountD) + (tempSample * sideAmountD));
            tempSample -= self.sideSampleD;
            self.sideSampleE = ((self.sideSampleE * sidealtAmountE) + (tempSample * sideAmountE));
            tempSample -= self.sideSampleE;
            self.sideSampleF = ((self.sideSampleF * sidealtAmountF) + (tempSample * sideAmountF));
            tempSample -= self.sideSampleF;
            self.sideSampleG = ((self.sideSampleG * sidealtAmountG) + (tempSample * sideAmountG));
            tempSample -= self.sideSampleG;
            self.sideSampleH = ((self.sideSampleH * sidealtAmountH) + (tempSample * sideAmountH));
            tempSample -= self.sideSampleH;
            self.sideSampleI = ((self.sideSampleI * sidealtAmountI) + (tempSample * sideAmountI));
            tempSample -= self.sideSampleI;
            self.sideSampleJ = ((self.sideSampleJ * sidealtAmountJ) + (tempSample * sideAmountJ));
            tempSample -= self.sideSampleJ;
            self.sideSampleK = ((self.sideSampleK * sidealtAmountK) + (tempSample * sideAmountK));
            tempSample -= self.sideSampleK;
            self.sideSampleL = ((self.sideSampleL * sidealtAmountL) + (tempSample * sideAmountL));
            tempSample -= self.sideSampleL;
            self.sideSampleM = ((self.sideSampleM * sidealtAmountM) + (tempSample * sideAmountM));
            tempSample -= self.sideSampleM;
            self.sideSampleN = ((self.sideSampleN * sidealtAmountN) + (tempSample * sideAmountN));
            tempSample -= self.sideSampleN;
            self.sideSampleO = ((self.sideSampleO * sidealtAmountO) + (tempSample * sideAmountO));
            tempSample -= self.sideSampleO;
            self.sideSampleP = ((self.sideSampleP * sidealtAmountP) + (tempSample * sideAmountP));
            tempSample -= self.sideSampleP;
            self.sideSampleQ = ((self.sideSampleQ * sidealtAmountQ) + (tempSample * sideAmountQ));
            tempSample -= self.sideSampleQ;
            self.sideSampleR = ((self.sideSampleR * sidealtAmountR) + (tempSample * sideAmountR));
            tempSample -= self.sideSampleR;
            self.sideSampleS = ((self.sideSampleS * sidealtAmountS) + (tempSample * sideAmountS));
            tempSample -= self.sideSampleS;
            self.sideSampleT = ((self.sideSampleT * sidealtAmountT) + (tempSample * sideAmountT));
            tempSample -= self.sideSampleT;
            self.sideSampleU = ((self.sideSampleU * sidealtAmountU) + (tempSample * sideAmountU));
            tempSample -= self.sideSampleU;
            self.sideSampleV = ((self.sideSampleV * sidealtAmountV) + (tempSample * sideAmountV));
            tempSample -= self.sideSampleV;
            self.sideSampleW = ((self.sideSampleW * sidealtAmountW) + (tempSample * sideAmountW));
            tempSample -= self.sideSampleW;
            self.sideSampleX = ((self.sideSampleX * sidealtAmountX) + (tempSample * sideAmountX));
            tempSample -= self.sideSampleX;
            self.sideSampleY = ((self.sideSampleY * sidealtAmountY) + (tempSample * sideAmountY));
            tempSample -= self.sideSampleY;
            self.sideSampleZ = ((self.sideSampleZ * sidealtAmountZ) + (tempSample * sideAmountZ));
            tempSample -= self.sideSampleZ;
            correction = {
                let __t = (side - tempSample);
                sideCorrection = __t;
                __t
            };
            side -= correction;
            self.aMid[9] = self.aMid[8];
            self.aMid[8] = self.aMid[7];
            self.aMid[7] = self.aMid[6];
            self.aMid[6] = self.aMid[5];
            self.aMid[5] = self.aMid[4];
            self.aMid[4] = self.aMid[3];
            self.aMid[3] = self.aMid[2];
            self.aMid[2] = self.aMid[1];
            self.aMid[1] = self.aMid[0];
            self.aMid[0] = {
                let __t = (mid - self.aMidPrev);
                accumulatorSample = __t;
                __t
            };
            accumulatorSample *= self.fMid[0];
            accumulatorSample += (self.aMid[1] * self.fMid[1]);
            accumulatorSample += (self.aMid[2] * self.fMid[2]);
            accumulatorSample += (self.aMid[3] * self.fMid[3]);
            accumulatorSample += (self.aMid[4] * self.fMid[4]);
            accumulatorSample += (self.aMid[5] * self.fMid[5]);
            accumulatorSample += (self.aMid[6] * self.fMid[6]);
            accumulatorSample += (self.aMid[7] * self.fMid[7]);
            accumulatorSample += (self.aMid[8] * self.fMid[8]);
            accumulatorSample += (self.aMid[9] * self.fMid[9]);
            correction = ((mid - self.aMidPrev) - accumulatorSample);
            midCorrection += correction;
            self.aMidPrev = mid;
            mid -= correction;
            self.aSide[9] = self.aSide[8];
            self.aSide[8] = self.aSide[7];
            self.aSide[7] = self.aSide[6];
            self.aSide[6] = self.aSide[5];
            self.aSide[5] = self.aSide[4];
            self.aSide[4] = self.aSide[3];
            self.aSide[3] = self.aSide[2];
            self.aSide[2] = self.aSide[1];
            self.aSide[1] = self.aSide[0];
            self.aSide[0] = {
                let __t = (side - self.aSidePrev);
                accumulatorSample = __t;
                __t
            };
            accumulatorSample *= self.fSide[0];
            accumulatorSample += (self.aSide[1] * self.fSide[1]);
            accumulatorSample += (self.aSide[2] * self.fSide[2]);
            accumulatorSample += (self.aSide[3] * self.fSide[3]);
            accumulatorSample += (self.aSide[4] * self.fSide[4]);
            accumulatorSample += (self.aSide[5] * self.fSide[5]);
            accumulatorSample += (self.aSide[6] * self.fSide[6]);
            accumulatorSample += (self.aSide[7] * self.fSide[7]);
            accumulatorSample += (self.aSide[8] * self.fSide[8]);
            accumulatorSample += (self.aSide[9] * self.fSide[9]);
            correction = ((side - self.aSidePrev) - accumulatorSample);
            sideCorrection += correction;
            self.aSidePrev = side;
            side -= correction;
            self.bMid[9] = self.bMid[8];
            self.bMid[8] = self.bMid[7];
            self.bMid[7] = self.bMid[6];
            self.bMid[6] = self.bMid[5];
            self.bMid[5] = self.bMid[4];
            self.bMid[4] = self.bMid[3];
            self.bMid[3] = self.bMid[2];
            self.bMid[2] = self.bMid[1];
            self.bMid[1] = self.bMid[0];
            self.bMid[0] = {
                let __t = (mid - self.bMidPrev);
                accumulatorSample = __t;
                __t
            };
            accumulatorSample *= self.fMid[0];
            accumulatorSample += (self.bMid[1] * self.fMid[1]);
            accumulatorSample += (self.bMid[2] * self.fMid[2]);
            accumulatorSample += (self.bMid[3] * self.fMid[3]);
            accumulatorSample += (self.bMid[4] * self.fMid[4]);
            accumulatorSample += (self.bMid[5] * self.fMid[5]);
            accumulatorSample += (self.bMid[6] * self.fMid[6]);
            accumulatorSample += (self.bMid[7] * self.fMid[7]);
            accumulatorSample += (self.bMid[8] * self.fMid[8]);
            accumulatorSample += (self.bMid[9] * self.fMid[9]);
            correction = ((mid - self.bMidPrev) - accumulatorSample);
            midCorrection += correction;
            self.bMidPrev = mid;
            self.bSide[9] = self.bSide[8];
            self.bSide[8] = self.bSide[7];
            self.bSide[7] = self.bSide[6];
            self.bSide[6] = self.bSide[5];
            self.bSide[5] = self.bSide[4];
            self.bSide[4] = self.bSide[3];
            self.bSide[3] = self.bSide[2];
            self.bSide[2] = self.bSide[1];
            self.bSide[1] = self.bSide[0];
            self.bSide[0] = {
                let __t = (side - self.bSidePrev);
                accumulatorSample = __t;
                __t
            };
            accumulatorSample *= self.fSide[0];
            accumulatorSample += (self.bSide[1] * self.fSide[1]);
            accumulatorSample += (self.bSide[2] * self.fSide[2]);
            accumulatorSample += (self.bSide[3] * self.fSide[3]);
            accumulatorSample += (self.bSide[4] * self.fSide[4]);
            accumulatorSample += (self.bSide[5] * self.fSide[5]);
            accumulatorSample += (self.bSide[6] * self.fSide[6]);
            accumulatorSample += (self.bSide[7] * self.fSide[7]);
            accumulatorSample += (self.bSide[8] * self.fSide[8]);
            accumulatorSample += (self.bSide[9] * self.fSide[9]);
            correction = ((side - self.bSidePrev) - accumulatorSample);
            sideCorrection += correction;
            self.bSidePrev = side;
            mid = (tempMid - midCorrection);
            side = (tempSide - sideCorrection);
            inputSampleL = ((mid + side) / 2_f64);
            inputSampleR = ((mid - side) / 2_f64);
            senseL /= 2_f64;
            senseR /= 2_f64;
            accumulatorSample = ((self.ataLastOutL * senseL) + (inputSampleL * (1_f64 - senseL)));
            self.ataLastOutL = inputSampleL;
            inputSampleL = accumulatorSample;
            accumulatorSample = ((self.ataLastOutR * senseR) + (inputSampleR * (1_f64 - senseR)));
            self.ataLastOutR = inputSampleR;
            inputSampleR = accumulatorSample;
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
