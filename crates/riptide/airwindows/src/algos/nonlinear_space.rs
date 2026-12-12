// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows NonlinearSpace: port of `libs/airwindows/src/{NonlinearSpace.h, NonlinearSpace.cpp, NonlinearSpaceProc.cpp}` as shipped in Surge XT.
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

pub struct NonlinearSpace {
    pub base: AwBase,
    avgInputL: f64,
    avgOutputL: f64,
    avg2InputL: f64,
    avg2OutputL: f64,
    avgInputR: f64,
    avgOutputR: f64,
    avg2InputR: f64,
    avg2OutputR: f64,
    a2vgInputL: f64,
    a2vgOutputL: f64,
    a2vg2InputL: f64,
    a2vg2OutputL: f64,
    a2vgInputR: f64,
    a2vgOutputR: f64,
    a2vg2InputR: f64,
    a2vg2OutputR: f64,
    verboutL: f64,
    verboutR: f64,
    iirCCSampleL: f64,
    iirCCSampleR: f64,
    iirSampleL: f64,
    iirSampleR: f64,
    dMid: Vec<f64>,
    dSide: Vec<f64>,
    dLeft: Vec<f64>,
    dRight: Vec<f64>,
    dpreR: Vec<f64>,
    dpreL: Vec<f64>,
    dA: Vec<f64>,
    dB: Vec<f64>,
    dC: Vec<f64>,
    dD: Vec<f64>,
    dE: Vec<f64>,
    dF: Vec<f64>,
    dG: Vec<f64>,
    dH: Vec<f64>,
    dI: Vec<f64>,
    dJ: Vec<f64>,
    dK: Vec<f64>,
    dL: Vec<f64>,
    dM: Vec<f64>,
    dN: Vec<f64>,
    dO: Vec<f64>,
    dP: Vec<f64>,
    dQ: Vec<f64>,
    dR: Vec<f64>,
    dS: Vec<f64>,
    dT: Vec<f64>,
    dU: Vec<f64>,
    dV: Vec<f64>,
    dW: Vec<f64>,
    dX: Vec<f64>,
    dY: Vec<f64>,
    dZ: Vec<f64>,
    interpolA: f64,
    pitchshiftA: f64,
    interpolB: f64,
    pitchshiftB: f64,
    interpolC: f64,
    pitchshiftC: f64,
    interpolD: f64,
    pitchshiftD: f64,
    interpolE: f64,
    pitchshiftE: f64,
    interpolF: f64,
    pitchshiftF: f64,
    interpolG: f64,
    pitchshiftG: f64,
    interpolH: f64,
    pitchshiftH: f64,
    interpolI: f64,
    pitchshiftI: f64,
    interpolJ: f64,
    pitchshiftJ: f64,
    interpolK: f64,
    pitchshiftK: f64,
    interpolL: f64,
    pitchshiftL: f64,
    interpolM: f64,
    pitchshiftM: f64,
    interpolN: f64,
    pitchshiftN: f64,
    interpolO: f64,
    pitchshiftO: f64,
    interpolP: f64,
    pitchshiftP: f64,
    interpolQ: f64,
    pitchshiftQ: f64,
    interpolR: f64,
    pitchshiftR: f64,
    interpolS: f64,
    pitchshiftS: f64,
    interpolT: f64,
    pitchshiftT: f64,
    interpolU: f64,
    pitchshiftU: f64,
    interpolV: f64,
    pitchshiftV: f64,
    interpolW: f64,
    pitchshiftW: f64,
    interpolX: f64,
    pitchshiftX: f64,
    interpolY: f64,
    pitchshiftY: f64,
    interpolZ: f64,
    pitchshiftZ: f64,
    oneMid: i32,
    delayMid: i32,
    maxdelayMid: i32,
    oneSide: i32,
    delaySide: i32,
    maxdelaySide: i32,
    oneLeft: i32,
    delayLeft: i32,
    maxdelayLeft: i32,
    oneRight: i32,
    delayRight: i32,
    maxdelayRight: i32,
    onepre: i32,
    delaypre: i32,
    maxdelaypre: i32,
    oneA: i32,
    twoA: i32,
    treA: i32,
    delayA: i32,
    maxdelayA: i32,
    oneB: i32,
    twoB: i32,
    treB: i32,
    delayB: i32,
    maxdelayB: i32,
    oneC: i32,
    twoC: i32,
    treC: i32,
    delayC: i32,
    maxdelayC: i32,
    oneD: i32,
    twoD: i32,
    treD: i32,
    delayD: i32,
    maxdelayD: i32,
    oneE: i32,
    twoE: i32,
    treE: i32,
    delayE: i32,
    maxdelayE: i32,
    oneF: i32,
    twoF: i32,
    treF: i32,
    delayF: i32,
    maxdelayF: i32,
    oneG: i32,
    twoG: i32,
    treG: i32,
    delayG: i32,
    maxdelayG: i32,
    oneH: i32,
    twoH: i32,
    treH: i32,
    delayH: i32,
    maxdelayH: i32,
    oneI: i32,
    twoI: i32,
    treI: i32,
    delayI: i32,
    maxdelayI: i32,
    oneJ: i32,
    twoJ: i32,
    treJ: i32,
    delayJ: i32,
    maxdelayJ: i32,
    oneK: i32,
    twoK: i32,
    treK: i32,
    delayK: i32,
    maxdelayK: i32,
    oneL: i32,
    twoL: i32,
    treL: i32,
    delayL: i32,
    maxdelayL: i32,
    oneM: i32,
    twoM: i32,
    treM: i32,
    delayM: i32,
    maxdelayM: i32,
    oneN: i32,
    twoN: i32,
    treN: i32,
    delayN: i32,
    maxdelayN: i32,
    oneO: i32,
    twoO: i32,
    treO: i32,
    delayO: i32,
    maxdelayO: i32,
    oneP: i32,
    twoP: i32,
    treP: i32,
    delayP: i32,
    maxdelayP: i32,
    oneQ: i32,
    twoQ: i32,
    treQ: i32,
    delayQ: i32,
    maxdelayQ: i32,
    oneR: i32,
    twoR: i32,
    treR: i32,
    delayR: i32,
    maxdelayR: i32,
    oneS: i32,
    twoS: i32,
    treS: i32,
    delayS: i32,
    maxdelayS: i32,
    oneT: i32,
    twoT: i32,
    treT: i32,
    delayT: i32,
    maxdelayT: i32,
    oneU: i32,
    twoU: i32,
    treU: i32,
    delayU: i32,
    maxdelayU: i32,
    oneV: i32,
    twoV: i32,
    treV: i32,
    delayV: i32,
    maxdelayV: i32,
    oneW: i32,
    twoW: i32,
    treW: i32,
    delayW: i32,
    maxdelayW: i32,
    oneX: i32,
    twoX: i32,
    treX: i32,
    delayX: i32,
    maxdelayX: i32,
    oneY: i32,
    twoY: i32,
    treY: i32,
    delayY: i32,
    maxdelayY: i32,
    oneZ: i32,
    twoZ: i32,
    treZ: i32,
    delayZ: i32,
    maxdelayZ: i32,
    savedPredelay: f64,
    savedRoomsize: f64,
    countdown: i32,
    lowpassSampleAA: f64,
    lowpassSampleAB: f64,
    lowpassSampleBA: f64,
    lowpassSampleBB: f64,
    lowpassSampleCA: f64,
    lowpassSampleCB: f64,
    lowpassSampleDA: f64,
    lowpassSampleDB: f64,
    lowpassSampleE: f64,
    lowpassSampleF: f64,
    lowpassSampleG: f64,
    rowpassSampleAA: f64,
    rowpassSampleAB: f64,
    rowpassSampleBA: f64,
    rowpassSampleBB: f64,
    rowpassSampleCA: f64,
    rowpassSampleCB: f64,
    rowpassSampleDA: f64,
    rowpassSampleDB: f64,
    rowpassSampleE: f64,
    rowpassSampleF: f64,
    rowpassSampleG: f64,
    flip: bool,
    nonlin: f64,
    fpdL: u32,
    fpdR: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
    E: f32,
    F: f32,
}

impl NonlinearSpace {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(NonlinearSpace {
            base: AwBase::new(6),
            avgInputL: 0.0,
            avgOutputL: 0.0,
            avg2InputL: 0.0,
            avg2OutputL: 0.0,
            avgInputR: 0.0,
            avgOutputR: 0.0,
            avg2InputR: 0.0,
            avg2OutputR: 0.0,
            a2vgInputL: 0.0,
            a2vgOutputL: 0.0,
            a2vg2InputL: 0.0,
            a2vg2OutputL: 0.0,
            a2vgInputR: 0.0,
            a2vgOutputR: 0.0,
            a2vg2InputR: 0.0,
            a2vg2OutputR: 0.0,
            verboutL: 0.0,
            verboutR: 0.0,
            iirCCSampleL: 0.0,
            iirCCSampleR: 0.0,
            iirSampleL: 0.0,
            iirSampleR: 0.0,
            dMid: vec![0.0; 2348],
            dSide: vec![0.0; 1334],
            dLeft: vec![0.0; 5924],
            dRight: vec![0.0; 5926],
            dpreR: vec![0.0; 7575],
            dpreL: vec![0.0; 7575],
            dA: vec![0.0; 7575],
            dB: vec![0.0; 7309],
            dC: vec![0.0; 7179],
            dD: vec![0.0; 6909],
            dE: vec![0.0; 6781],
            dF: vec![0.0; 6523],
            dG: vec![0.0; 5983],
            dH: vec![0.0; 5565],
            dI: vec![0.0; 5299],
            dJ: vec![0.0; 4905],
            dK: vec![0.0; 4761],
            dL: vec![0.0; 4491],
            dM: vec![0.0; 4393],
            dN: vec![0.0; 4231],
            dO: vec![0.0; 4155],
            dP: vec![0.0; 3991],
            dQ: vec![0.0; 3661],
            dR: vec![0.0; 3409],
            dS: vec![0.0; 3253],
            dT: vec![0.0; 3001],
            dU: vec![0.0; 2919],
            dV: vec![0.0; 2751],
            dW: vec![0.0; 2505],
            dX: vec![0.0; 2425],
            dY: vec![0.0; 2148],
            dZ: vec![0.0; 2090],
            interpolA: 0.0,
            pitchshiftA: 0.0,
            interpolB: 0.0,
            pitchshiftB: 0.0,
            interpolC: 0.0,
            pitchshiftC: 0.0,
            interpolD: 0.0,
            pitchshiftD: 0.0,
            interpolE: 0.0,
            pitchshiftE: 0.0,
            interpolF: 0.0,
            pitchshiftF: 0.0,
            interpolG: 0.0,
            pitchshiftG: 0.0,
            interpolH: 0.0,
            pitchshiftH: 0.0,
            interpolI: 0.0,
            pitchshiftI: 0.0,
            interpolJ: 0.0,
            pitchshiftJ: 0.0,
            interpolK: 0.0,
            pitchshiftK: 0.0,
            interpolL: 0.0,
            pitchshiftL: 0.0,
            interpolM: 0.0,
            pitchshiftM: 0.0,
            interpolN: 0.0,
            pitchshiftN: 0.0,
            interpolO: 0.0,
            pitchshiftO: 0.0,
            interpolP: 0.0,
            pitchshiftP: 0.0,
            interpolQ: 0.0,
            pitchshiftQ: 0.0,
            interpolR: 0.0,
            pitchshiftR: 0.0,
            interpolS: 0.0,
            pitchshiftS: 0.0,
            interpolT: 0.0,
            pitchshiftT: 0.0,
            interpolU: 0.0,
            pitchshiftU: 0.0,
            interpolV: 0.0,
            pitchshiftV: 0.0,
            interpolW: 0.0,
            pitchshiftW: 0.0,
            interpolX: 0.0,
            pitchshiftX: 0.0,
            interpolY: 0.0,
            pitchshiftY: 0.0,
            interpolZ: 0.0,
            pitchshiftZ: 0.0,
            oneMid: 0,
            delayMid: 0,
            maxdelayMid: 0,
            oneSide: 0,
            delaySide: 0,
            maxdelaySide: 0,
            oneLeft: 0,
            delayLeft: 0,
            maxdelayLeft: 0,
            oneRight: 0,
            delayRight: 0,
            maxdelayRight: 0,
            onepre: 0,
            delaypre: 0,
            maxdelaypre: 0,
            oneA: 0,
            twoA: 0,
            treA: 0,
            delayA: 0,
            maxdelayA: 0,
            oneB: 0,
            twoB: 0,
            treB: 0,
            delayB: 0,
            maxdelayB: 0,
            oneC: 0,
            twoC: 0,
            treC: 0,
            delayC: 0,
            maxdelayC: 0,
            oneD: 0,
            twoD: 0,
            treD: 0,
            delayD: 0,
            maxdelayD: 0,
            oneE: 0,
            twoE: 0,
            treE: 0,
            delayE: 0,
            maxdelayE: 0,
            oneF: 0,
            twoF: 0,
            treF: 0,
            delayF: 0,
            maxdelayF: 0,
            oneG: 0,
            twoG: 0,
            treG: 0,
            delayG: 0,
            maxdelayG: 0,
            oneH: 0,
            twoH: 0,
            treH: 0,
            delayH: 0,
            maxdelayH: 0,
            oneI: 0,
            twoI: 0,
            treI: 0,
            delayI: 0,
            maxdelayI: 0,
            oneJ: 0,
            twoJ: 0,
            treJ: 0,
            delayJ: 0,
            maxdelayJ: 0,
            oneK: 0,
            twoK: 0,
            treK: 0,
            delayK: 0,
            maxdelayK: 0,
            oneL: 0,
            twoL: 0,
            treL: 0,
            delayL: 0,
            maxdelayL: 0,
            oneM: 0,
            twoM: 0,
            treM: 0,
            delayM: 0,
            maxdelayM: 0,
            oneN: 0,
            twoN: 0,
            treN: 0,
            delayN: 0,
            maxdelayN: 0,
            oneO: 0,
            twoO: 0,
            treO: 0,
            delayO: 0,
            maxdelayO: 0,
            oneP: 0,
            twoP: 0,
            treP: 0,
            delayP: 0,
            maxdelayP: 0,
            oneQ: 0,
            twoQ: 0,
            treQ: 0,
            delayQ: 0,
            maxdelayQ: 0,
            oneR: 0,
            twoR: 0,
            treR: 0,
            delayR: 0,
            maxdelayR: 0,
            oneS: 0,
            twoS: 0,
            treS: 0,
            delayS: 0,
            maxdelayS: 0,
            oneT: 0,
            twoT: 0,
            treT: 0,
            delayT: 0,
            maxdelayT: 0,
            oneU: 0,
            twoU: 0,
            treU: 0,
            delayU: 0,
            maxdelayU: 0,
            oneV: 0,
            twoV: 0,
            treV: 0,
            delayV: 0,
            maxdelayV: 0,
            oneW: 0,
            twoW: 0,
            treW: 0,
            delayW: 0,
            maxdelayW: 0,
            oneX: 0,
            twoX: 0,
            treX: 0,
            delayX: 0,
            maxdelayX: 0,
            oneY: 0,
            twoY: 0,
            treY: 0,
            delayY: 0,
            maxdelayY: 0,
            oneZ: 0,
            twoZ: 0,
            treZ: 0,
            delayZ: 0,
            maxdelayZ: 0,
            savedPredelay: 0.0,
            savedRoomsize: 0.0,
            countdown: 0,
            lowpassSampleAA: 0.0,
            lowpassSampleAB: 0.0,
            lowpassSampleBA: 0.0,
            lowpassSampleBB: 0.0,
            lowpassSampleCA: 0.0,
            lowpassSampleCB: 0.0,
            lowpassSampleDA: 0.0,
            lowpassSampleDB: 0.0,
            lowpassSampleE: 0.0,
            lowpassSampleF: 0.0,
            lowpassSampleG: 0.0,
            rowpassSampleAA: 0.0,
            rowpassSampleAB: 0.0,
            rowpassSampleBA: 0.0,
            rowpassSampleBB: 0.0,
            rowpassSampleCA: 0.0,
            rowpassSampleCB: 0.0,
            rowpassSampleDA: 0.0,
            rowpassSampleDB: 0.0,
            rowpassSampleE: 0.0,
            rowpassSampleF: 0.0,
            rowpassSampleG: 0.0,
            flip: false,
            nonlin: 0.0,
            fpdL: 0,
            fpdR: 0,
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
        self.D = ((0.5_f64) as f32);
        self.E = ((0.5_f64) as f32);
        self.F = ((0.5_f64) as f32);
        let mut count: i32 = 0;
        {
            count = 0;
            while (count < 2347) {
                self.dMid[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 1333) {
                self.dSide[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 5923) {
                self.dLeft[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 5925) {
                self.dRight[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 7574) {
                self.dpreR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 7574) {
                self.dpreL[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 7574) {
                self.dA[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 7308) {
                self.dB[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 7178) {
                self.dC[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 6908) {
                self.dD[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 6780) {
                self.dE[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 6522) {
                self.dF[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 5982) {
                self.dG[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 5564) {
                self.dH[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 5298) {
                self.dI[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 4904) {
                self.dJ[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 4760) {
                self.dK[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 4490) {
                self.dL[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 4392) {
                self.dM[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 4230) {
                self.dN[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 4154) {
                self.dO[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 3990) {
                self.dP[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 3660) {
                self.dQ[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 3408) {
                self.dR[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 3252) {
                self.dS[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 3000) {
                self.dT[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 2918) {
                self.dU[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 2750) {
                self.dV[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 2504) {
                self.dW[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 2424) {
                self.dX[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 2147) {
                self.dY[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 2089) {
                self.dZ[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        self.oneMid = 1;
        self.delayMid = 2346;
        self.maxdelayMid = 2346;
        self.oneSide = 1;
        self.delaySide = 1332;
        self.maxdelaySide = 1332;
        self.oneLeft = 1;
        self.delayLeft = 5922;
        self.maxdelayLeft = 5922;
        self.oneRight = 1;
        self.delayRight = 5924;
        self.maxdelayRight = 5924;
        self.onepre = 1;
        self.delaypre = 7573;
        self.maxdelaypre = 7573;
        self.oneA = 1;
        self.twoA = 2;
        self.treA = 3;
        self.delayA = 7573;
        self.maxdelayA = 7573;
        self.oneB = 1;
        self.twoB = 2;
        self.treB = 3;
        self.delayB = 7307;
        self.maxdelayB = 7307;
        self.oneC = 1;
        self.twoC = 2;
        self.treC = 3;
        self.delayC = 7177;
        self.maxdelayC = 7177;
        self.oneD = 1;
        self.twoD = 2;
        self.treD = 3;
        self.delayD = 6907;
        self.maxdelayD = 6907;
        self.oneE = 1;
        self.twoE = 2;
        self.treE = 3;
        self.delayE = 6779;
        self.maxdelayE = 6779;
        self.oneF = 1;
        self.twoF = 2;
        self.treF = 3;
        self.delayF = 6521;
        self.maxdelayF = 6521;
        self.oneG = 1;
        self.twoG = 2;
        self.treG = 3;
        self.delayG = 5981;
        self.maxdelayG = 5981;
        self.oneH = 1;
        self.twoH = 2;
        self.treH = 3;
        self.delayH = 5563;
        self.maxdelayH = 5563;
        self.oneI = 1;
        self.twoI = 2;
        self.treI = 3;
        self.delayI = 5297;
        self.maxdelayI = 5297;
        self.oneJ = 1;
        self.twoJ = 2;
        self.treJ = 3;
        self.delayJ = 4903;
        self.maxdelayJ = 4903;
        self.oneK = 1;
        self.twoK = 2;
        self.treK = 3;
        self.delayK = 4759;
        self.maxdelayK = 4759;
        self.oneL = 1;
        self.twoL = 2;
        self.treL = 3;
        self.delayL = 4489;
        self.maxdelayL = 4489;
        self.oneM = 1;
        self.twoM = 2;
        self.treM = 3;
        self.delayM = 4391;
        self.maxdelayM = 4391;
        self.oneN = 1;
        self.twoN = 2;
        self.treN = 3;
        self.delayN = 4229;
        self.maxdelayN = 4229;
        self.oneO = 1;
        self.twoO = 2;
        self.treO = 3;
        self.delayO = 4153;
        self.maxdelayO = 4153;
        self.oneP = 1;
        self.twoP = 2;
        self.treP = 3;
        self.delayP = 3989;
        self.maxdelayP = 3989;
        self.oneQ = 1;
        self.twoQ = 2;
        self.treQ = 3;
        self.delayQ = 3659;
        self.maxdelayQ = 3659;
        self.oneR = 1;
        self.twoR = 2;
        self.treR = 3;
        self.delayR = 3407;
        self.maxdelayR = 3407;
        self.oneS = 1;
        self.twoS = 2;
        self.treS = 3;
        self.delayS = 3251;
        self.maxdelayS = 3251;
        self.oneT = 1;
        self.twoT = 2;
        self.treT = 3;
        self.delayT = 2999;
        self.maxdelayT = 2999;
        self.oneU = 1;
        self.twoU = 2;
        self.treU = 3;
        self.delayU = 2917;
        self.maxdelayU = 2917;
        self.oneV = 1;
        self.twoV = 2;
        self.treV = 3;
        self.delayV = 2749;
        self.maxdelayV = 2749;
        self.oneW = 1;
        self.twoW = 2;
        self.treW = 3;
        self.delayW = 2503;
        self.maxdelayW = 2503;
        self.oneX = 1;
        self.twoX = 2;
        self.treX = 3;
        self.delayX = 2423;
        self.maxdelayX = 2423;
        self.oneY = 1;
        self.twoY = 2;
        self.treY = 3;
        self.delayY = 2146;
        self.maxdelayY = 2146;
        self.oneZ = 1;
        self.twoZ = 2;
        self.treZ = 3;
        self.delayZ = 2088;
        self.maxdelayZ = 2088;
        self.avgInputL = 0_f64;
        self.avgInputR = 0_f64;
        self.avgOutputL = 0_f64;
        self.avgOutputR = 0_f64;
        self.avg2InputL = 0_f64;
        self.avg2InputR = 0_f64;
        self.avg2OutputL = 0_f64;
        self.avg2OutputR = 0_f64;
        self.a2vgInputL = 0_f64;
        self.a2vgInputR = 0_f64;
        self.a2vgOutputL = 0_f64;
        self.a2vgOutputR = 0_f64;
        self.a2vg2InputL = 0_f64;
        self.a2vg2InputR = 0_f64;
        self.a2vg2OutputL = 0_f64;
        self.a2vg2OutputR = 0_f64;
        self.lowpassSampleAA = 0_f64;
        self.lowpassSampleAB = 0_f64;
        self.lowpassSampleBA = 0_f64;
        self.lowpassSampleBB = 0_f64;
        self.lowpassSampleCA = 0_f64;
        self.lowpassSampleCB = 0_f64;
        self.lowpassSampleDA = 0_f64;
        self.lowpassSampleDB = 0_f64;
        self.lowpassSampleE = 0_f64;
        self.lowpassSampleF = 0_f64;
        self.lowpassSampleG = 0_f64;
        self.rowpassSampleAA = 0_f64;
        self.rowpassSampleAB = 0_f64;
        self.rowpassSampleBA = 0_f64;
        self.rowpassSampleBB = 0_f64;
        self.rowpassSampleCA = 0_f64;
        self.rowpassSampleCB = 0_f64;
        self.rowpassSampleDA = 0_f64;
        self.rowpassSampleDB = 0_f64;
        self.rowpassSampleE = 0_f64;
        self.rowpassSampleF = 0_f64;
        self.rowpassSampleG = 0_f64;
        self.interpolA = 0_f64;
        self.interpolB = 0_f64;
        self.interpolC = 0_f64;
        self.interpolD = 0_f64;
        self.interpolE = 0_f64;
        self.interpolF = 0_f64;
        self.interpolG = 0_f64;
        self.interpolH = 0_f64;
        self.interpolI = 0_f64;
        self.interpolJ = 0_f64;
        self.interpolK = 0_f64;
        self.interpolL = 0_f64;
        self.interpolM = 0_f64;
        self.interpolN = 0_f64;
        self.interpolO = 0_f64;
        self.interpolP = 0_f64;
        self.interpolQ = 0_f64;
        self.interpolR = 0_f64;
        self.interpolS = 0_f64;
        self.interpolT = 0_f64;
        self.interpolU = 0_f64;
        self.interpolV = 0_f64;
        self.interpolW = 0_f64;
        self.interpolX = 0_f64;
        self.interpolY = 0_f64;
        self.interpolZ = 0_f64;
        self.pitchshiftA = (1_f64 / ((self.maxdelayA) as f64));
        self.pitchshiftB = (1_f64 / ((self.maxdelayB) as f64));
        self.pitchshiftC = (1_f64 / ((self.maxdelayC) as f64));
        self.pitchshiftD = (1_f64 / ((self.maxdelayD) as f64));
        self.pitchshiftE = (1_f64 / ((self.maxdelayE) as f64));
        self.pitchshiftF = (1_f64 / ((self.maxdelayF) as f64));
        self.pitchshiftG = (1_f64 / ((self.maxdelayG) as f64));
        self.pitchshiftH = (1_f64 / ((self.maxdelayH) as f64));
        self.pitchshiftI = (1_f64 / ((self.maxdelayI) as f64));
        self.pitchshiftJ = (1_f64 / ((self.maxdelayJ) as f64));
        self.pitchshiftK = (1_f64 / ((self.maxdelayK) as f64));
        self.pitchshiftL = (1_f64 / ((self.maxdelayL) as f64));
        self.pitchshiftM = (1_f64 / ((self.maxdelayM) as f64));
        self.pitchshiftN = (1_f64 / ((self.maxdelayN) as f64));
        self.pitchshiftO = (1_f64 / ((self.maxdelayO) as f64));
        self.pitchshiftP = (1_f64 / ((self.maxdelayP) as f64));
        self.pitchshiftQ = (1_f64 / ((self.maxdelayQ) as f64));
        self.pitchshiftR = (1_f64 / ((self.maxdelayR) as f64));
        self.pitchshiftS = (1_f64 / ((self.maxdelayS) as f64));
        self.pitchshiftT = (1_f64 / ((self.maxdelayT) as f64));
        self.pitchshiftU = (1_f64 / ((self.maxdelayU) as f64));
        self.pitchshiftV = (1_f64 / ((self.maxdelayV) as f64));
        self.pitchshiftW = (1_f64 / ((self.maxdelayW) as f64));
        self.pitchshiftX = (1_f64 / ((self.maxdelayX) as f64));
        self.pitchshiftY = (1_f64 / ((self.maxdelayY) as f64));
        self.pitchshiftZ = (1_f64 / ((self.maxdelayZ) as f64));
        self.nonlin = 0_f64;
        self.verboutL = 0_f64;
        self.verboutR = 0_f64;
        self.iirCCSampleL = 0_f64;
        self.iirCCSampleR = 0_f64;
        self.iirSampleL = 0_f64;
        self.iirSampleR = 0_f64;
        self.savedRoomsize = (-1_f64);
        self.countdown = (-1);
        self.flip = true;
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

impl AirWin for NonlinearSpace {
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
                    vst_strncpy(text, "Sample Rate");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Liveness");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Treble");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Bass");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Nonlinear");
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
                    'sw2: {
                        let __sw = ((((if isExternal { extVal } else { self.A }) as f64)
                            * 6.9989999999999997_f64) as i32);
                        match __sw {
                            0 => {
                                vst_strncpy(text, "16k");
                                break 'sw2;
                            }
                            1 => {
                                vst_strncpy(text, "32k");
                                break 'sw2;
                            }
                            2 => {
                                vst_strncpy(text, "44.1k");
                                break 'sw2;
                            }
                            3 => {
                                vst_strncpy(text, "48k");
                                break 'sw2;
                            }
                            4 => {
                                vst_strncpy(text, "64k");
                                break 'sw2;
                            }
                            5 => {
                                vst_strncpy(text, "88.2k");
                                break 'sw2;
                            }
                            6 => {
                                vst_strncpy(text, "96k");
                                break 'sw2;
                            }
                            _ => {
                                break 'sw2;
                            }
                        }
                    }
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
                        ((((((if isExternal { extVal } else { self.E }) as f64) * 2_f64) - 1_f64)
                            * 100_f64) as f32),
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
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    vst_strncpy(text, "");
                    break 'sw1;
                }
                1 | 2 | 3 | 4 | 5 => {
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
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut mid: f64 = 0.0;
        let mut side: f64 = 0.0;
        let mut overallscale: f64 = 1_f64;
        let mut samplerate: i32 =
            ((((self.A) as f64) * 6.9989999999999997_f64) as i32).wrapping_add(1);
        'sw1: {
            let __sw = samplerate;
            match __sw {
                1 => {
                    overallscale *= (16_f64 / 44.100000000000001_f64);
                    break 'sw1;
                }
                2 => {
                    overallscale *= (32_f64 / 44.100000000000001_f64);
                    break 'sw1;
                }
                3 => {
                    overallscale *= 1_f64;
                    break 'sw1;
                }
                4 => {
                    overallscale *= (48_f64 / 44.100000000000001_f64);
                    break 'sw1;
                }
                5 => {
                    overallscale *= (64_f64 / 44.100000000000001_f64);
                    break 'sw1;
                }
                6 => {
                    overallscale *= 2_f64;
                    break 'sw1;
                }
                7 => {
                    overallscale *= (96_f64 / 44.100000000000001_f64);
                    break 'sw1;
                }
                _ => {}
            }
        }
        self.nonlin *= 0.001_f64;
        let mut basefeedback: f64 = (0.45000000000000001_f64
            + (self.nonlin * pow(((((self.E) as f64) * 2_f64) - 1_f64), ((3) as f64))));
        self.nonlin = 0_f64;
        let mut tankfeedback: f64 =
            (basefeedback + (pow(((self.B) as f64), ((2) as f64)) * 0.050000000000000003_f64));
        if (tankfeedback > 0.5_f64) {
            tankfeedback = 0.5_f64;
        }
        if (tankfeedback < 0.40000000000000002_f64) {
            tankfeedback = 0.40000000000000002_f64;
        }
        let mut iirAmountC: f64 = (1_f64 - pow((1_f64 - ((self.C) as f64)), ((2) as f64)));
        iirAmountC += (iirAmountC / overallscale);
        iirAmountC /= 2_f64;
        if (iirAmountC > 1.1000000000000001_f64) {
            iirAmountC = 1.1000000000000001_f64;
        }
        let mut iirAmount: f64 = ((((1_f64 - pow(((self.D) as f64), ((2) as f64)))
            * 0.089999999999999996_f64)
            / overallscale)
            + 0.001_f64);
        if (iirAmount > 1_f64) {
            iirAmount = 1_f64;
        }
        if (iirAmount < 0.001_f64) {
            iirAmount = 0.001_f64;
        }
        let mut wetness: f64 = ((self.F) as f64);
        let mut dryness: f64 = (1_f64 - wetness);
        let mut roomsize: f64 = (overallscale * 0.20300000000000001_f64);
        let mut lean: f64 = 0.125_f64;
        let mut invlean: f64 = (1_f64 - lean);
        let mut pspeed: f64 = 0.14499999999999999_f64;
        let mut outcouple: f64 = (0.5_f64 - tankfeedback);
        let mut constallpass: f64 = 0.6180339887498949_f64;
        let mut temp: f64 = 0.0;
        let mut allpasstemp: i32 = 0;
        let mut predelay: f64 = (0.222_f64 * overallscale);
        self.delayA = ((((self.maxdelayA) as f64) * roomsize) as i32);
        self.delayB = ((((self.maxdelayB) as f64) * roomsize) as i32);
        self.delayC = ((((self.maxdelayC) as f64) * roomsize) as i32);
        self.delayD = ((((self.maxdelayD) as f64) * roomsize) as i32);
        self.delayE = ((((self.maxdelayE) as f64) * roomsize) as i32);
        self.delayF = ((((self.maxdelayF) as f64) * roomsize) as i32);
        self.delayG = ((((self.maxdelayG) as f64) * roomsize) as i32);
        self.delayH = ((((self.maxdelayH) as f64) * roomsize) as i32);
        self.delayI = ((((self.maxdelayI) as f64) * roomsize) as i32);
        self.delayJ = ((((self.maxdelayJ) as f64) * roomsize) as i32);
        self.delayK = ((((self.maxdelayK) as f64) * roomsize) as i32);
        self.delayL = ((((self.maxdelayL) as f64) * roomsize) as i32);
        self.delayM = ((((self.maxdelayM) as f64) * roomsize) as i32);
        self.delayN = ((((self.maxdelayN) as f64) * roomsize) as i32);
        self.delayO = ((((self.maxdelayO) as f64) * roomsize) as i32);
        self.delayP = ((((self.maxdelayP) as f64) * roomsize) as i32);
        self.delayQ = ((((self.maxdelayQ) as f64) * roomsize) as i32);
        self.delayR = ((((self.maxdelayR) as f64) * roomsize) as i32);
        self.delayS = ((((self.maxdelayS) as f64) * roomsize) as i32);
        self.delayT = ((((self.maxdelayT) as f64) * roomsize) as i32);
        self.delayU = ((((self.maxdelayU) as f64) * roomsize) as i32);
        self.delayV = ((((self.maxdelayV) as f64) * roomsize) as i32);
        self.delayW = ((((self.maxdelayW) as f64) * roomsize) as i32);
        self.delayX = ((((self.maxdelayX) as f64) * roomsize) as i32);
        self.delayY = ((((self.maxdelayY) as f64) * roomsize) as i32);
        self.delayZ = ((((self.maxdelayZ) as f64) * roomsize) as i32);
        self.delayMid = ((((self.maxdelayMid) as f64) * roomsize) as i32);
        self.delaySide = ((((self.maxdelaySide) as f64) * roomsize) as i32);
        self.delayLeft = ((((self.maxdelayLeft) as f64) * roomsize) as i32);
        self.delayRight = ((((self.maxdelayRight) as f64) * roomsize) as i32);
        self.delaypre = ((((self.maxdelaypre) as f64) * predelay) as i32);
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
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            self.dpreL[(self.onepre) as usize] = inputSampleL;
            self.dpreR[(self.onepre) as usize] = inputSampleR;
            self.onepre = self.onepre.wrapping_sub(1);
            if ((self.onepre < 0) || (self.onepre > self.delaypre)) {
                self.onepre = self.delaypre;
            }
            inputSampleL = (self.dpreL[(self.onepre) as usize]);
            inputSampleR = (self.dpreR[(self.onepre) as usize]);
            self.interpolA += (self.pitchshiftA * pspeed);
            self.interpolB += (self.pitchshiftB * pspeed);
            self.interpolC += (self.pitchshiftC * pspeed);
            self.interpolD += (self.pitchshiftD * pspeed);
            self.interpolE += (self.pitchshiftE * pspeed);
            self.interpolF += (self.pitchshiftF * pspeed);
            self.interpolG += (self.pitchshiftG * pspeed);
            self.interpolH += (self.pitchshiftH * pspeed);
            self.interpolI += (self.pitchshiftI * pspeed);
            self.interpolJ += (self.pitchshiftJ * pspeed);
            self.interpolK += (self.pitchshiftK * pspeed);
            self.interpolL += (self.pitchshiftL * pspeed);
            self.interpolM += (self.pitchshiftM * pspeed);
            self.interpolN += (self.pitchshiftN * pspeed);
            self.interpolO += (self.pitchshiftO * pspeed);
            self.interpolP += (self.pitchshiftP * pspeed);
            self.interpolQ += (self.pitchshiftQ * pspeed);
            self.interpolR += (self.pitchshiftR * pspeed);
            self.interpolS += (self.pitchshiftS * pspeed);
            self.interpolT += (self.pitchshiftT * pspeed);
            self.interpolU += (self.pitchshiftU * pspeed);
            self.interpolV += (self.pitchshiftV * pspeed);
            self.interpolW += (self.pitchshiftW * pspeed);
            self.interpolX += (self.pitchshiftX * pspeed);
            self.interpolY += (self.pitchshiftY * pspeed);
            self.interpolZ += (self.pitchshiftZ * pspeed);
            if (self.interpolA > 1_f64) {
                self.pitchshiftA = (-fabs(self.pitchshiftA));
                self.interpolA += (self.pitchshiftA * pspeed);
            }
            if (self.interpolB > 1_f64) {
                self.pitchshiftB = (-fabs(self.pitchshiftB));
                self.interpolB += (self.pitchshiftB * pspeed);
            }
            if (self.interpolC > 1_f64) {
                self.pitchshiftC = (-fabs(self.pitchshiftC));
                self.interpolC += (self.pitchshiftC * pspeed);
            }
            if (self.interpolD > 1_f64) {
                self.pitchshiftD = (-fabs(self.pitchshiftD));
                self.interpolD += (self.pitchshiftD * pspeed);
            }
            if (self.interpolE > 1_f64) {
                self.pitchshiftE = (-fabs(self.pitchshiftE));
                self.interpolE += (self.pitchshiftE * pspeed);
            }
            if (self.interpolF > 1_f64) {
                self.pitchshiftF = (-fabs(self.pitchshiftF));
                self.interpolF += (self.pitchshiftF * pspeed);
            }
            if (self.interpolG > 1_f64) {
                self.pitchshiftG = (-fabs(self.pitchshiftG));
                self.interpolG += (self.pitchshiftG * pspeed);
            }
            if (self.interpolH > 1_f64) {
                self.pitchshiftH = (-fabs(self.pitchshiftH));
                self.interpolH += (self.pitchshiftH * pspeed);
            }
            if (self.interpolI > 1_f64) {
                self.pitchshiftI = (-fabs(self.pitchshiftI));
                self.interpolI += (self.pitchshiftI * pspeed);
            }
            if (self.interpolJ > 1_f64) {
                self.pitchshiftJ = (-fabs(self.pitchshiftJ));
                self.interpolJ += (self.pitchshiftJ * pspeed);
            }
            if (self.interpolK > 1_f64) {
                self.pitchshiftK = (-fabs(self.pitchshiftK));
                self.interpolK += (self.pitchshiftK * pspeed);
            }
            if (self.interpolL > 1_f64) {
                self.pitchshiftL = (-fabs(self.pitchshiftL));
                self.interpolL += (self.pitchshiftL * pspeed);
            }
            if (self.interpolM > 1_f64) {
                self.pitchshiftM = (-fabs(self.pitchshiftM));
                self.interpolM += (self.pitchshiftM * pspeed);
            }
            if (self.interpolN > 1_f64) {
                self.pitchshiftN = (-fabs(self.pitchshiftN));
                self.interpolN += (self.pitchshiftN * pspeed);
            }
            if (self.interpolO > 1_f64) {
                self.pitchshiftO = (-fabs(self.pitchshiftO));
                self.interpolO += (self.pitchshiftO * pspeed);
            }
            if (self.interpolP > 1_f64) {
                self.pitchshiftP = (-fabs(self.pitchshiftP));
                self.interpolP += (self.pitchshiftP * pspeed);
            }
            if (self.interpolQ > 1_f64) {
                self.pitchshiftQ = (-fabs(self.pitchshiftQ));
                self.interpolQ += (self.pitchshiftQ * pspeed);
            }
            if (self.interpolR > 1_f64) {
                self.pitchshiftR = (-fabs(self.pitchshiftR));
                self.interpolR += (self.pitchshiftR * pspeed);
            }
            if (self.interpolS > 1_f64) {
                self.pitchshiftS = (-fabs(self.pitchshiftS));
                self.interpolS += (self.pitchshiftS * pspeed);
            }
            if (self.interpolT > 1_f64) {
                self.pitchshiftT = (-fabs(self.pitchshiftT));
                self.interpolT += (self.pitchshiftT * pspeed);
            }
            if (self.interpolU > 1_f64) {
                self.pitchshiftU = (-fabs(self.pitchshiftU));
                self.interpolU += (self.pitchshiftU * pspeed);
            }
            if (self.interpolV > 1_f64) {
                self.pitchshiftV = (-fabs(self.pitchshiftV));
                self.interpolV += (self.pitchshiftV * pspeed);
            }
            if (self.interpolW > 1_f64) {
                self.pitchshiftW = (-fabs(self.pitchshiftW));
                self.interpolW += (self.pitchshiftW * pspeed);
            }
            if (self.interpolX > 1_f64) {
                self.pitchshiftX = (-fabs(self.pitchshiftX));
                self.interpolX += (self.pitchshiftX * pspeed);
            }
            if (self.interpolY > 1_f64) {
                self.pitchshiftY = (-fabs(self.pitchshiftY));
                self.interpolY += (self.pitchshiftY * pspeed);
            }
            if (self.interpolZ > 1_f64) {
                self.pitchshiftZ = (-fabs(self.pitchshiftZ));
                self.interpolZ += (self.pitchshiftZ * pspeed);
            }
            if (self.interpolA < 0_f64) {
                self.pitchshiftA = fabs(self.pitchshiftA);
                self.interpolA += (self.pitchshiftA * pspeed);
            }
            if (self.interpolB < 0_f64) {
                self.pitchshiftB = fabs(self.pitchshiftB);
                self.interpolB += (self.pitchshiftB * pspeed);
            }
            if (self.interpolC < 0_f64) {
                self.pitchshiftC = fabs(self.pitchshiftC);
                self.interpolC += (self.pitchshiftC * pspeed);
            }
            if (self.interpolD < 0_f64) {
                self.pitchshiftD = fabs(self.pitchshiftD);
                self.interpolD += (self.pitchshiftD * pspeed);
            }
            if (self.interpolE < 0_f64) {
                self.pitchshiftE = fabs(self.pitchshiftE);
                self.interpolE += (self.pitchshiftE * pspeed);
            }
            if (self.interpolF < 0_f64) {
                self.pitchshiftF = fabs(self.pitchshiftF);
                self.interpolF += (self.pitchshiftF * pspeed);
            }
            if (self.interpolG < 0_f64) {
                self.pitchshiftG = fabs(self.pitchshiftG);
                self.interpolG += (self.pitchshiftG * pspeed);
            }
            if (self.interpolH < 0_f64) {
                self.pitchshiftH = fabs(self.pitchshiftH);
                self.interpolH += (self.pitchshiftH * pspeed);
            }
            if (self.interpolI < 0_f64) {
                self.pitchshiftI = fabs(self.pitchshiftI);
                self.interpolI += (self.pitchshiftI * pspeed);
            }
            if (self.interpolJ < 0_f64) {
                self.pitchshiftJ = fabs(self.pitchshiftJ);
                self.interpolJ += (self.pitchshiftJ * pspeed);
            }
            if (self.interpolK < 0_f64) {
                self.pitchshiftK = fabs(self.pitchshiftK);
                self.interpolK += (self.pitchshiftK * pspeed);
            }
            if (self.interpolL < 0_f64) {
                self.pitchshiftL = fabs(self.pitchshiftL);
                self.interpolL += (self.pitchshiftL * pspeed);
            }
            if (self.interpolM < 0_f64) {
                self.pitchshiftM = fabs(self.pitchshiftM);
                self.interpolM += (self.pitchshiftM * pspeed);
            }
            if (self.interpolN < 0_f64) {
                self.pitchshiftN = fabs(self.pitchshiftN);
                self.interpolN += (self.pitchshiftN * pspeed);
            }
            if (self.interpolO < 0_f64) {
                self.pitchshiftO = fabs(self.pitchshiftO);
                self.interpolO += (self.pitchshiftO * pspeed);
            }
            if (self.interpolP < 0_f64) {
                self.pitchshiftP = fabs(self.pitchshiftP);
                self.interpolP += (self.pitchshiftP * pspeed);
            }
            if (self.interpolQ < 0_f64) {
                self.pitchshiftQ = fabs(self.pitchshiftQ);
                self.interpolQ += (self.pitchshiftQ * pspeed);
            }
            if (self.interpolR < 0_f64) {
                self.pitchshiftR = fabs(self.pitchshiftR);
                self.interpolR += (self.pitchshiftR * pspeed);
            }
            if (self.interpolS < 0_f64) {
                self.pitchshiftS = fabs(self.pitchshiftS);
                self.interpolS += (self.pitchshiftS * pspeed);
            }
            if (self.interpolT < 0_f64) {
                self.pitchshiftT = fabs(self.pitchshiftT);
                self.interpolT += (self.pitchshiftT * pspeed);
            }
            if (self.interpolU < 0_f64) {
                self.pitchshiftU = fabs(self.pitchshiftU);
                self.interpolU += (self.pitchshiftU * pspeed);
            }
            if (self.interpolV < 0_f64) {
                self.pitchshiftV = fabs(self.pitchshiftV);
                self.interpolV += (self.pitchshiftV * pspeed);
            }
            if (self.interpolW < 0_f64) {
                self.pitchshiftW = fabs(self.pitchshiftW);
                self.interpolW += (self.pitchshiftW * pspeed);
            }
            if (self.interpolX < 0_f64) {
                self.pitchshiftX = fabs(self.pitchshiftX);
                self.interpolX += (self.pitchshiftX * pspeed);
            }
            if (self.interpolY < 0_f64) {
                self.pitchshiftY = fabs(self.pitchshiftY);
                self.interpolY += (self.pitchshiftY * pspeed);
            }
            if (self.interpolZ < 0_f64) {
                self.pitchshiftZ = fabs(self.pitchshiftZ);
                self.interpolZ += (self.pitchshiftZ * pspeed);
            }
            if (self.verboutR > 1_f64) {
                self.verboutR = 1_f64;
            }
            if (self.verboutR < (-1_f64)) {
                self.verboutR = (-1_f64);
            }
            if (self.verboutL > 1_f64) {
                self.verboutL = 1_f64;
            }
            if (self.verboutL < (-1_f64)) {
                self.verboutL = (-1_f64);
            }
            inputSampleL += self.verboutR;
            inputSampleR += self.verboutL;
            self.verboutL = 0_f64;
            self.verboutR = 0_f64;
            mid = (inputSampleL + inputSampleR);
            side = (inputSampleL - inputSampleR);
            allpasstemp = (self.oneMid).wrapping_sub(1);
            if ((allpasstemp < 0) || (allpasstemp > self.delayMid)) {
                allpasstemp = self.delayMid;
            }
            mid -= (self.dMid[(allpasstemp) as usize] * constallpass);
            self.dMid[(self.oneMid) as usize] = mid;
            mid *= constallpass;
            self.oneMid = self.oneMid.wrapping_sub(1);
            if ((self.oneMid < 0) || (self.oneMid > self.delayMid)) {
                self.oneMid = self.delayMid;
            }
            mid += (self.dMid[(self.oneMid) as usize]);
            self.nonlin += fabs(self.dMid[(self.oneMid) as usize]);
            allpasstemp = (self.oneSide).wrapping_sub(1);
            if ((allpasstemp < 0) || (allpasstemp > self.delaySide)) {
                allpasstemp = self.delaySide;
            }
            side -= (self.dSide[(allpasstemp) as usize] * constallpass);
            self.dSide[(self.oneSide) as usize] = side;
            side *= constallpass;
            self.oneSide = self.oneSide.wrapping_sub(1);
            if ((self.oneSide < 0) || (self.oneSide > self.delaySide)) {
                self.oneSide = self.delaySide;
            }
            side += (self.dSide[(self.oneSide) as usize]);
            self.nonlin += fabs(self.dSide[(self.oneSide) as usize]);
            allpasstemp = (self.oneLeft).wrapping_sub(1);
            if ((allpasstemp < 0) || (allpasstemp > self.delayLeft)) {
                allpasstemp = self.delayLeft;
            }
            inputSampleL -= (self.dLeft[(allpasstemp) as usize] * constallpass);
            self.dLeft[(self.oneLeft) as usize] = self.verboutL;
            inputSampleL *= constallpass;
            self.oneLeft = self.oneLeft.wrapping_sub(1);
            if ((self.oneLeft < 0) || (self.oneLeft > self.delayLeft)) {
                self.oneLeft = self.delayLeft;
            }
            inputSampleL += (self.dLeft[(self.oneLeft) as usize]);
            self.nonlin += fabs(self.dLeft[(self.oneLeft) as usize]);
            allpasstemp = (self.oneRight).wrapping_sub(1);
            if ((allpasstemp < 0) || (allpasstemp > self.delayRight)) {
                allpasstemp = self.delayRight;
            }
            inputSampleR -= (self.dRight[(allpasstemp) as usize] * constallpass);
            self.dRight[(self.oneRight) as usize] = self.verboutR;
            inputSampleR *= constallpass;
            self.oneRight = self.oneRight.wrapping_sub(1);
            if ((self.oneRight < 0) || (self.oneRight > self.delayRight)) {
                self.oneRight = self.delayRight;
            }
            inputSampleR += (self.dRight[(self.oneRight) as usize]);
            self.nonlin += fabs(self.dRight[(self.oneRight) as usize]);
            inputSampleL += ((mid + side) / 2_f64);
            inputSampleR += ((mid - side) / 2_f64);
            temp = (self.dA[(self.oneA) as usize] * self.interpolA);
            temp += (self.dA[(self.treA) as usize] * (1_f64 - self.interpolA));
            temp += (self.dA[(self.twoA) as usize]);
            self.dA[(self.treA) as usize] = (temp * tankfeedback);
            self.dA[(self.treA) as usize] += inputSampleL;
            self.oneA = self.oneA.wrapping_sub(1);
            if ((self.oneA < 0) || (self.oneA > self.delayA)) {
                self.oneA = self.delayA;
            }
            self.twoA = self.twoA.wrapping_sub(1);
            if ((self.twoA < 0) || (self.twoA > self.delayA)) {
                self.twoA = self.delayA;
            }
            self.treA = self.treA.wrapping_sub(1);
            if ((self.treA < 0) || (self.treA > self.delayA)) {
                self.treA = self.delayA;
            }
            temp = (self.dA[(self.oneA) as usize] * self.interpolA);
            temp += (self.dA[(self.treA) as usize] * (1_f64 - self.interpolA));
            temp *= (invlean + (lean * fabs(self.dA[(self.twoA) as usize])));
            self.verboutL += temp;
            temp = (self.dC[(self.oneC) as usize] * self.interpolC);
            temp += (self.dC[(self.treC) as usize] * (1_f64 - self.interpolC));
            temp += (self.dC[(self.twoC) as usize]);
            self.dC[(self.treC) as usize] = (temp * tankfeedback);
            self.dC[(self.treC) as usize] += inputSampleL;
            self.oneC = self.oneC.wrapping_sub(1);
            if ((self.oneC < 0) || (self.oneC > self.delayC)) {
                self.oneC = self.delayC;
            }
            self.twoC = self.twoC.wrapping_sub(1);
            if ((self.twoC < 0) || (self.twoC > self.delayC)) {
                self.twoC = self.delayC;
            }
            self.treC = self.treC.wrapping_sub(1);
            if ((self.treC < 0) || (self.treC > self.delayC)) {
                self.treC = self.delayC;
            }
            temp = (self.dC[(self.oneC) as usize] * self.interpolC);
            temp += (self.dC[(self.treC) as usize] * (1_f64 - self.interpolC));
            temp *= (invlean + (lean * fabs(self.dC[(self.twoC) as usize])));
            self.verboutL += temp;
            temp = (self.dE[(self.oneE) as usize] * self.interpolE);
            temp += (self.dE[(self.treE) as usize] * (1_f64 - self.interpolE));
            temp += (self.dE[(self.twoE) as usize]);
            self.dE[(self.treE) as usize] = (temp * tankfeedback);
            self.dE[(self.treE) as usize] += inputSampleL;
            self.oneE = self.oneE.wrapping_sub(1);
            if ((self.oneE < 0) || (self.oneE > self.delayE)) {
                self.oneE = self.delayE;
            }
            self.twoE = self.twoE.wrapping_sub(1);
            if ((self.twoE < 0) || (self.twoE > self.delayE)) {
                self.twoE = self.delayE;
            }
            self.treE = self.treE.wrapping_sub(1);
            if ((self.treE < 0) || (self.treE > self.delayE)) {
                self.treE = self.delayE;
            }
            temp = (self.dE[(self.oneE) as usize] * self.interpolE);
            temp += (self.dE[(self.treE) as usize] * (1_f64 - self.interpolE));
            temp *= (invlean + (lean * fabs(self.dE[(self.twoE) as usize])));
            self.verboutL += temp;
            temp = (self.dG[(self.oneG) as usize] * self.interpolG);
            temp += (self.dG[(self.treG) as usize] * (1_f64 - self.interpolG));
            temp += (self.dG[(self.twoG) as usize]);
            self.dG[(self.treG) as usize] = (temp * tankfeedback);
            self.dG[(self.treG) as usize] += inputSampleL;
            self.oneG = self.oneG.wrapping_sub(1);
            if ((self.oneG < 0) || (self.oneG > self.delayG)) {
                self.oneG = self.delayG;
            }
            self.twoG = self.twoG.wrapping_sub(1);
            if ((self.twoG < 0) || (self.twoG > self.delayG)) {
                self.twoG = self.delayG;
            }
            self.treG = self.treG.wrapping_sub(1);
            if ((self.treG < 0) || (self.treG > self.delayG)) {
                self.treG = self.delayG;
            }
            temp = (self.dG[(self.oneG) as usize] * self.interpolG);
            temp += (self.dG[(self.treG) as usize] * (1_f64 - self.interpolG));
            temp *= (invlean + (lean * fabs(self.dG[(self.twoG) as usize])));
            self.verboutL += temp;
            temp = (self.dI[(self.oneI) as usize] * self.interpolI);
            temp += (self.dI[(self.treI) as usize] * (1_f64 - self.interpolI));
            temp += (self.dI[(self.twoI) as usize]);
            self.dI[(self.treI) as usize] = (temp * tankfeedback);
            self.dI[(self.treI) as usize] += inputSampleL;
            self.oneI = self.oneI.wrapping_sub(1);
            if ((self.oneI < 0) || (self.oneI > self.delayI)) {
                self.oneI = self.delayI;
            }
            self.twoI = self.twoI.wrapping_sub(1);
            if ((self.twoI < 0) || (self.twoI > self.delayI)) {
                self.twoI = self.delayI;
            }
            self.treI = self.treI.wrapping_sub(1);
            if ((self.treI < 0) || (self.treI > self.delayI)) {
                self.treI = self.delayI;
            }
            temp = (self.dI[(self.oneI) as usize] * self.interpolI);
            temp += (self.dI[(self.treI) as usize] * (1_f64 - self.interpolI));
            temp *= (invlean + (lean * fabs(self.dI[(self.twoI) as usize])));
            self.verboutL += temp;
            temp = (self.dK[(self.oneK) as usize] * self.interpolK);
            temp += (self.dK[(self.treK) as usize] * (1_f64 - self.interpolK));
            temp += (self.dK[(self.twoK) as usize]);
            self.dK[(self.treK) as usize] = (temp * tankfeedback);
            self.dK[(self.treK) as usize] += inputSampleL;
            self.oneK = self.oneK.wrapping_sub(1);
            if ((self.oneK < 0) || (self.oneK > self.delayK)) {
                self.oneK = self.delayK;
            }
            self.twoK = self.twoK.wrapping_sub(1);
            if ((self.twoK < 0) || (self.twoK > self.delayK)) {
                self.twoK = self.delayK;
            }
            self.treK = self.treK.wrapping_sub(1);
            if ((self.treK < 0) || (self.treK > self.delayK)) {
                self.treK = self.delayK;
            }
            temp = (self.dK[(self.oneK) as usize] * self.interpolK);
            temp += (self.dK[(self.treK) as usize] * (1_f64 - self.interpolK));
            temp *= (invlean + (lean * fabs(self.dK[(self.twoK) as usize])));
            self.verboutL += temp;
            temp = (self.dM[(self.oneM) as usize] * self.interpolM);
            temp += (self.dM[(self.treM) as usize] * (1_f64 - self.interpolM));
            temp += (self.dM[(self.twoM) as usize]);
            self.dM[(self.treM) as usize] = (temp * tankfeedback);
            self.dM[(self.treM) as usize] += inputSampleL;
            self.oneM = self.oneM.wrapping_sub(1);
            if ((self.oneM < 0) || (self.oneM > self.delayM)) {
                self.oneM = self.delayM;
            }
            self.twoM = self.twoM.wrapping_sub(1);
            if ((self.twoM < 0) || (self.twoM > self.delayM)) {
                self.twoM = self.delayM;
            }
            self.treM = self.treM.wrapping_sub(1);
            if ((self.treM < 0) || (self.treM > self.delayM)) {
                self.treM = self.delayM;
            }
            temp = (self.dM[(self.oneM) as usize] * self.interpolM);
            temp += (self.dM[(self.treM) as usize] * (1_f64 - self.interpolM));
            temp *= (invlean + (lean * fabs(self.dM[(self.twoM) as usize])));
            self.verboutL += temp;
            temp = (self.dO[(self.oneO) as usize] * self.interpolO);
            temp += (self.dO[(self.treO) as usize] * (1_f64 - self.interpolO));
            temp += (self.dO[(self.twoO) as usize]);
            self.dO[(self.treO) as usize] = (temp * tankfeedback);
            self.dO[(self.treO) as usize] += inputSampleL;
            self.oneO = self.oneO.wrapping_sub(1);
            if ((self.oneO < 0) || (self.oneO > self.delayO)) {
                self.oneO = self.delayO;
            }
            self.twoO = self.twoO.wrapping_sub(1);
            if ((self.twoO < 0) || (self.twoO > self.delayO)) {
                self.twoO = self.delayO;
            }
            self.treO = self.treO.wrapping_sub(1);
            if ((self.treO < 0) || (self.treO > self.delayO)) {
                self.treO = self.delayO;
            }
            temp = (self.dO[(self.oneO) as usize] * self.interpolO);
            temp += (self.dO[(self.treO) as usize] * (1_f64 - self.interpolO));
            temp *= (invlean + (lean * fabs(self.dO[(self.twoO) as usize])));
            self.verboutL += temp;
            temp = (self.dQ[(self.oneQ) as usize] * self.interpolQ);
            temp += (self.dQ[(self.treQ) as usize] * (1_f64 - self.interpolQ));
            temp += (self.dQ[(self.twoQ) as usize]);
            self.dQ[(self.treQ) as usize] = (temp * tankfeedback);
            self.dQ[(self.treQ) as usize] += inputSampleL;
            self.oneQ = self.oneQ.wrapping_sub(1);
            if ((self.oneQ < 0) || (self.oneQ > self.delayQ)) {
                self.oneQ = self.delayQ;
            }
            self.twoQ = self.twoQ.wrapping_sub(1);
            if ((self.twoQ < 0) || (self.twoQ > self.delayQ)) {
                self.twoQ = self.delayQ;
            }
            self.treQ = self.treQ.wrapping_sub(1);
            if ((self.treQ < 0) || (self.treQ > self.delayQ)) {
                self.treQ = self.delayQ;
            }
            temp = (self.dQ[(self.oneQ) as usize] * self.interpolQ);
            temp += (self.dQ[(self.treQ) as usize] * (1_f64 - self.interpolQ));
            temp *= (invlean + (lean * fabs(self.dQ[(self.twoQ) as usize])));
            self.verboutL += temp;
            temp = (self.dS[(self.oneS) as usize] * self.interpolS);
            temp += (self.dS[(self.treS) as usize] * (1_f64 - self.interpolS));
            temp += (self.dS[(self.twoS) as usize]);
            self.dS[(self.treS) as usize] = (temp * tankfeedback);
            self.dS[(self.treS) as usize] += inputSampleL;
            self.oneS = self.oneS.wrapping_sub(1);
            if ((self.oneS < 0) || (self.oneS > self.delayS)) {
                self.oneS = self.delayS;
            }
            self.twoS = self.twoS.wrapping_sub(1);
            if ((self.twoS < 0) || (self.twoS > self.delayS)) {
                self.twoS = self.delayS;
            }
            self.treS = self.treS.wrapping_sub(1);
            if ((self.treS < 0) || (self.treS > self.delayS)) {
                self.treS = self.delayS;
            }
            temp = (self.dS[(self.oneS) as usize] * self.interpolS);
            temp += (self.dS[(self.treS) as usize] * (1_f64 - self.interpolS));
            temp *= (invlean + (lean * fabs(self.dS[(self.twoS) as usize])));
            self.verboutL += temp;
            temp = (self.dU[(self.oneU) as usize] * self.interpolU);
            temp += (self.dU[(self.treU) as usize] * (1_f64 - self.interpolU));
            temp += (self.dU[(self.twoU) as usize]);
            self.dU[(self.treU) as usize] = (temp * tankfeedback);
            self.dU[(self.treU) as usize] += inputSampleL;
            self.oneU = self.oneU.wrapping_sub(1);
            if ((self.oneU < 0) || (self.oneU > self.delayU)) {
                self.oneU = self.delayU;
            }
            self.twoU = self.twoU.wrapping_sub(1);
            if ((self.twoU < 0) || (self.twoU > self.delayU)) {
                self.twoU = self.delayU;
            }
            self.treU = self.treU.wrapping_sub(1);
            if ((self.treU < 0) || (self.treU > self.delayU)) {
                self.treU = self.delayU;
            }
            temp = (self.dU[(self.oneU) as usize] * self.interpolU);
            temp += (self.dU[(self.treU) as usize] * (1_f64 - self.interpolU));
            temp *= (invlean + (lean * fabs(self.dU[(self.twoU) as usize])));
            self.verboutL += temp;
            temp = (self.dW[(self.oneW) as usize] * self.interpolW);
            temp += (self.dW[(self.treW) as usize] * (1_f64 - self.interpolW));
            temp += (self.dW[(self.twoW) as usize]);
            self.dW[(self.treW) as usize] = (temp * tankfeedback);
            self.dW[(self.treW) as usize] += inputSampleL;
            self.oneW = self.oneW.wrapping_sub(1);
            if ((self.oneW < 0) || (self.oneW > self.delayW)) {
                self.oneW = self.delayW;
            }
            self.twoW = self.twoW.wrapping_sub(1);
            if ((self.twoW < 0) || (self.twoW > self.delayW)) {
                self.twoW = self.delayW;
            }
            self.treW = self.treW.wrapping_sub(1);
            if ((self.treW < 0) || (self.treW > self.delayW)) {
                self.treW = self.delayW;
            }
            temp = (self.dW[(self.oneW) as usize] * self.interpolW);
            temp += (self.dW[(self.treW) as usize] * (1_f64 - self.interpolW));
            temp *= (invlean + (lean * fabs(self.dW[(self.twoW) as usize])));
            self.verboutL += temp;
            temp = (self.dY[(self.oneY) as usize] * self.interpolY);
            temp += (self.dY[(self.treY) as usize] * (1_f64 - self.interpolY));
            temp += (self.dY[(self.twoY) as usize]);
            self.dY[(self.treY) as usize] = (temp * tankfeedback);
            self.dY[(self.treY) as usize] += inputSampleL;
            self.oneY = self.oneY.wrapping_sub(1);
            if ((self.oneY < 0) || (self.oneY > self.delayY)) {
                self.oneY = self.delayY;
            }
            self.twoY = self.twoY.wrapping_sub(1);
            if ((self.twoY < 0) || (self.twoY > self.delayY)) {
                self.twoY = self.delayY;
            }
            self.treY = self.treY.wrapping_sub(1);
            if ((self.treY < 0) || (self.treY > self.delayY)) {
                self.treY = self.delayY;
            }
            temp = (self.dY[(self.oneY) as usize] * self.interpolY);
            temp += (self.dY[(self.treY) as usize] * (1_f64 - self.interpolY));
            temp *= (invlean + (lean * fabs(self.dY[(self.twoY) as usize])));
            self.verboutL += temp;
            temp = (self.dB[(self.oneB) as usize] * self.interpolB);
            temp += (self.dB[(self.treB) as usize] * (1_f64 - self.interpolB));
            temp += (self.dB[(self.twoB) as usize]);
            self.dB[(self.treB) as usize] = (temp * tankfeedback);
            self.dB[(self.treB) as usize] += inputSampleR;
            self.oneB = self.oneB.wrapping_sub(1);
            if ((self.oneB < 0) || (self.oneB > self.delayB)) {
                self.oneB = self.delayB;
            }
            self.twoB = self.twoB.wrapping_sub(1);
            if ((self.twoB < 0) || (self.twoB > self.delayB)) {
                self.twoB = self.delayB;
            }
            self.treB = self.treB.wrapping_sub(1);
            if ((self.treB < 0) || (self.treB > self.delayB)) {
                self.treB = self.delayB;
            }
            temp = (self.dB[(self.oneB) as usize] * self.interpolB);
            temp += (self.dB[(self.treB) as usize] * (1_f64 - self.interpolB));
            temp *= (invlean + (lean * fabs(self.dB[(self.twoB) as usize])));
            self.verboutR += temp;
            temp = (self.dD[(self.oneD) as usize] * self.interpolD);
            temp += (self.dD[(self.treD) as usize] * (1_f64 - self.interpolD));
            temp += (self.dD[(self.twoD) as usize]);
            self.dD[(self.treD) as usize] = (temp * tankfeedback);
            self.dD[(self.treD) as usize] += inputSampleR;
            self.oneD = self.oneD.wrapping_sub(1);
            if ((self.oneD < 0) || (self.oneD > self.delayD)) {
                self.oneD = self.delayD;
            }
            self.twoD = self.twoD.wrapping_sub(1);
            if ((self.twoD < 0) || (self.twoD > self.delayD)) {
                self.twoD = self.delayD;
            }
            self.treD = self.treD.wrapping_sub(1);
            if ((self.treD < 0) || (self.treD > self.delayD)) {
                self.treD = self.delayD;
            }
            temp = (self.dD[(self.oneD) as usize] * self.interpolD);
            temp += (self.dD[(self.treD) as usize] * (1_f64 - self.interpolD));
            temp *= (invlean + (lean * fabs(self.dD[(self.twoD) as usize])));
            self.verboutR += temp;
            temp = (self.dF[(self.oneF) as usize] * self.interpolF);
            temp += (self.dF[(self.treF) as usize] * (1_f64 - self.interpolF));
            temp += (self.dF[(self.twoF) as usize]);
            self.dF[(self.treF) as usize] = (temp * tankfeedback);
            self.dF[(self.treF) as usize] += inputSampleR;
            self.oneF = self.oneF.wrapping_sub(1);
            if ((self.oneF < 0) || (self.oneF > self.delayF)) {
                self.oneF = self.delayF;
            }
            self.twoF = self.twoF.wrapping_sub(1);
            if ((self.twoF < 0) || (self.twoF > self.delayF)) {
                self.twoF = self.delayF;
            }
            self.treF = self.treF.wrapping_sub(1);
            if ((self.treF < 0) || (self.treF > self.delayF)) {
                self.treF = self.delayF;
            }
            temp = (self.dF[(self.oneF) as usize] * self.interpolF);
            temp += (self.dF[(self.treF) as usize] * (1_f64 - self.interpolF));
            temp *= (invlean + (lean * fabs(self.dF[(self.twoF) as usize])));
            self.verboutR += temp;
            temp = (self.dH[(self.oneH) as usize] * self.interpolH);
            temp += (self.dH[(self.treH) as usize] * (1_f64 - self.interpolH));
            temp += (self.dH[(self.twoH) as usize]);
            self.dH[(self.treH) as usize] = (temp * tankfeedback);
            self.dH[(self.treH) as usize] += inputSampleR;
            self.oneH = self.oneH.wrapping_sub(1);
            if ((self.oneH < 0) || (self.oneH > self.delayH)) {
                self.oneH = self.delayH;
            }
            self.twoH = self.twoH.wrapping_sub(1);
            if ((self.twoH < 0) || (self.twoH > self.delayH)) {
                self.twoH = self.delayH;
            }
            self.treH = self.treH.wrapping_sub(1);
            if ((self.treH < 0) || (self.treH > self.delayH)) {
                self.treH = self.delayH;
            }
            temp = (self.dH[(self.oneH) as usize] * self.interpolH);
            temp += (self.dH[(self.treH) as usize] * (1_f64 - self.interpolH));
            temp *= (invlean + (lean * fabs(self.dH[(self.twoH) as usize])));
            self.verboutR += temp;
            temp = (self.dJ[(self.oneJ) as usize] * self.interpolJ);
            temp += (self.dJ[(self.treJ) as usize] * (1_f64 - self.interpolJ));
            temp += (self.dJ[(self.twoJ) as usize]);
            self.dJ[(self.treJ) as usize] = (temp * tankfeedback);
            self.dJ[(self.treJ) as usize] += inputSampleR;
            self.oneJ = self.oneJ.wrapping_sub(1);
            if ((self.oneJ < 0) || (self.oneJ > self.delayJ)) {
                self.oneJ = self.delayJ;
            }
            self.twoJ = self.twoJ.wrapping_sub(1);
            if ((self.twoJ < 0) || (self.twoJ > self.delayJ)) {
                self.twoJ = self.delayJ;
            }
            self.treJ = self.treJ.wrapping_sub(1);
            if ((self.treJ < 0) || (self.treJ > self.delayJ)) {
                self.treJ = self.delayJ;
            }
            temp = (self.dJ[(self.oneJ) as usize] * self.interpolJ);
            temp += (self.dJ[(self.treJ) as usize] * (1_f64 - self.interpolJ));
            temp *= (invlean + (lean * fabs(self.dJ[(self.twoJ) as usize])));
            self.verboutR += temp;
            temp = (self.dL[(self.oneL) as usize] * self.interpolL);
            temp += (self.dL[(self.treL) as usize] * (1_f64 - self.interpolL));
            temp += (self.dL[(self.twoL) as usize]);
            self.dL[(self.treL) as usize] = (temp * tankfeedback);
            self.dL[(self.treL) as usize] += inputSampleR;
            self.oneL = self.oneL.wrapping_sub(1);
            if ((self.oneL < 0) || (self.oneL > self.delayL)) {
                self.oneL = self.delayL;
            }
            self.twoL = self.twoL.wrapping_sub(1);
            if ((self.twoL < 0) || (self.twoL > self.delayL)) {
                self.twoL = self.delayL;
            }
            self.treL = self.treL.wrapping_sub(1);
            if ((self.treL < 0) || (self.treL > self.delayL)) {
                self.treL = self.delayL;
            }
            temp = (self.dL[(self.oneL) as usize] * self.interpolL);
            temp += (self.dL[(self.treL) as usize] * (1_f64 - self.interpolL));
            temp *= (invlean + (lean * fabs(self.dL[(self.twoL) as usize])));
            self.verboutR += temp;
            temp = (self.dN[(self.oneN) as usize] * self.interpolN);
            temp += (self.dN[(self.treN) as usize] * (1_f64 - self.interpolN));
            temp += (self.dN[(self.twoN) as usize]);
            self.dN[(self.treN) as usize] = (temp * tankfeedback);
            self.dN[(self.treN) as usize] += inputSampleR;
            self.oneN = self.oneN.wrapping_sub(1);
            if ((self.oneN < 0) || (self.oneN > self.delayN)) {
                self.oneN = self.delayN;
            }
            self.twoN = self.twoN.wrapping_sub(1);
            if ((self.twoN < 0) || (self.twoN > self.delayN)) {
                self.twoN = self.delayN;
            }
            self.treN = self.treN.wrapping_sub(1);
            if ((self.treN < 0) || (self.treN > self.delayN)) {
                self.treN = self.delayN;
            }
            temp = (self.dN[(self.oneN) as usize] * self.interpolN);
            temp += (self.dN[(self.treN) as usize] * (1_f64 - self.interpolN));
            temp *= (invlean + (lean * fabs(self.dN[(self.twoN) as usize])));
            self.verboutR += temp;
            temp = (self.dP[(self.oneP) as usize] * self.interpolP);
            temp += (self.dP[(self.treP) as usize] * (1_f64 - self.interpolP));
            temp += (self.dP[(self.twoP) as usize]);
            self.dP[(self.treP) as usize] = (temp * tankfeedback);
            self.dP[(self.treP) as usize] += inputSampleR;
            self.oneP = self.oneP.wrapping_sub(1);
            if ((self.oneP < 0) || (self.oneP > self.delayP)) {
                self.oneP = self.delayP;
            }
            self.twoP = self.twoP.wrapping_sub(1);
            if ((self.twoP < 0) || (self.twoP > self.delayP)) {
                self.twoP = self.delayP;
            }
            self.treP = self.treP.wrapping_sub(1);
            if ((self.treP < 0) || (self.treP > self.delayP)) {
                self.treP = self.delayP;
            }
            temp = (self.dP[(self.oneP) as usize] * self.interpolP);
            temp += (self.dP[(self.treP) as usize] * (1_f64 - self.interpolP));
            temp *= (invlean + (lean * fabs(self.dP[(self.twoP) as usize])));
            self.verboutR += temp;
            temp = (self.dR[(self.oneR) as usize] * self.interpolR);
            temp += (self.dR[(self.treR) as usize] * (1_f64 - self.interpolR));
            temp += (self.dR[(self.twoR) as usize]);
            self.dR[(self.treR) as usize] = (temp * tankfeedback);
            self.dR[(self.treR) as usize] += inputSampleR;
            self.oneR = self.oneR.wrapping_sub(1);
            if ((self.oneR < 0) || (self.oneR > self.delayR)) {
                self.oneR = self.delayR;
            }
            self.twoR = self.twoR.wrapping_sub(1);
            if ((self.twoR < 0) || (self.twoR > self.delayR)) {
                self.twoR = self.delayR;
            }
            self.treR = self.treR.wrapping_sub(1);
            if ((self.treR < 0) || (self.treR > self.delayR)) {
                self.treR = self.delayR;
            }
            temp = (self.dR[(self.oneR) as usize] * self.interpolR);
            temp += (self.dR[(self.treR) as usize] * (1_f64 - self.interpolR));
            temp *= (invlean + (lean * fabs(self.dR[(self.twoR) as usize])));
            self.verboutR += temp;
            temp = (self.dT[(self.oneT) as usize] * self.interpolT);
            temp += (self.dT[(self.treT) as usize] * (1_f64 - self.interpolT));
            temp += (self.dT[(self.twoT) as usize]);
            self.dT[(self.treT) as usize] = (temp * tankfeedback);
            self.dT[(self.treT) as usize] += inputSampleR;
            self.oneT = self.oneT.wrapping_sub(1);
            if ((self.oneT < 0) || (self.oneT > self.delayT)) {
                self.oneT = self.delayT;
            }
            self.twoT = self.twoT.wrapping_sub(1);
            if ((self.twoT < 0) || (self.twoT > self.delayT)) {
                self.twoT = self.delayT;
            }
            self.treT = self.treT.wrapping_sub(1);
            if ((self.treT < 0) || (self.treT > self.delayT)) {
                self.treT = self.delayT;
            }
            temp = (self.dT[(self.oneT) as usize] * self.interpolT);
            temp += (self.dT[(self.treT) as usize] * (1_f64 - self.interpolT));
            temp *= (invlean + (lean * fabs(self.dT[(self.twoT) as usize])));
            self.verboutR += temp;
            temp = (self.dV[(self.oneV) as usize] * self.interpolV);
            temp += (self.dV[(self.treV) as usize] * (1_f64 - self.interpolV));
            temp += (self.dV[(self.twoV) as usize]);
            self.dV[(self.treV) as usize] = (temp * tankfeedback);
            self.dV[(self.treV) as usize] += inputSampleR;
            self.oneV = self.oneV.wrapping_sub(1);
            if ((self.oneV < 0) || (self.oneV > self.delayV)) {
                self.oneV = self.delayV;
            }
            self.twoV = self.twoV.wrapping_sub(1);
            if ((self.twoV < 0) || (self.twoV > self.delayV)) {
                self.twoV = self.delayV;
            }
            self.treV = self.treV.wrapping_sub(1);
            if ((self.treV < 0) || (self.treV > self.delayV)) {
                self.treV = self.delayV;
            }
            temp = (self.dV[(self.oneV) as usize] * self.interpolV);
            temp += (self.dV[(self.treV) as usize] * (1_f64 - self.interpolV));
            temp *= (invlean + (lean * fabs(self.dV[(self.twoV) as usize])));
            self.verboutR += temp;
            temp = (self.dX[(self.oneX) as usize] * self.interpolX);
            temp += (self.dX[(self.treX) as usize] * (1_f64 - self.interpolX));
            temp += (self.dX[(self.twoX) as usize]);
            self.dX[(self.treX) as usize] = (temp * tankfeedback);
            self.dX[(self.treX) as usize] += inputSampleR;
            self.oneX = self.oneX.wrapping_sub(1);
            if ((self.oneX < 0) || (self.oneX > self.delayX)) {
                self.oneX = self.delayX;
            }
            self.twoX = self.twoX.wrapping_sub(1);
            if ((self.twoX < 0) || (self.twoX > self.delayX)) {
                self.twoX = self.delayX;
            }
            self.treX = self.treX.wrapping_sub(1);
            if ((self.treX < 0) || (self.treX > self.delayX)) {
                self.treX = self.delayX;
            }
            temp = (self.dX[(self.oneX) as usize] * self.interpolX);
            temp += (self.dX[(self.treX) as usize] * (1_f64 - self.interpolX));
            temp *= (invlean + (lean * fabs(self.dX[(self.twoX) as usize])));
            self.verboutR += temp;
            temp = (self.dZ[(self.oneZ) as usize] * self.interpolZ);
            temp += (self.dZ[(self.treZ) as usize] * (1_f64 - self.interpolZ));
            temp += (self.dZ[(self.twoZ) as usize]);
            self.dZ[(self.treZ) as usize] = (temp * tankfeedback);
            self.dZ[(self.treZ) as usize] += inputSampleR;
            self.oneZ = self.oneZ.wrapping_sub(1);
            if ((self.oneZ < 0) || (self.oneZ > self.delayZ)) {
                self.oneZ = self.delayZ;
            }
            self.twoZ = self.twoZ.wrapping_sub(1);
            if ((self.twoZ < 0) || (self.twoZ > self.delayZ)) {
                self.twoZ = self.delayZ;
            }
            self.treZ = self.treZ.wrapping_sub(1);
            if ((self.treZ < 0) || (self.treZ > self.delayZ)) {
                self.treZ = self.delayZ;
            }
            temp = (self.dZ[(self.oneZ) as usize] * self.interpolZ);
            temp += (self.dZ[(self.treZ) as usize] * (1_f64 - self.interpolZ));
            temp *= (invlean + (lean * fabs(self.dZ[(self.twoZ) as usize])));
            self.verboutR += temp;
            self.verboutL /= ((8) as f64);
            self.verboutR /= ((8) as f64);
            self.iirSampleL =
                ((self.iirSampleL * (((1) as f64) - iirAmount)) + (self.verboutL * iirAmount));
            self.verboutL = (self.verboutL - self.iirSampleL);
            self.iirSampleR =
                ((self.iirSampleR * (((1) as f64) - iirAmount)) + (self.verboutR * iirAmount));
            self.verboutR = (self.verboutR - self.iirSampleR);
            self.verboutL *= (invlean + (lean * fabs(self.verboutL)));
            self.verboutR *= (invlean + (lean * fabs(self.verboutR)));
            inputSampleL = self.verboutL;
            inputSampleR = self.verboutR;
            if self.flip {
                self.lowpassSampleAA = ((self.lowpassSampleAA * (((1) as f64) - iirAmountC))
                    + (inputSampleL * iirAmountC));
                inputSampleL = self.lowpassSampleAA;
                self.lowpassSampleBA = ((self.lowpassSampleBA * (((1) as f64) - iirAmountC))
                    + (inputSampleL * iirAmountC));
                inputSampleL = self.lowpassSampleBA;
                self.lowpassSampleCA = ((self.lowpassSampleCA * (((1) as f64) - iirAmountC))
                    + (inputSampleL * iirAmountC));
                inputSampleL = self.lowpassSampleCA;
                self.lowpassSampleDA = ((self.lowpassSampleDA * (((1) as f64) - iirAmountC))
                    + (inputSampleL * iirAmountC));
                inputSampleL = self.lowpassSampleDA;
                self.lowpassSampleE = ((self.lowpassSampleE * (((1) as f64) - iirAmountC))
                    + (inputSampleL * iirAmountC));
                inputSampleL = self.lowpassSampleE;
            } else {
                self.lowpassSampleAB = ((self.lowpassSampleAB * (((1) as f64) - iirAmountC))
                    + (inputSampleL * iirAmountC));
                inputSampleL = self.lowpassSampleAB;
                self.lowpassSampleBB = ((self.lowpassSampleBB * (((1) as f64) - iirAmountC))
                    + (inputSampleL * iirAmountC));
                inputSampleL = self.lowpassSampleBB;
                self.lowpassSampleCB = ((self.lowpassSampleCB * (((1) as f64) - iirAmountC))
                    + (inputSampleL * iirAmountC));
                inputSampleL = self.lowpassSampleCB;
                self.lowpassSampleDB = ((self.lowpassSampleDB * (((1) as f64) - iirAmountC))
                    + (inputSampleL * iirAmountC));
                inputSampleL = self.lowpassSampleDB;
                self.lowpassSampleF = ((self.lowpassSampleF * (((1) as f64) - iirAmountC))
                    + (inputSampleL * iirAmountC));
                inputSampleL = self.lowpassSampleF;
            }
            self.lowpassSampleG =
                ((self.lowpassSampleG * (((1) as f64) - iirAmountC)) + (inputSampleL * iirAmountC));
            inputSampleL =
                ((self.lowpassSampleG * (((1) as f64) - iirAmountC)) + (inputSampleL * iirAmountC));
            if self.flip {
                self.rowpassSampleAA = ((self.rowpassSampleAA * (((1) as f64) - iirAmountC))
                    + (inputSampleR * iirAmountC));
                inputSampleR = self.rowpassSampleAA;
                self.rowpassSampleBA = ((self.rowpassSampleBA * (((1) as f64) - iirAmountC))
                    + (inputSampleR * iirAmountC));
                inputSampleR = self.rowpassSampleBA;
                self.rowpassSampleCA = ((self.rowpassSampleCA * (((1) as f64) - iirAmountC))
                    + (inputSampleR * iirAmountC));
                inputSampleR = self.rowpassSampleCA;
                self.rowpassSampleDA = ((self.rowpassSampleDA * (((1) as f64) - iirAmountC))
                    + (inputSampleR * iirAmountC));
                inputSampleR = self.rowpassSampleDA;
                self.rowpassSampleE = ((self.rowpassSampleE * (((1) as f64) - iirAmountC))
                    + (inputSampleR * iirAmountC));
                inputSampleR = self.rowpassSampleE;
            } else {
                self.rowpassSampleAB = ((self.rowpassSampleAB * (((1) as f64) - iirAmountC))
                    + (inputSampleR * iirAmountC));
                inputSampleR = self.rowpassSampleAB;
                self.rowpassSampleBB = ((self.rowpassSampleBB * (((1) as f64) - iirAmountC))
                    + (inputSampleR * iirAmountC));
                inputSampleR = self.rowpassSampleBB;
                self.rowpassSampleCB = ((self.rowpassSampleCB * (((1) as f64) - iirAmountC))
                    + (inputSampleR * iirAmountC));
                inputSampleR = self.rowpassSampleCB;
                self.rowpassSampleDB = ((self.rowpassSampleDB * (((1) as f64) - iirAmountC))
                    + (inputSampleR * iirAmountC));
                inputSampleR = self.rowpassSampleDB;
                self.rowpassSampleF = ((self.rowpassSampleF * (((1) as f64) - iirAmountC))
                    + (inputSampleR * iirAmountC));
                inputSampleR = self.rowpassSampleF;
            }
            self.rowpassSampleG =
                ((self.rowpassSampleG * (((1) as f64) - iirAmountC)) + (inputSampleR * iirAmountC));
            inputSampleR =
                ((self.rowpassSampleG * (((1) as f64) - iirAmountC)) + (inputSampleR * iirAmountC));
            self.iirCCSampleL =
                ((self.iirCCSampleL * (((1) as f64) - iirAmount)) + (self.verboutL * iirAmount));
            self.verboutL = (self.verboutL - self.iirCCSampleL);
            self.iirCCSampleR =
                ((self.iirCCSampleR * (((1) as f64) - iirAmount)) + (self.verboutR * iirAmount));
            self.verboutR = (self.verboutR - self.iirCCSampleR);
            self.verboutL *= (invlean + (lean * fabs(self.verboutL)));
            self.verboutR *= (invlean + (lean * fabs(self.verboutR)));
            self.verboutL = ((inputSampleL) * outcouple);
            self.verboutR = ((inputSampleR) * outcouple);
            self.nonlin += fabs(self.verboutL);
            self.nonlin += fabs(self.verboutR);
            drySampleL *= dryness;
            drySampleR *= dryness;
            inputSampleL *= wetness;
            inputSampleR *= wetness;
            inputSampleL += drySampleL;
            inputSampleR += drySampleR;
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
            self.flip = (!self.flip);
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
