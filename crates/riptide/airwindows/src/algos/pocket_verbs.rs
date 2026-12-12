// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows PocketVerbs: port of `libs/airwindows/src/{PocketVerbs.h, PocketVerbs.cpp, PocketVerbsProc.cpp}` as shipped in Surge XT.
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

pub struct PocketVerbs {
    pub base: AwBase,
    count: i32,
    dAR: [f64; 7],
    dBR: [f64; 7],
    dCR: [f64; 7],
    dDR: [f64; 7],
    dER: [f64; 7],
    dFR: [f64; 7],
    dGR: [f64; 7],
    dHR: [f64; 7],
    dIR: [f64; 7],
    dJR: [f64; 7],
    dKR: [f64; 7],
    dLR: [f64; 7],
    dMR: [f64; 7],
    dNR: [f64; 7],
    dOR: [f64; 7],
    dPR: [f64; 7],
    dQR: [f64; 7],
    dRR: [f64; 7],
    dSR: [f64; 7],
    dTR: [f64; 7],
    dUR: [f64; 7],
    dVR: [f64; 7],
    dWR: [f64; 7],
    dXR: [f64; 7],
    dYR: [f64; 7],
    dZR: [f64; 7],
    aAR: Vec<f64>,
    aBR: Vec<f64>,
    aCR: Vec<f64>,
    aDR: Vec<f64>,
    aER: Vec<f64>,
    aFR: Vec<f64>,
    aGR: Vec<f64>,
    aHR: Vec<f64>,
    aIR: Vec<f64>,
    aJR: Vec<f64>,
    aKR: Vec<f64>,
    aLR: Vec<f64>,
    aMR: Vec<f64>,
    aNR: Vec<f64>,
    aOR: Vec<f64>,
    aPR: Vec<f64>,
    aQR: Vec<f64>,
    aRR: Vec<f64>,
    aSR: Vec<f64>,
    aTR: Vec<f64>,
    aUR: Vec<f64>,
    aVR: Vec<f64>,
    aWR: Vec<f64>,
    aXR: Vec<f64>,
    aYR: Vec<f64>,
    aZR: Vec<f64>,
    oAR: Vec<f64>,
    oBR: Vec<f64>,
    oCR: Vec<f64>,
    oDR: Vec<f64>,
    oER: Vec<f64>,
    oFR: Vec<f64>,
    oGR: Vec<f64>,
    oHR: Vec<f64>,
    oIR: Vec<f64>,
    oJR: Vec<f64>,
    oKR: Vec<f64>,
    oLR: Vec<f64>,
    oMR: Vec<f64>,
    oNR: Vec<f64>,
    oOR: Vec<f64>,
    oPR: Vec<f64>,
    oQR: Vec<f64>,
    oRR: Vec<f64>,
    oSR: Vec<f64>,
    oTR: Vec<f64>,
    oUR: Vec<f64>,
    oVR: Vec<f64>,
    oWR: Vec<f64>,
    oXR: Vec<f64>,
    oYR: Vec<f64>,
    oZR: Vec<f64>,
    dAL: [f64; 7],
    dBL: [f64; 7],
    dCL: [f64; 7],
    dDL: [f64; 7],
    dEL: [f64; 7],
    dFL: [f64; 7],
    dGL: [f64; 7],
    dHL: [f64; 7],
    dIL: [f64; 7],
    dJL: [f64; 7],
    dKL: [f64; 7],
    dLL: [f64; 7],
    dML: [f64; 7],
    dNL: [f64; 7],
    dOL: [f64; 7],
    dPL: [f64; 7],
    dQL: [f64; 7],
    dRL: [f64; 7],
    dSL: [f64; 7],
    dTL: [f64; 7],
    dUL: [f64; 7],
    dVL: [f64; 7],
    dWL: [f64; 7],
    dXL: [f64; 7],
    dYL: [f64; 7],
    dZL: [f64; 7],
    aAL: Vec<f64>,
    aBL: Vec<f64>,
    aCL: Vec<f64>,
    aDL: Vec<f64>,
    aEL: Vec<f64>,
    aFL: Vec<f64>,
    aGL: Vec<f64>,
    aHL: Vec<f64>,
    aIL: Vec<f64>,
    aJL: Vec<f64>,
    aKL: Vec<f64>,
    aLL: Vec<f64>,
    aML: Vec<f64>,
    aNL: Vec<f64>,
    aOL: Vec<f64>,
    aPL: Vec<f64>,
    aQL: Vec<f64>,
    aRL: Vec<f64>,
    aSL: Vec<f64>,
    aTL: Vec<f64>,
    aUL: Vec<f64>,
    aVL: Vec<f64>,
    aWL: Vec<f64>,
    aXL: Vec<f64>,
    aYL: Vec<f64>,
    aZL: Vec<f64>,
    oAL: Vec<f64>,
    oBL: Vec<f64>,
    oCL: Vec<f64>,
    oDL: Vec<f64>,
    oEL: Vec<f64>,
    oFL: Vec<f64>,
    oGL: Vec<f64>,
    oHL: Vec<f64>,
    oIL: Vec<f64>,
    oJL: Vec<f64>,
    oKL: Vec<f64>,
    oLL: Vec<f64>,
    oML: Vec<f64>,
    oNL: Vec<f64>,
    oOL: Vec<f64>,
    oPL: Vec<f64>,
    oQL: Vec<f64>,
    oRL: Vec<f64>,
    oSL: Vec<f64>,
    oTL: Vec<f64>,
    oUL: Vec<f64>,
    oVL: Vec<f64>,
    oWL: Vec<f64>,
    oXL: Vec<f64>,
    oYL: Vec<f64>,
    oZL: Vec<f64>,
    outAL: i32,
    alpAL: i32,
    outBL: i32,
    alpBL: i32,
    outCL: i32,
    alpCL: i32,
    outDL: i32,
    alpDL: i32,
    outEL: i32,
    alpEL: i32,
    outFL: i32,
    alpFL: i32,
    outGL: i32,
    alpGL: i32,
    outHL: i32,
    alpHL: i32,
    outIL: i32,
    alpIL: i32,
    outJL: i32,
    alpJL: i32,
    outKL: i32,
    alpKL: i32,
    outLL: i32,
    alpLL: i32,
    outML: i32,
    alpML: i32,
    outNL: i32,
    alpNL: i32,
    outOL: i32,
    alpOL: i32,
    outPL: i32,
    alpPL: i32,
    outQL: i32,
    alpQL: i32,
    outRL: i32,
    alpRL: i32,
    outSL: i32,
    alpSL: i32,
    outTL: i32,
    alpTL: i32,
    outUL: i32,
    alpUL: i32,
    outVL: i32,
    alpVL: i32,
    outWL: i32,
    alpWL: i32,
    outXL: i32,
    alpXL: i32,
    outYL: i32,
    alpYL: i32,
    outZL: i32,
    alpZL: i32,
    outAR: i32,
    alpAR: i32,
    maxdelayA: i32,
    delayA: i32,
    outBR: i32,
    alpBR: i32,
    maxdelayB: i32,
    delayB: i32,
    outCR: i32,
    alpCR: i32,
    maxdelayC: i32,
    delayC: i32,
    outDR: i32,
    alpDR: i32,
    maxdelayD: i32,
    delayD: i32,
    outER: i32,
    alpER: i32,
    maxdelayE: i32,
    delayE: i32,
    outFR: i32,
    alpFR: i32,
    maxdelayF: i32,
    delayF: i32,
    outGR: i32,
    alpGR: i32,
    maxdelayG: i32,
    delayG: i32,
    outHR: i32,
    alpHR: i32,
    maxdelayH: i32,
    delayH: i32,
    outIR: i32,
    alpIR: i32,
    maxdelayI: i32,
    delayI: i32,
    outJR: i32,
    alpJR: i32,
    maxdelayJ: i32,
    delayJ: i32,
    outKR: i32,
    alpKR: i32,
    maxdelayK: i32,
    delayK: i32,
    outLR: i32,
    alpLR: i32,
    maxdelayL: i32,
    delayL: i32,
    outMR: i32,
    alpMR: i32,
    maxdelayM: i32,
    delayM: i32,
    outNR: i32,
    alpNR: i32,
    maxdelayN: i32,
    delayN: i32,
    outOR: i32,
    alpOR: i32,
    maxdelayO: i32,
    delayO: i32,
    outPR: i32,
    alpPR: i32,
    maxdelayP: i32,
    delayP: i32,
    outQR: i32,
    alpQR: i32,
    maxdelayQ: i32,
    delayQ: i32,
    outRR: i32,
    alpRR: i32,
    maxdelayR: i32,
    delayR: i32,
    outSR: i32,
    alpSR: i32,
    maxdelayS: i32,
    delayS: i32,
    outTR: i32,
    alpTR: i32,
    maxdelayT: i32,
    delayT: i32,
    outUR: i32,
    alpUR: i32,
    maxdelayU: i32,
    delayU: i32,
    outVR: i32,
    alpVR: i32,
    maxdelayV: i32,
    delayV: i32,
    outWR: i32,
    alpWR: i32,
    maxdelayW: i32,
    delayW: i32,
    outXR: i32,
    alpXR: i32,
    maxdelayX: i32,
    delayX: i32,
    outYR: i32,
    alpYR: i32,
    maxdelayY: i32,
    delayY: i32,
    outZR: i32,
    alpZR: i32,
    maxdelayZ: i32,
    delayZ: i32,
    savedRoomsize: f64,
    countdown: i32,
    peakL: f64,
    peakR: f64,
    fpd: u32,
    A: f32,
    B: f32,
    C: f32,
    D: f32,
}

impl PocketVerbs {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(PocketVerbs {
            base: AwBase::new(4),
            count: 0,
            dAR: [0.0; 7],
            dBR: [0.0; 7],
            dCR: [0.0; 7],
            dDR: [0.0; 7],
            dER: [0.0; 7],
            dFR: [0.0; 7],
            dGR: [0.0; 7],
            dHR: [0.0; 7],
            dIR: [0.0; 7],
            dJR: [0.0; 7],
            dKR: [0.0; 7],
            dLR: [0.0; 7],
            dMR: [0.0; 7],
            dNR: [0.0; 7],
            dOR: [0.0; 7],
            dPR: [0.0; 7],
            dQR: [0.0; 7],
            dRR: [0.0; 7],
            dSR: [0.0; 7],
            dTR: [0.0; 7],
            dUR: [0.0; 7],
            dVR: [0.0; 7],
            dWR: [0.0; 7],
            dXR: [0.0; 7],
            dYR: [0.0; 7],
            dZR: [0.0; 7],
            aAR: vec![0.0; 15150],
            aBR: vec![0.0; 14618],
            aCR: vec![0.0; 14358],
            aDR: vec![0.0; 13818],
            aER: vec![0.0; 13562],
            aFR: vec![0.0; 13046],
            aGR: vec![0.0; 11966],
            aHR: vec![0.0; 11130],
            aIR: vec![0.0; 10598],
            aJR: vec![0.0; 9810],
            aKR: vec![0.0; 9522],
            aLR: vec![0.0; 8982],
            aMR: vec![0.0; 8786],
            aNR: vec![0.0; 8462],
            aOR: vec![0.0; 8310],
            aPR: vec![0.0; 7982],
            aQR: vec![0.0; 7322],
            aRR: vec![0.0; 6818],
            aSR: vec![0.0; 6506],
            aTR: vec![0.0; 6002],
            aUR: vec![0.0; 5838],
            aVR: vec![0.0; 5502],
            aWR: vec![0.0; 5010],
            aXR: vec![0.0; 4850],
            aYR: vec![0.0; 4296],
            aZR: vec![0.0; 4180],
            oAR: vec![0.0; 15150],
            oBR: vec![0.0; 14618],
            oCR: vec![0.0; 14358],
            oDR: vec![0.0; 13818],
            oER: vec![0.0; 13562],
            oFR: vec![0.0; 13046],
            oGR: vec![0.0; 11966],
            oHR: vec![0.0; 11130],
            oIR: vec![0.0; 10598],
            oJR: vec![0.0; 9810],
            oKR: vec![0.0; 9522],
            oLR: vec![0.0; 8982],
            oMR: vec![0.0; 8786],
            oNR: vec![0.0; 8462],
            oOR: vec![0.0; 8310],
            oPR: vec![0.0; 7982],
            oQR: vec![0.0; 7322],
            oRR: vec![0.0; 6818],
            oSR: vec![0.0; 6506],
            oTR: vec![0.0; 6002],
            oUR: vec![0.0; 5838],
            oVR: vec![0.0; 5502],
            oWR: vec![0.0; 5010],
            oXR: vec![0.0; 4850],
            oYR: vec![0.0; 4296],
            oZR: vec![0.0; 4180],
            dAL: [0.0; 7],
            dBL: [0.0; 7],
            dCL: [0.0; 7],
            dDL: [0.0; 7],
            dEL: [0.0; 7],
            dFL: [0.0; 7],
            dGL: [0.0; 7],
            dHL: [0.0; 7],
            dIL: [0.0; 7],
            dJL: [0.0; 7],
            dKL: [0.0; 7],
            dLL: [0.0; 7],
            dML: [0.0; 7],
            dNL: [0.0; 7],
            dOL: [0.0; 7],
            dPL: [0.0; 7],
            dQL: [0.0; 7],
            dRL: [0.0; 7],
            dSL: [0.0; 7],
            dTL: [0.0; 7],
            dUL: [0.0; 7],
            dVL: [0.0; 7],
            dWL: [0.0; 7],
            dXL: [0.0; 7],
            dYL: [0.0; 7],
            dZL: [0.0; 7],
            aAL: vec![0.0; 15150],
            aBL: vec![0.0; 14618],
            aCL: vec![0.0; 14358],
            aDL: vec![0.0; 13818],
            aEL: vec![0.0; 13562],
            aFL: vec![0.0; 13046],
            aGL: vec![0.0; 11966],
            aHL: vec![0.0; 11130],
            aIL: vec![0.0; 10598],
            aJL: vec![0.0; 9810],
            aKL: vec![0.0; 9522],
            aLL: vec![0.0; 8982],
            aML: vec![0.0; 8786],
            aNL: vec![0.0; 8462],
            aOL: vec![0.0; 8310],
            aPL: vec![0.0; 7982],
            aQL: vec![0.0; 7322],
            aRL: vec![0.0; 6818],
            aSL: vec![0.0; 6506],
            aTL: vec![0.0; 6002],
            aUL: vec![0.0; 5838],
            aVL: vec![0.0; 5502],
            aWL: vec![0.0; 5010],
            aXL: vec![0.0; 4850],
            aYL: vec![0.0; 4296],
            aZL: vec![0.0; 4180],
            oAL: vec![0.0; 15150],
            oBL: vec![0.0; 14618],
            oCL: vec![0.0; 14358],
            oDL: vec![0.0; 13818],
            oEL: vec![0.0; 13562],
            oFL: vec![0.0; 13046],
            oGL: vec![0.0; 11966],
            oHL: vec![0.0; 11130],
            oIL: vec![0.0; 10598],
            oJL: vec![0.0; 9810],
            oKL: vec![0.0; 9522],
            oLL: vec![0.0; 8982],
            oML: vec![0.0; 8786],
            oNL: vec![0.0; 8462],
            oOL: vec![0.0; 8310],
            oPL: vec![0.0; 7982],
            oQL: vec![0.0; 7322],
            oRL: vec![0.0; 6818],
            oSL: vec![0.0; 6506],
            oTL: vec![0.0; 6002],
            oUL: vec![0.0; 5838],
            oVL: vec![0.0; 5502],
            oWL: vec![0.0; 5010],
            oXL: vec![0.0; 4850],
            oYL: vec![0.0; 4296],
            oZL: vec![0.0; 4180],
            outAL: 0,
            alpAL: 0,
            outBL: 0,
            alpBL: 0,
            outCL: 0,
            alpCL: 0,
            outDL: 0,
            alpDL: 0,
            outEL: 0,
            alpEL: 0,
            outFL: 0,
            alpFL: 0,
            outGL: 0,
            alpGL: 0,
            outHL: 0,
            alpHL: 0,
            outIL: 0,
            alpIL: 0,
            outJL: 0,
            alpJL: 0,
            outKL: 0,
            alpKL: 0,
            outLL: 0,
            alpLL: 0,
            outML: 0,
            alpML: 0,
            outNL: 0,
            alpNL: 0,
            outOL: 0,
            alpOL: 0,
            outPL: 0,
            alpPL: 0,
            outQL: 0,
            alpQL: 0,
            outRL: 0,
            alpRL: 0,
            outSL: 0,
            alpSL: 0,
            outTL: 0,
            alpTL: 0,
            outUL: 0,
            alpUL: 0,
            outVL: 0,
            alpVL: 0,
            outWL: 0,
            alpWL: 0,
            outXL: 0,
            alpXL: 0,
            outYL: 0,
            alpYL: 0,
            outZL: 0,
            alpZL: 0,
            outAR: 0,
            alpAR: 0,
            maxdelayA: 0,
            delayA: 0,
            outBR: 0,
            alpBR: 0,
            maxdelayB: 0,
            delayB: 0,
            outCR: 0,
            alpCR: 0,
            maxdelayC: 0,
            delayC: 0,
            outDR: 0,
            alpDR: 0,
            maxdelayD: 0,
            delayD: 0,
            outER: 0,
            alpER: 0,
            maxdelayE: 0,
            delayE: 0,
            outFR: 0,
            alpFR: 0,
            maxdelayF: 0,
            delayF: 0,
            outGR: 0,
            alpGR: 0,
            maxdelayG: 0,
            delayG: 0,
            outHR: 0,
            alpHR: 0,
            maxdelayH: 0,
            delayH: 0,
            outIR: 0,
            alpIR: 0,
            maxdelayI: 0,
            delayI: 0,
            outJR: 0,
            alpJR: 0,
            maxdelayJ: 0,
            delayJ: 0,
            outKR: 0,
            alpKR: 0,
            maxdelayK: 0,
            delayK: 0,
            outLR: 0,
            alpLR: 0,
            maxdelayL: 0,
            delayL: 0,
            outMR: 0,
            alpMR: 0,
            maxdelayM: 0,
            delayM: 0,
            outNR: 0,
            alpNR: 0,
            maxdelayN: 0,
            delayN: 0,
            outOR: 0,
            alpOR: 0,
            maxdelayO: 0,
            delayO: 0,
            outPR: 0,
            alpPR: 0,
            maxdelayP: 0,
            delayP: 0,
            outQR: 0,
            alpQR: 0,
            maxdelayQ: 0,
            delayQ: 0,
            outRR: 0,
            alpRR: 0,
            maxdelayR: 0,
            delayR: 0,
            outSR: 0,
            alpSR: 0,
            maxdelayS: 0,
            delayS: 0,
            outTR: 0,
            alpTR: 0,
            maxdelayT: 0,
            delayT: 0,
            outUR: 0,
            alpUR: 0,
            maxdelayU: 0,
            delayU: 0,
            outVR: 0,
            alpVR: 0,
            maxdelayV: 0,
            delayV: 0,
            outWR: 0,
            alpWR: 0,
            maxdelayW: 0,
            delayW: 0,
            outXR: 0,
            alpXR: 0,
            maxdelayX: 0,
            delayX: 0,
            outYR: 0,
            alpYR: 0,
            maxdelayY: 0,
            delayY: 0,
            outZR: 0,
            alpZR: 0,
            maxdelayZ: 0,
            delayZ: 0,
            savedRoomsize: 0.0,
            countdown: 0,
            peakL: 0.0,
            peakR: 0.0,
            fpd: 0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
            D: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0_f64) as f32);
        self.B = ((0.5_f64) as f32);
        self.C = ((0_f64) as f32);
        self.D = ((0.5_f64) as f32);
        {
            self.count = 0;
            while (self.count < 6) {
                self.dAL[(self.count) as usize] = 0_f64;
                self.dBL[(self.count) as usize] = 0_f64;
                self.dCL[(self.count) as usize] = 0_f64;
                self.dDL[(self.count) as usize] = 0_f64;
                self.dEL[(self.count) as usize] = 0_f64;
                self.dFL[(self.count) as usize] = 0_f64;
                self.dGL[(self.count) as usize] = 0_f64;
                self.dHL[(self.count) as usize] = 0_f64;
                self.dIL[(self.count) as usize] = 0_f64;
                self.dJL[(self.count) as usize] = 0_f64;
                self.dKL[(self.count) as usize] = 0_f64;
                self.dLL[(self.count) as usize] = 0_f64;
                self.dML[(self.count) as usize] = 0_f64;
                self.dNL[(self.count) as usize] = 0_f64;
                self.dOL[(self.count) as usize] = 0_f64;
                self.dPL[(self.count) as usize] = 0_f64;
                self.dQL[(self.count) as usize] = 0_f64;
                self.dRL[(self.count) as usize] = 0_f64;
                self.dSL[(self.count) as usize] = 0_f64;
                self.dTL[(self.count) as usize] = 0_f64;
                self.dUL[(self.count) as usize] = 0_f64;
                self.dVL[(self.count) as usize] = 0_f64;
                self.dWL[(self.count) as usize] = 0_f64;
                self.dXL[(self.count) as usize] = 0_f64;
                self.dYL[(self.count) as usize] = 0_f64;
                self.dZL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 15149) {
                self.aAL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 15149) {
                self.oAL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 14617) {
                self.aBL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 14617) {
                self.oBL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 14357) {
                self.aCL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 14357) {
                self.oCL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 13817) {
                self.aDL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 13817) {
                self.oDL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 13561) {
                self.aEL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 13561) {
                self.oEL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 13045) {
                self.aFL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 13045) {
                self.oFL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 11965) {
                self.aGL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 11965) {
                self.oGL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 11129) {
                self.aHL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 11129) {
                self.oHL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 10597) {
                self.aIL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 10597) {
                self.oIL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 9809) {
                self.aJL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 9809) {
                self.oJL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 9521) {
                self.aKL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 9521) {
                self.oKL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8981) {
                self.aLL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8981) {
                self.oLL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8785) {
                self.aML[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8785) {
                self.oML[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8461) {
                self.aNL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8461) {
                self.oNL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8309) {
                self.aOL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8309) {
                self.oOL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 7981) {
                self.aPL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 7981) {
                self.oPL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 7321) {
                self.aQL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 7321) {
                self.oQL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6817) {
                self.aRL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6817) {
                self.oRL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6505) {
                self.aSL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6505) {
                self.oSL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6001) {
                self.aTL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6001) {
                self.oTL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 5837) {
                self.aUL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 5837) {
                self.oUL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 5501) {
                self.aVL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 5501) {
                self.oVL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 5009) {
                self.aWL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 5009) {
                self.oWL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 4849) {
                self.aXL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 4849) {
                self.oXL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 4295) {
                self.aYL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 4295) {
                self.oYL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 4179) {
                self.aZL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 4179) {
                self.oZL[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6) {
                self.dAR[(self.count) as usize] = 0_f64;
                self.dBR[(self.count) as usize] = 0_f64;
                self.dCR[(self.count) as usize] = 0_f64;
                self.dDR[(self.count) as usize] = 0_f64;
                self.dER[(self.count) as usize] = 0_f64;
                self.dFR[(self.count) as usize] = 0_f64;
                self.dGR[(self.count) as usize] = 0_f64;
                self.dHR[(self.count) as usize] = 0_f64;
                self.dIR[(self.count) as usize] = 0_f64;
                self.dJR[(self.count) as usize] = 0_f64;
                self.dKR[(self.count) as usize] = 0_f64;
                self.dLR[(self.count) as usize] = 0_f64;
                self.dMR[(self.count) as usize] = 0_f64;
                self.dNR[(self.count) as usize] = 0_f64;
                self.dOR[(self.count) as usize] = 0_f64;
                self.dPR[(self.count) as usize] = 0_f64;
                self.dQR[(self.count) as usize] = 0_f64;
                self.dRR[(self.count) as usize] = 0_f64;
                self.dSR[(self.count) as usize] = 0_f64;
                self.dTR[(self.count) as usize] = 0_f64;
                self.dUR[(self.count) as usize] = 0_f64;
                self.dVR[(self.count) as usize] = 0_f64;
                self.dWR[(self.count) as usize] = 0_f64;
                self.dXR[(self.count) as usize] = 0_f64;
                self.dYR[(self.count) as usize] = 0_f64;
                self.dZR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 15149) {
                self.aAR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 15149) {
                self.oAR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 14617) {
                self.aBR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 14617) {
                self.oBR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 14357) {
                self.aCR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 14357) {
                self.oCR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 13817) {
                self.aDR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 13817) {
                self.oDR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 13561) {
                self.aER[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 13561) {
                self.oER[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 13045) {
                self.aFR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 13045) {
                self.oFR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 11965) {
                self.aGR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 11965) {
                self.oGR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 11129) {
                self.aHR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 11129) {
                self.oHR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 10597) {
                self.aIR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 10597) {
                self.oIR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 9809) {
                self.aJR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 9809) {
                self.oJR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 9521) {
                self.aKR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 9521) {
                self.oKR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8981) {
                self.aLR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8981) {
                self.oLR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8785) {
                self.aMR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8785) {
                self.oMR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8461) {
                self.aNR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8461) {
                self.oNR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8309) {
                self.aOR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 8309) {
                self.oOR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 7981) {
                self.aPR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 7981) {
                self.oPR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 7321) {
                self.aQR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 7321) {
                self.oQR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6817) {
                self.aRR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6817) {
                self.oRR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6505) {
                self.aSR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6505) {
                self.oSR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6001) {
                self.aTR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 6001) {
                self.oTR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 5837) {
                self.aUR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 5837) {
                self.oUR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 5501) {
                self.aVR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 5501) {
                self.oVR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 5009) {
                self.aWR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 5009) {
                self.oWR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 4849) {
                self.aXR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 4849) {
                self.oXR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 4295) {
                self.aYR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 4295) {
                self.oYR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 4179) {
                self.aZR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        {
            self.count = 0;
            while (self.count < 4179) {
                self.oZR[(self.count) as usize] = 0_f64;
                self.count = self.count.wrapping_add(1);
            }
        }
        self.outAL = 1;
        self.alpAL = 1;
        self.outBL = 1;
        self.alpBL = 1;
        self.outCL = 1;
        self.alpCL = 1;
        self.outDL = 1;
        self.alpDL = 1;
        self.outEL = 1;
        self.alpEL = 1;
        self.outFL = 1;
        self.alpFL = 1;
        self.outGL = 1;
        self.alpGL = 1;
        self.outHL = 1;
        self.alpHL = 1;
        self.outIL = 1;
        self.alpIL = 1;
        self.outJL = 1;
        self.alpJL = 1;
        self.outKL = 1;
        self.alpKL = 1;
        self.outLL = 1;
        self.alpLL = 1;
        self.outML = 1;
        self.alpML = 1;
        self.outNL = 1;
        self.alpNL = 1;
        self.outOL = 1;
        self.alpOL = 1;
        self.outPL = 1;
        self.alpPL = 1;
        self.outQL = 1;
        self.alpQL = 1;
        self.outRL = 1;
        self.alpRL = 1;
        self.outSL = 1;
        self.alpSL = 1;
        self.outTL = 1;
        self.alpTL = 1;
        self.outUL = 1;
        self.alpUL = 1;
        self.outVL = 1;
        self.alpVL = 1;
        self.outWL = 1;
        self.alpWL = 1;
        self.outXL = 1;
        self.alpXL = 1;
        self.outYL = 1;
        self.alpYL = 1;
        self.outZL = 1;
        self.alpZL = 1;
        self.outAR = 1;
        self.alpAR = 1;
        self.delayA = 4;
        self.maxdelayA = 7573;
        self.outBR = 1;
        self.alpBR = 1;
        self.delayB = 4;
        self.maxdelayB = 7307;
        self.outCR = 1;
        self.alpCR = 1;
        self.delayC = 4;
        self.maxdelayC = 7177;
        self.outDR = 1;
        self.alpDR = 1;
        self.delayD = 4;
        self.maxdelayD = 6907;
        self.outER = 1;
        self.alpER = 1;
        self.delayE = 4;
        self.maxdelayE = 6779;
        self.outFR = 1;
        self.alpFR = 1;
        self.delayF = 4;
        self.maxdelayF = 6521;
        self.outGR = 1;
        self.alpGR = 1;
        self.delayG = 4;
        self.maxdelayG = 5981;
        self.outHR = 1;
        self.alpHR = 1;
        self.delayH = 4;
        self.maxdelayH = 5563;
        self.outIR = 1;
        self.alpIR = 1;
        self.delayI = 4;
        self.maxdelayI = 5297;
        self.outJR = 1;
        self.alpJR = 1;
        self.delayJ = 4;
        self.maxdelayJ = 4903;
        self.outKR = 1;
        self.alpKR = 1;
        self.delayK = 4;
        self.maxdelayK = 4759;
        self.outLR = 1;
        self.alpLR = 1;
        self.delayL = 4;
        self.maxdelayL = 4489;
        self.outMR = 1;
        self.alpMR = 1;
        self.delayM = 4;
        self.maxdelayM = 4391;
        self.outNR = 1;
        self.alpNR = 1;
        self.delayN = 4;
        self.maxdelayN = 4229;
        self.outOR = 1;
        self.alpOR = 1;
        self.delayO = 4;
        self.maxdelayO = 4153;
        self.outPR = 1;
        self.alpPR = 1;
        self.delayP = 4;
        self.maxdelayP = 3989;
        self.outQR = 1;
        self.alpQR = 1;
        self.delayQ = 4;
        self.maxdelayQ = 3659;
        self.outRR = 1;
        self.alpRR = 1;
        self.delayR = 4;
        self.maxdelayR = 3407;
        self.outSR = 1;
        self.alpSR = 1;
        self.delayS = 4;
        self.maxdelayS = 3251;
        self.outTR = 1;
        self.alpTR = 1;
        self.delayT = 4;
        self.maxdelayT = 2999;
        self.outUR = 1;
        self.alpUR = 1;
        self.delayU = 4;
        self.maxdelayU = 2917;
        self.outVR = 1;
        self.alpVR = 1;
        self.delayV = 4;
        self.maxdelayV = 2749;
        self.outWR = 1;
        self.alpWR = 1;
        self.delayW = 4;
        self.maxdelayW = 2503;
        self.outXR = 1;
        self.alpXR = 1;
        self.delayX = 4;
        self.maxdelayX = 2423;
        self.outYR = 1;
        self.alpYR = 1;
        self.delayY = 4;
        self.maxdelayY = 2146;
        self.outZR = 1;
        self.alpZR = 1;
        self.delayZ = 4;
        self.maxdelayZ = 2088;
        self.savedRoomsize = (-1_f64);
        self.countdown = (-1);
        self.peakL = 1_f64;
        self.peakR = 1_f64;
        self.fpd = ((17) as u32);
    }
}

impl AirWin for PocketVerbs {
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
                    vst_strncpy(text, "Type");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Size");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Gate");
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
                    'sw2: {
                        let __sw = ((((if isExternal { extVal } else { self.A }) as f64)
                            * 5.9989999999999997_f64) as i32);
                        match __sw {
                            0 => {
                                vst_strncpy(text, "Chamber");
                                break 'sw2;
                            }
                            1 => {
                                vst_strncpy(text, "Spring");
                                break 'sw2;
                            }
                            2 => {
                                vst_strncpy(text, "Tiled");
                                break 'sw2;
                            }
                            3 => {
                                vst_strncpy(text, "Room");
                                break 'sw2;
                            }
                            4 => {
                                vst_strncpy(text, "Stretch");
                                break 'sw2;
                            }
                            5 => {
                                vst_strncpy(text, "Zarathustra");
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
                _ => {
                    break 'sw1;
                }
            }
        }
    }

    fn is_parameter_integral(&mut self, mut index: i32) -> bool {
        return (index == 0);
    }

    fn parameter_integral_upper_bound(&mut self, mut index: i32) -> i32 {
        return 5;
    }

    fn get_integral_display_for_value(
        &mut self,
        mut index: i32,
        mut value: f32,
        text: &mut String,
    ) {
        'sw1: {
            let __sw = ((((value) as f64) * 5.9989999999999997_f64) as i32);
            match __sw {
                0 => {
                    vst_strncpy(text, "Chamber");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Spring");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "Tiled");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "Room");
                    break 'sw1;
                }
                4 => {
                    vst_strncpy(text, "Stretch");
                    break 'sw1;
                }
                5 => {
                    vst_strncpy(text, "Zarathustra");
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
                1 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                2 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                3 => {
                    vst_strncpy(text, "%");
                    break 'sw1;
                }
                _ => {
                    break 'sw1;
                }
            }
        }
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
        let mut verbtype: i32 =
            ((((self.A) as f64) * 5.9989999999999997_f64) as i32).wrapping_add(1);
        let mut roomsize: f64 = ((pow(((self.B) as f64), ((2) as f64)) * 1.8999999999999999_f64)
            + 0.10000000000000001_f64);
        let mut release: f64 = (8.0000000000000007E-5_f64 * pow(((self.C) as f64), ((3) as f64)));
        if (release == 0_f64) {
            self.peakL = 1_f64;
            self.peakR = 1_f64;
        }
        let mut wetnesstarget: f64 = ((self.D) as f64);
        let mut dryness: f64 = (1_f64 - wetnesstarget);
        let mut wetness: f64 = wetnesstarget;
        let mut constallpass: f64 = 0.6180339887498949_f64;
        let mut allpasstemp: i32 = 0;
        let mut count: i32 = 0;
        let mut max: i32 = 70;
        let mut bridgerectifier: f64 = 0.0;
        let mut gain: f64 = (0.5_f64 + (wetnesstarget * 0.5_f64));
        if (self.savedRoomsize != roomsize) {
            self.savedRoomsize = roomsize;
            self.countdown = 26;
        }
        if (self.countdown > 0) {
            'sw1: {
                let __sw = self.countdown;
                match __sw {
                    1 => {
                        self.delayA = ((((self.maxdelayA) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayA != count) && ((self.delayA % count) == 0)) {
                                    self.delayA = (self.delayA).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayA > self.maxdelayA) {
                            self.delayA = self.maxdelayA;
                        }
                        {
                            count = self.alpAL;
                            while (count < 15149) {
                                self.aAL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outAL;
                            while (count < 15149) {
                                self.oAL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    2 => {
                        self.delayB = ((((self.maxdelayB) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayB != count) && ((self.delayB % count) == 0)) {
                                    self.delayB = (self.delayB).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayB > self.maxdelayB) {
                            self.delayB = self.maxdelayB;
                        }
                        {
                            count = self.alpBL;
                            while (count < 14617) {
                                self.aBL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outBL;
                            while (count < 14617) {
                                self.oBL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    3 => {
                        self.delayC = ((((self.maxdelayC) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayC != count) && ((self.delayC % count) == 0)) {
                                    self.delayC = (self.delayC).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayC > self.maxdelayC) {
                            self.delayC = self.maxdelayC;
                        }
                        {
                            count = self.alpCL;
                            while (count < 14357) {
                                self.aCL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outCL;
                            while (count < 14357) {
                                self.oCL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    4 => {
                        self.delayD = ((((self.maxdelayD) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayD != count) && ((self.delayD % count) == 0)) {
                                    self.delayD = (self.delayD).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayD > self.maxdelayD) {
                            self.delayD = self.maxdelayD;
                        }
                        {
                            count = self.alpDL;
                            while (count < 13817) {
                                self.aDL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outDL;
                            while (count < 13817) {
                                self.oDL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    5 => {
                        self.delayE = ((((self.maxdelayE) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayE != count) && ((self.delayE % count) == 0)) {
                                    self.delayE = (self.delayE).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayE > self.maxdelayE) {
                            self.delayE = self.maxdelayE;
                        }
                        {
                            count = self.alpEL;
                            while (count < 13561) {
                                self.aEL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outEL;
                            while (count < 13561) {
                                self.oEL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    6 => {
                        self.delayF = ((((self.maxdelayF) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayF != count) && ((self.delayF % count) == 0)) {
                                    self.delayF = (self.delayF).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayF > self.maxdelayF) {
                            self.delayF = self.maxdelayF;
                        }
                        {
                            count = self.alpFL;
                            while (count < 13045) {
                                self.aFL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outFL;
                            while (count < 13045) {
                                self.oFL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    7 => {
                        self.delayG = ((((self.maxdelayG) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayG != count) && ((self.delayG % count) == 0)) {
                                    self.delayG = (self.delayG).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayG > self.maxdelayG) {
                            self.delayG = self.maxdelayG;
                        }
                        {
                            count = self.alpGL;
                            while (count < 11965) {
                                self.aGL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outGL;
                            while (count < 11965) {
                                self.oGL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    8 => {
                        self.delayH = ((((self.maxdelayH) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayH != count) && ((self.delayH % count) == 0)) {
                                    self.delayH = (self.delayH).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayH > self.maxdelayH) {
                            self.delayH = self.maxdelayH;
                        }
                        {
                            count = self.alpHL;
                            while (count < 11129) {
                                self.aHL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outHL;
                            while (count < 11129) {
                                self.oHL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    9 => {
                        self.delayI = ((((self.maxdelayI) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayI != count) && ((self.delayI % count) == 0)) {
                                    self.delayI = (self.delayI).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayI > self.maxdelayI) {
                            self.delayI = self.maxdelayI;
                        }
                        {
                            count = self.alpIL;
                            while (count < 10597) {
                                self.aIL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outIL;
                            while (count < 10597) {
                                self.oIL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    10 => {
                        self.delayJ = ((((self.maxdelayJ) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayJ != count) && ((self.delayJ % count) == 0)) {
                                    self.delayJ = (self.delayJ).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayJ > self.maxdelayJ) {
                            self.delayJ = self.maxdelayJ;
                        }
                        {
                            count = self.alpJL;
                            while (count < 9809) {
                                self.aJL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outJL;
                            while (count < 9809) {
                                self.oJL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    11 => {
                        self.delayK = ((((self.maxdelayK) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayK != count) && ((self.delayK % count) == 0)) {
                                    self.delayK = (self.delayK).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayK > self.maxdelayK) {
                            self.delayK = self.maxdelayK;
                        }
                        {
                            count = self.alpKL;
                            while (count < 9521) {
                                self.aKL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outKL;
                            while (count < 9521) {
                                self.oKL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    12 => {
                        self.delayL = ((((self.maxdelayL) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayL != count) && ((self.delayL % count) == 0)) {
                                    self.delayL = (self.delayL).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayL > self.maxdelayL) {
                            self.delayL = self.maxdelayL;
                        }
                        {
                            count = self.alpLL;
                            while (count < 8981) {
                                self.aLL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outLL;
                            while (count < 8981) {
                                self.oLL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    13 => {
                        self.delayM = ((((self.maxdelayM) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayM != count) && ((self.delayM % count) == 0)) {
                                    self.delayM = (self.delayM).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayM > self.maxdelayM) {
                            self.delayM = self.maxdelayM;
                        }
                        {
                            count = self.alpML;
                            while (count < 8785) {
                                self.aML[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outML;
                            while (count < 8785) {
                                self.oML[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    14 => {
                        self.delayN = ((((self.maxdelayN) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayN != count) && ((self.delayN % count) == 0)) {
                                    self.delayN = (self.delayN).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayN > self.maxdelayN) {
                            self.delayN = self.maxdelayN;
                        }
                        {
                            count = self.alpNL;
                            while (count < 8461) {
                                self.aNL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outNL;
                            while (count < 8461) {
                                self.oNL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    15 => {
                        self.delayO = ((((self.maxdelayO) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayO != count) && ((self.delayO % count) == 0)) {
                                    self.delayO = (self.delayO).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayO > self.maxdelayO) {
                            self.delayO = self.maxdelayO;
                        }
                        {
                            count = self.alpOL;
                            while (count < 8309) {
                                self.aOL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outOL;
                            while (count < 8309) {
                                self.oOL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    16 => {
                        self.delayP = ((((self.maxdelayP) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayP != count) && ((self.delayP % count) == 0)) {
                                    self.delayP = (self.delayP).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayP > self.maxdelayP) {
                            self.delayP = self.maxdelayP;
                        }
                        {
                            count = self.alpPL;
                            while (count < 7981) {
                                self.aPL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outPL;
                            while (count < 7981) {
                                self.oPL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    17 => {
                        self.delayQ = ((((self.maxdelayQ) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayQ != count) && ((self.delayQ % count) == 0)) {
                                    self.delayQ = (self.delayQ).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayQ > self.maxdelayQ) {
                            self.delayQ = self.maxdelayQ;
                        }
                        {
                            count = self.alpQL;
                            while (count < 7321) {
                                self.aQL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outQL;
                            while (count < 7321) {
                                self.oQL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    18 => {
                        self.delayR = ((((self.maxdelayR) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayR != count) && ((self.delayR % count) == 0)) {
                                    self.delayR = (self.delayR).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayR > self.maxdelayR) {
                            self.delayR = self.maxdelayR;
                        }
                        {
                            count = self.alpRL;
                            while (count < 6817) {
                                self.aRL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outRL;
                            while (count < 6817) {
                                self.oRL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    19 => {
                        self.delayS = ((((self.maxdelayS) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayS != count) && ((self.delayS % count) == 0)) {
                                    self.delayS = (self.delayS).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayS > self.maxdelayS) {
                            self.delayS = self.maxdelayS;
                        }
                        {
                            count = self.alpSL;
                            while (count < 6505) {
                                self.aSL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outSL;
                            while (count < 6505) {
                                self.oSL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    20 => {
                        self.delayT = ((((self.maxdelayT) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayT != count) && ((self.delayT % count) == 0)) {
                                    self.delayT = (self.delayT).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayT > self.maxdelayT) {
                            self.delayT = self.maxdelayT;
                        }
                        {
                            count = self.alpTL;
                            while (count < 6001) {
                                self.aTL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outTL;
                            while (count < 6001) {
                                self.oTL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    21 => {
                        self.delayU = ((((self.maxdelayU) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayU != count) && ((self.delayU % count) == 0)) {
                                    self.delayU = (self.delayU).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayU > self.maxdelayU) {
                            self.delayU = self.maxdelayU;
                        }
                        {
                            count = self.alpUL;
                            while (count < 5837) {
                                self.aUL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outUL;
                            while (count < 5837) {
                                self.oUL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    22 => {
                        self.delayV = ((((self.maxdelayV) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayV != count) && ((self.delayV % count) == 0)) {
                                    self.delayV = (self.delayV).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayV > self.maxdelayV) {
                            self.delayV = self.maxdelayV;
                        }
                        {
                            count = self.alpVL;
                            while (count < 5501) {
                                self.aVL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outVL;
                            while (count < 5501) {
                                self.oVL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    23 => {
                        self.delayW = ((((self.maxdelayW) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayW != count) && ((self.delayW % count) == 0)) {
                                    self.delayW = (self.delayW).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayW > self.maxdelayW) {
                            self.delayW = self.maxdelayW;
                        }
                        {
                            count = self.alpWL;
                            while (count < 5009) {
                                self.aWL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outWL;
                            while (count < 5009) {
                                self.oWL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    24 => {
                        self.delayX = ((((self.maxdelayX) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayX != count) && ((self.delayX % count) == 0)) {
                                    self.delayX = (self.delayX).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayX > self.maxdelayX) {
                            self.delayX = self.maxdelayX;
                        }
                        {
                            count = self.alpXL;
                            while (count < 4849) {
                                self.aXL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outXL;
                            while (count < 4849) {
                                self.oXL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    25 => {
                        self.delayY = ((((self.maxdelayY) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayY != count) && ((self.delayY % count) == 0)) {
                                    self.delayY = (self.delayY).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayY > self.maxdelayY) {
                            self.delayY = self.maxdelayY;
                        }
                        {
                            count = self.alpYL;
                            while (count < 4295) {
                                self.aYL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outYL;
                            while (count < 4295) {
                                self.oYL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    26 => {
                        self.delayZ = ((((self.maxdelayZ) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayZ != count) && ((self.delayZ % count) == 0)) {
                                    self.delayZ = (self.delayZ).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayZ > self.maxdelayZ) {
                            self.delayZ = self.maxdelayZ;
                        }
                        {
                            count = self.alpZL;
                            while (count < 4179) {
                                self.aZL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outZL;
                            while (count < 4179) {
                                self.oZL[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw1;
                    }
                    _ => {}
                }
            }
        }
        if (self.countdown > 0) {
            'sw2: {
                let __sw = self.countdown;
                match __sw {
                    1 => {
                        self.delayA = ((((self.maxdelayA) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayA != count) && ((self.delayA % count) == 0)) {
                                    self.delayA = (self.delayA).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayA > self.maxdelayA) {
                            self.delayA = self.maxdelayA;
                        }
                        {
                            count = self.alpAR;
                            while (count < 15149) {
                                self.aAR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outAR;
                            while (count < 15149) {
                                self.oAR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    2 => {
                        self.delayB = ((((self.maxdelayB) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayB != count) && ((self.delayB % count) == 0)) {
                                    self.delayB = (self.delayB).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayB > self.maxdelayB) {
                            self.delayB = self.maxdelayB;
                        }
                        {
                            count = self.alpBR;
                            while (count < 14617) {
                                self.aBR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outBR;
                            while (count < 14617) {
                                self.oBR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    3 => {
                        self.delayC = ((((self.maxdelayC) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayC != count) && ((self.delayC % count) == 0)) {
                                    self.delayC = (self.delayC).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayC > self.maxdelayC) {
                            self.delayC = self.maxdelayC;
                        }
                        {
                            count = self.alpCR;
                            while (count < 14357) {
                                self.aCR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outCR;
                            while (count < 14357) {
                                self.oCR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    4 => {
                        self.delayD = ((((self.maxdelayD) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayD != count) && ((self.delayD % count) == 0)) {
                                    self.delayD = (self.delayD).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayD > self.maxdelayD) {
                            self.delayD = self.maxdelayD;
                        }
                        {
                            count = self.alpDR;
                            while (count < 13817) {
                                self.aDR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outDR;
                            while (count < 13817) {
                                self.oDR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    5 => {
                        self.delayE = ((((self.maxdelayE) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayE != count) && ((self.delayE % count) == 0)) {
                                    self.delayE = (self.delayE).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayE > self.maxdelayE) {
                            self.delayE = self.maxdelayE;
                        }
                        {
                            count = self.alpER;
                            while (count < 13561) {
                                self.aER[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outER;
                            while (count < 13561) {
                                self.oER[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    6 => {
                        self.delayF = ((((self.maxdelayF) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayF != count) && ((self.delayF % count) == 0)) {
                                    self.delayF = (self.delayF).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayF > self.maxdelayF) {
                            self.delayF = self.maxdelayF;
                        }
                        {
                            count = self.alpFR;
                            while (count < 13045) {
                                self.aFR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outFR;
                            while (count < 13045) {
                                self.oFR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    7 => {
                        self.delayG = ((((self.maxdelayG) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayG != count) && ((self.delayG % count) == 0)) {
                                    self.delayG = (self.delayG).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayG > self.maxdelayG) {
                            self.delayG = self.maxdelayG;
                        }
                        {
                            count = self.alpGR;
                            while (count < 11965) {
                                self.aGR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outGR;
                            while (count < 11965) {
                                self.oGR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    8 => {
                        self.delayH = ((((self.maxdelayH) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayH != count) && ((self.delayH % count) == 0)) {
                                    self.delayH = (self.delayH).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayH > self.maxdelayH) {
                            self.delayH = self.maxdelayH;
                        }
                        {
                            count = self.alpHR;
                            while (count < 11129) {
                                self.aHR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outHR;
                            while (count < 11129) {
                                self.oHR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    9 => {
                        self.delayI = ((((self.maxdelayI) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayI != count) && ((self.delayI % count) == 0)) {
                                    self.delayI = (self.delayI).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayI > self.maxdelayI) {
                            self.delayI = self.maxdelayI;
                        }
                        {
                            count = self.alpIR;
                            while (count < 10597) {
                                self.aIR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outIR;
                            while (count < 10597) {
                                self.oIR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    10 => {
                        self.delayJ = ((((self.maxdelayJ) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayJ != count) && ((self.delayJ % count) == 0)) {
                                    self.delayJ = (self.delayJ).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayJ > self.maxdelayJ) {
                            self.delayJ = self.maxdelayJ;
                        }
                        {
                            count = self.alpJR;
                            while (count < 9809) {
                                self.aJR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outJR;
                            while (count < 9809) {
                                self.oJR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    11 => {
                        self.delayK = ((((self.maxdelayK) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayK != count) && ((self.delayK % count) == 0)) {
                                    self.delayK = (self.delayK).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayK > self.maxdelayK) {
                            self.delayK = self.maxdelayK;
                        }
                        {
                            count = self.alpKR;
                            while (count < 9521) {
                                self.aKR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outKR;
                            while (count < 9521) {
                                self.oKR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    12 => {
                        self.delayL = ((((self.maxdelayL) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayL != count) && ((self.delayL % count) == 0)) {
                                    self.delayL = (self.delayL).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayL > self.maxdelayL) {
                            self.delayL = self.maxdelayL;
                        }
                        {
                            count = self.alpLR;
                            while (count < 8981) {
                                self.aLR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outLR;
                            while (count < 8981) {
                                self.oLR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    13 => {
                        self.delayM = ((((self.maxdelayM) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayM != count) && ((self.delayM % count) == 0)) {
                                    self.delayM = (self.delayM).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayM > self.maxdelayM) {
                            self.delayM = self.maxdelayM;
                        }
                        {
                            count = self.alpMR;
                            while (count < 8785) {
                                self.aMR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outMR;
                            while (count < 8785) {
                                self.oMR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    14 => {
                        self.delayN = ((((self.maxdelayN) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayN != count) && ((self.delayN % count) == 0)) {
                                    self.delayN = (self.delayN).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayN > self.maxdelayN) {
                            self.delayN = self.maxdelayN;
                        }
                        {
                            count = self.alpNR;
                            while (count < 8461) {
                                self.aNR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outNR;
                            while (count < 8461) {
                                self.oNR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    15 => {
                        self.delayO = ((((self.maxdelayO) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayO != count) && ((self.delayO % count) == 0)) {
                                    self.delayO = (self.delayO).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayO > self.maxdelayO) {
                            self.delayO = self.maxdelayO;
                        }
                        {
                            count = self.alpOR;
                            while (count < 8309) {
                                self.aOR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outOR;
                            while (count < 8309) {
                                self.oOR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    16 => {
                        self.delayP = ((((self.maxdelayP) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayP != count) && ((self.delayP % count) == 0)) {
                                    self.delayP = (self.delayP).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayP > self.maxdelayP) {
                            self.delayP = self.maxdelayP;
                        }
                        {
                            count = self.alpPR;
                            while (count < 7981) {
                                self.aPR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outPR;
                            while (count < 7981) {
                                self.oPR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    17 => {
                        self.delayQ = ((((self.maxdelayQ) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayQ != count) && ((self.delayQ % count) == 0)) {
                                    self.delayQ = (self.delayQ).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayQ > self.maxdelayQ) {
                            self.delayQ = self.maxdelayQ;
                        }
                        {
                            count = self.alpQR;
                            while (count < 7321) {
                                self.aQR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outQR;
                            while (count < 7321) {
                                self.oQR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    18 => {
                        self.delayR = ((((self.maxdelayR) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayR != count) && ((self.delayR % count) == 0)) {
                                    self.delayR = (self.delayR).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayR > self.maxdelayR) {
                            self.delayR = self.maxdelayR;
                        }
                        {
                            count = self.alpRR;
                            while (count < 6817) {
                                self.aRR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outRR;
                            while (count < 6817) {
                                self.oRR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    19 => {
                        self.delayS = ((((self.maxdelayS) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayS != count) && ((self.delayS % count) == 0)) {
                                    self.delayS = (self.delayS).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayS > self.maxdelayS) {
                            self.delayS = self.maxdelayS;
                        }
                        {
                            count = self.alpSR;
                            while (count < 6505) {
                                self.aSR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outSR;
                            while (count < 6505) {
                                self.oSR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    20 => {
                        self.delayT = ((((self.maxdelayT) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayT != count) && ((self.delayT % count) == 0)) {
                                    self.delayT = (self.delayT).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayT > self.maxdelayT) {
                            self.delayT = self.maxdelayT;
                        }
                        {
                            count = self.alpTR;
                            while (count < 6001) {
                                self.aTR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outTR;
                            while (count < 6001) {
                                self.oTR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    21 => {
                        self.delayU = ((((self.maxdelayU) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayU != count) && ((self.delayU % count) == 0)) {
                                    self.delayU = (self.delayU).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayU > self.maxdelayU) {
                            self.delayU = self.maxdelayU;
                        }
                        {
                            count = self.alpUR;
                            while (count < 5837) {
                                self.aUR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outUR;
                            while (count < 5837) {
                                self.oUR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    22 => {
                        self.delayV = ((((self.maxdelayV) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayV != count) && ((self.delayV % count) == 0)) {
                                    self.delayV = (self.delayV).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayV > self.maxdelayV) {
                            self.delayV = self.maxdelayV;
                        }
                        {
                            count = self.alpVR;
                            while (count < 5501) {
                                self.aVR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outVR;
                            while (count < 5501) {
                                self.oVR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    23 => {
                        self.delayW = ((((self.maxdelayW) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayW != count) && ((self.delayW % count) == 0)) {
                                    self.delayW = (self.delayW).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayW > self.maxdelayW) {
                            self.delayW = self.maxdelayW;
                        }
                        {
                            count = self.alpWR;
                            while (count < 5009) {
                                self.aWR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outWR;
                            while (count < 5009) {
                                self.oWR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    24 => {
                        self.delayX = ((((self.maxdelayX) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayX != count) && ((self.delayX % count) == 0)) {
                                    self.delayX = (self.delayX).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayX > self.maxdelayX) {
                            self.delayX = self.maxdelayX;
                        }
                        {
                            count = self.alpXR;
                            while (count < 4849) {
                                self.aXR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outXR;
                            while (count < 4849) {
                                self.oXR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    25 => {
                        self.delayY = ((((self.maxdelayY) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayY != count) && ((self.delayY % count) == 0)) {
                                    self.delayY = (self.delayY).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayY > self.maxdelayY) {
                            self.delayY = self.maxdelayY;
                        }
                        {
                            count = self.alpYR;
                            while (count < 4295) {
                                self.aYR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outYR;
                            while (count < 4295) {
                                self.oYR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    26 => {
                        self.delayZ = ((((self.maxdelayZ) as f64) * roomsize) as i32);
                        {
                            count = 2;
                            while (count <= max) {
                                if ((self.delayZ != count) && ((self.delayZ % count) == 0)) {
                                    self.delayZ = (self.delayZ).wrapping_add(1);
                                    count = 2;
                                }
                                count = count.wrapping_add(1);
                            }
                        }
                        if (self.delayZ > self.maxdelayZ) {
                            self.delayZ = self.maxdelayZ;
                        }
                        {
                            count = self.alpZR;
                            while (count < 4179) {
                                self.aZR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        {
                            count = self.outZR;
                            while (count < 4179) {
                                self.oZR[(count) as usize] = 0_f64;
                                count = count.wrapping_add(1);
                            }
                        }
                        break 'sw2;
                    }
                    _ => {}
                }
            }
            self.countdown = self.countdown.wrapping_sub(1);
        }
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            let mut inputSampleL: f64 = ((inputs0[in1]) as f64);
            let mut inputSampleR: f64 = ((inputs1[in2]) as f64);
            let mut drySampleL: f64 = inputSampleL;
            let mut drySampleR: f64 = inputSampleR;
            self.peakL -= release;
            if (self.peakL < fabs((inputSampleL * 2_f64))) {
                self.peakL = fabs((inputSampleL * 2_f64));
            }
            if (self.peakL > 1_f64) {
                self.peakL = 1_f64;
            }
            self.peakR -= release;
            if (self.peakR < fabs((inputSampleR * 2_f64))) {
                self.peakR = fabs((inputSampleR * 2_f64));
            }
            if (self.peakR > 1_f64) {
                self.peakR = 1_f64;
            }
            inputSampleL *= gain;
            bridgerectifier = fabs(inputSampleL);
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleL > ((0) as f64)) {
                inputSampleL = bridgerectifier;
            } else {
                inputSampleL = (-bridgerectifier);
            }
            inputSampleR *= gain;
            bridgerectifier = fabs(inputSampleR);
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleR > ((0) as f64)) {
                inputSampleR = bridgerectifier;
            } else {
                inputSampleR = (-bridgerectifier);
            }
            'sw3: {
                let __sw = verbtype;
                match __sw {
                    1 => {
                        allpasstemp = (self.alpAL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleL -= (self.aAL[(allpasstemp) as usize] * constallpass);
                        self.aAL[(self.alpAL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpAL = self.alpAL.wrapping_sub(1);
                        if ((self.alpAL < 0) || (self.alpAL > self.delayA)) {
                            self.alpAL = self.delayA;
                        }
                        inputSampleL += (self.aAL[(self.alpAL) as usize]);
                        self.dAL[3] = self.dAL[2];
                        self.dAL[2] = self.dAL[1];
                        self.dAL[1] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dAL[2]) + self.dAL[3]) / 3_f64);
                        allpasstemp = (self.alpBL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleL -= (self.aBL[(allpasstemp) as usize] * constallpass);
                        self.aBL[(self.alpBL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpBL = self.alpBL.wrapping_sub(1);
                        if ((self.alpBL < 0) || (self.alpBL > self.delayB)) {
                            self.alpBL = self.delayB;
                        }
                        inputSampleL += (self.aBL[(self.alpBL) as usize]);
                        self.dBL[3] = self.dBL[2];
                        self.dBL[2] = self.dBL[1];
                        self.dBL[1] = inputSampleL;
                        inputSampleL = (((self.dBL[1] + self.dBL[2]) + self.dBL[3]) / 3_f64);
                        allpasstemp = (self.alpCL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleL -= (self.aCL[(allpasstemp) as usize] * constallpass);
                        self.aCL[(self.alpCL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpCL = self.alpCL.wrapping_sub(1);
                        if ((self.alpCL < 0) || (self.alpCL > self.delayC)) {
                            self.alpCL = self.delayC;
                        }
                        inputSampleL += (self.aCL[(self.alpCL) as usize]);
                        self.dCL[3] = self.dCL[2];
                        self.dCL[2] = self.dCL[1];
                        self.dCL[1] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dCL[2]) + self.dCL[3]) / 3_f64);
                        allpasstemp = (self.alpDL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleL -= (self.aDL[(allpasstemp) as usize] * constallpass);
                        self.aDL[(self.alpDL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpDL = self.alpDL.wrapping_sub(1);
                        if ((self.alpDL < 0) || (self.alpDL > self.delayD)) {
                            self.alpDL = self.delayD;
                        }
                        inputSampleL += (self.aDL[(self.alpDL) as usize]);
                        self.dDL[3] = self.dDL[2];
                        self.dDL[2] = self.dDL[1];
                        self.dDL[1] = inputSampleL;
                        inputSampleL = (((self.dDL[1] + self.dDL[2]) + self.dDL[3]) / 3_f64);
                        allpasstemp = (self.alpEL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleL -= (self.aEL[(allpasstemp) as usize] * constallpass);
                        self.aEL[(self.alpEL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpEL = self.alpEL.wrapping_sub(1);
                        if ((self.alpEL < 0) || (self.alpEL > self.delayE)) {
                            self.alpEL = self.delayE;
                        }
                        inputSampleL += (self.aEL[(self.alpEL) as usize]);
                        self.dEL[3] = self.dEL[2];
                        self.dEL[2] = self.dEL[1];
                        self.dEL[1] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dEL[2]) + self.dEL[3]) / 3_f64);
                        allpasstemp = (self.alpFL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleL -= (self.aFL[(allpasstemp) as usize] * constallpass);
                        self.aFL[(self.alpFL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpFL = self.alpFL.wrapping_sub(1);
                        if ((self.alpFL < 0) || (self.alpFL > self.delayF)) {
                            self.alpFL = self.delayF;
                        }
                        inputSampleL += (self.aFL[(self.alpFL) as usize]);
                        self.dFL[3] = self.dFL[2];
                        self.dFL[2] = self.dFL[1];
                        self.dFL[1] = inputSampleL;
                        inputSampleL = (((self.dFL[1] + self.dFL[2]) + self.dFL[3]) / 3_f64);
                        allpasstemp = (self.alpGL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleL -= (self.aGL[(allpasstemp) as usize] * constallpass);
                        self.aGL[(self.alpGL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpGL = self.alpGL.wrapping_sub(1);
                        if ((self.alpGL < 0) || (self.alpGL > self.delayG)) {
                            self.alpGL = self.delayG;
                        }
                        inputSampleL += (self.aGL[(self.alpGL) as usize]);
                        self.dGL[3] = self.dGL[2];
                        self.dGL[2] = self.dGL[1];
                        self.dGL[1] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dGL[2]) + self.dGL[3]) / 3_f64);
                        allpasstemp = (self.alpHL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleL -= (self.aHL[(allpasstemp) as usize] * constallpass);
                        self.aHL[(self.alpHL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpHL = self.alpHL.wrapping_sub(1);
                        if ((self.alpHL < 0) || (self.alpHL > self.delayH)) {
                            self.alpHL = self.delayH;
                        }
                        inputSampleL += (self.aHL[(self.alpHL) as usize]);
                        self.dHL[3] = self.dHL[2];
                        self.dHL[2] = self.dHL[1];
                        self.dHL[1] = inputSampleL;
                        inputSampleL = (((self.dHL[1] + self.dHL[2]) + self.dHL[3]) / 3_f64);
                        allpasstemp = (self.alpIL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleL -= (self.aIL[(allpasstemp) as usize] * constallpass);
                        self.aIL[(self.alpIL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpIL = self.alpIL.wrapping_sub(1);
                        if ((self.alpIL < 0) || (self.alpIL > self.delayI)) {
                            self.alpIL = self.delayI;
                        }
                        inputSampleL += (self.aIL[(self.alpIL) as usize]);
                        self.dIL[3] = self.dIL[2];
                        self.dIL[2] = self.dIL[1];
                        self.dIL[1] = inputSampleL;
                        inputSampleL = (((self.dIL[1] + self.dIL[2]) + self.dIL[3]) / 3_f64);
                        allpasstemp = (self.alpJL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleL -= (self.aJL[(allpasstemp) as usize] * constallpass);
                        self.aJL[(self.alpJL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpJL = self.alpJL.wrapping_sub(1);
                        if ((self.alpJL < 0) || (self.alpJL > self.delayJ)) {
                            self.alpJL = self.delayJ;
                        }
                        inputSampleL += (self.aJL[(self.alpJL) as usize]);
                        self.dJL[3] = self.dJL[2];
                        self.dJL[2] = self.dJL[1];
                        self.dJL[1] = inputSampleL;
                        inputSampleL = (((self.dJL[1] + self.dJL[2]) + self.dJL[3]) / 3_f64);
                        allpasstemp = (self.alpKL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleL -= (self.aKL[(allpasstemp) as usize] * constallpass);
                        self.aKL[(self.alpKL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpKL = self.alpKL.wrapping_sub(1);
                        if ((self.alpKL < 0) || (self.alpKL > self.delayK)) {
                            self.alpKL = self.delayK;
                        }
                        inputSampleL += (self.aKL[(self.alpKL) as usize]);
                        self.dKL[3] = self.dKL[2];
                        self.dKL[2] = self.dKL[1];
                        self.dKL[1] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dKL[2]) + self.dKL[3]) / 3_f64);
                        allpasstemp = (self.alpLL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleL -= (self.aLL[(allpasstemp) as usize] * constallpass);
                        self.aLL[(self.alpLL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpLL = self.alpLL.wrapping_sub(1);
                        if ((self.alpLL < 0) || (self.alpLL > self.delayL)) {
                            self.alpLL = self.delayL;
                        }
                        inputSampleL += (self.aLL[(self.alpLL) as usize]);
                        self.dLL[3] = self.dLL[2];
                        self.dLL[2] = self.dLL[1];
                        self.dLL[1] = inputSampleL;
                        inputSampleL = (((self.dLL[1] + self.dLL[2]) + self.dLL[3]) / 3_f64);
                        allpasstemp = (self.alpML).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleL -= (self.aML[(allpasstemp) as usize] * constallpass);
                        self.aML[(self.alpML) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpML = self.alpML.wrapping_sub(1);
                        if ((self.alpML < 0) || (self.alpML > self.delayM)) {
                            self.alpML = self.delayM;
                        }
                        inputSampleL += (self.aML[(self.alpML) as usize]);
                        self.dML[3] = self.dML[2];
                        self.dML[2] = self.dML[1];
                        self.dML[1] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dML[2]) + self.dML[3]) / 3_f64);
                        allpasstemp = (self.alpNL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleL -= (self.aNL[(allpasstemp) as usize] * constallpass);
                        self.aNL[(self.alpNL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpNL = self.alpNL.wrapping_sub(1);
                        if ((self.alpNL < 0) || (self.alpNL > self.delayN)) {
                            self.alpNL = self.delayN;
                        }
                        inputSampleL += (self.aNL[(self.alpNL) as usize]);
                        self.dNL[3] = self.dNL[2];
                        self.dNL[2] = self.dNL[1];
                        self.dNL[1] = inputSampleL;
                        inputSampleL = (((self.dNL[1] + self.dNL[2]) + self.dNL[3]) / 3_f64);
                        allpasstemp = (self.alpOL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleL -= (self.aOL[(allpasstemp) as usize] * constallpass);
                        self.aOL[(self.alpOL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpOL = self.alpOL.wrapping_sub(1);
                        if ((self.alpOL < 0) || (self.alpOL > self.delayO)) {
                            self.alpOL = self.delayO;
                        }
                        inputSampleL += (self.aOL[(self.alpOL) as usize]);
                        self.dOL[3] = self.dOL[2];
                        self.dOL[2] = self.dOL[1];
                        self.dOL[1] = inputSampleL;
                        inputSampleL = (((self.dOL[1] + self.dOL[2]) + self.dOL[3]) / 3_f64);
                        allpasstemp = (self.alpPL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleL -= (self.aPL[(allpasstemp) as usize] * constallpass);
                        self.aPL[(self.alpPL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpPL = self.alpPL.wrapping_sub(1);
                        if ((self.alpPL < 0) || (self.alpPL > self.delayP)) {
                            self.alpPL = self.delayP;
                        }
                        inputSampleL += (self.aPL[(self.alpPL) as usize]);
                        self.dPL[3] = self.dPL[2];
                        self.dPL[2] = self.dPL[1];
                        self.dPL[1] = inputSampleL;
                        inputSampleL = (((self.dPL[1] + self.dPL[2]) + self.dPL[3]) / 3_f64);
                        allpasstemp = (self.alpQL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleL -= (self.aQL[(allpasstemp) as usize] * constallpass);
                        self.aQL[(self.alpQL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpQL = self.alpQL.wrapping_sub(1);
                        if ((self.alpQL < 0) || (self.alpQL > self.delayQ)) {
                            self.alpQL = self.delayQ;
                        }
                        inputSampleL += (self.aQL[(self.alpQL) as usize]);
                        self.dQL[3] = self.dQL[2];
                        self.dQL[2] = self.dQL[1];
                        self.dQL[1] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dQL[2]) + self.dQL[3]) / 3_f64);
                        allpasstemp = (self.alpRL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleL -= (self.aRL[(allpasstemp) as usize] * constallpass);
                        self.aRL[(self.alpRL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpRL = self.alpRL.wrapping_sub(1);
                        if ((self.alpRL < 0) || (self.alpRL > self.delayR)) {
                            self.alpRL = self.delayR;
                        }
                        inputSampleL += (self.aRL[(self.alpRL) as usize]);
                        self.dRL[3] = self.dRL[2];
                        self.dRL[2] = self.dRL[1];
                        self.dRL[1] = inputSampleL;
                        inputSampleL = (((self.dRL[1] + self.dRL[2]) + self.dRL[3]) / 3_f64);
                        allpasstemp = (self.alpSL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleL -= (self.aSL[(allpasstemp) as usize] * constallpass);
                        self.aSL[(self.alpSL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpSL = self.alpSL.wrapping_sub(1);
                        if ((self.alpSL < 0) || (self.alpSL > self.delayS)) {
                            self.alpSL = self.delayS;
                        }
                        inputSampleL += (self.aSL[(self.alpSL) as usize]);
                        self.dSL[3] = self.dSL[2];
                        self.dSL[2] = self.dSL[1];
                        self.dSL[1] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dSL[2]) + self.dSL[3]) / 3_f64);
                        allpasstemp = (self.alpTL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleL -= (self.aTL[(allpasstemp) as usize] * constallpass);
                        self.aTL[(self.alpTL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpTL = self.alpTL.wrapping_sub(1);
                        if ((self.alpTL < 0) || (self.alpTL > self.delayT)) {
                            self.alpTL = self.delayT;
                        }
                        inputSampleL += (self.aTL[(self.alpTL) as usize]);
                        self.dTL[3] = self.dTL[2];
                        self.dTL[2] = self.dTL[1];
                        self.dTL[1] = inputSampleL;
                        inputSampleL = (((self.dTL[1] + self.dTL[2]) + self.dTL[3]) / 3_f64);
                        allpasstemp = (self.alpUL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleL -= (self.aUL[(allpasstemp) as usize] * constallpass);
                        self.aUL[(self.alpUL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpUL = self.alpUL.wrapping_sub(1);
                        if ((self.alpUL < 0) || (self.alpUL > self.delayU)) {
                            self.alpUL = self.delayU;
                        }
                        inputSampleL += (self.aUL[(self.alpUL) as usize]);
                        self.dUL[3] = self.dUL[2];
                        self.dUL[2] = self.dUL[1];
                        self.dUL[1] = inputSampleL;
                        inputSampleL = (((self.dUL[1] + self.dUL[2]) + self.dUL[3]) / 3_f64);
                        allpasstemp = (self.alpVL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleL -= (self.aVL[(allpasstemp) as usize] * constallpass);
                        self.aVL[(self.alpVL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpVL = self.alpVL.wrapping_sub(1);
                        if ((self.alpVL < 0) || (self.alpVL > self.delayV)) {
                            self.alpVL = self.delayV;
                        }
                        inputSampleL += (self.aVL[(self.alpVL) as usize]);
                        self.dVL[3] = self.dVL[2];
                        self.dVL[2] = self.dVL[1];
                        self.dVL[1] = inputSampleL;
                        inputSampleL = (((self.dVL[1] + self.dVL[2]) + self.dVL[3]) / 3_f64);
                        allpasstemp = (self.alpWL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleL -= (self.aWL[(allpasstemp) as usize] * constallpass);
                        self.aWL[(self.alpWL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpWL = self.alpWL.wrapping_sub(1);
                        if ((self.alpWL < 0) || (self.alpWL > self.delayW)) {
                            self.alpWL = self.delayW;
                        }
                        inputSampleL += (self.aWL[(self.alpWL) as usize]);
                        self.dWL[3] = self.dWL[2];
                        self.dWL[2] = self.dWL[1];
                        self.dWL[1] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dWL[2]) + self.dWL[3]) / 3_f64);
                        allpasstemp = (self.alpXL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleL -= (self.aXL[(allpasstemp) as usize] * constallpass);
                        self.aXL[(self.alpXL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpXL = self.alpXL.wrapping_sub(1);
                        if ((self.alpXL < 0) || (self.alpXL > self.delayX)) {
                            self.alpXL = self.delayX;
                        }
                        inputSampleL += (self.aXL[(self.alpXL) as usize]);
                        self.dXL[3] = self.dXL[2];
                        self.dXL[2] = self.dXL[1];
                        self.dXL[1] = inputSampleL;
                        inputSampleL = (((self.dXL[1] + self.dXL[2]) + self.dXL[3]) / 3_f64);
                        allpasstemp = (self.alpYL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleL -= (self.aYL[(allpasstemp) as usize] * constallpass);
                        self.aYL[(self.alpYL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpYL = self.alpYL.wrapping_sub(1);
                        if ((self.alpYL < 0) || (self.alpYL > self.delayY)) {
                            self.alpYL = self.delayY;
                        }
                        inputSampleL += (self.aYL[(self.alpYL) as usize]);
                        self.dYL[3] = self.dYL[2];
                        self.dYL[2] = self.dYL[1];
                        self.dYL[1] = inputSampleL;
                        inputSampleL = (((self.dYL[1] + self.dYL[2]) + self.dYL[3]) / 3_f64);
                        allpasstemp = (self.alpZL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleL -= (self.aZL[(allpasstemp) as usize] * constallpass);
                        self.aZL[(self.alpZL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpZL = self.alpZL.wrapping_sub(1);
                        if ((self.alpZL < 0) || (self.alpZL > self.delayZ)) {
                            self.alpZL = self.delayZ;
                        }
                        inputSampleL += (self.aZL[(self.alpZL) as usize]);
                        self.dZL[3] = self.dZL[2];
                        self.dZL[2] = self.dZL[1];
                        self.dZL[1] = inputSampleL;
                        inputSampleL = (((self.dZL[1] + self.dZL[2]) + self.dZL[3]) / 3_f64);
                        allpasstemp = (self.outAL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleL -= (self.oAL[(allpasstemp) as usize] * constallpass);
                        self.oAL[(self.outAL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outAL = self.outAL.wrapping_sub(1);
                        if ((self.outAL < 0) || (self.outAL > self.delayA)) {
                            self.outAL = self.delayA;
                        }
                        inputSampleL += (self.oAL[(self.outAL) as usize]);
                        self.dAL[6] = self.dAL[5];
                        self.dAL[5] = self.dAL[4];
                        self.dAL[4] = inputSampleL;
                        inputSampleL = (((self.dAL[4] + self.dAL[5]) + self.dAL[6]) / 3_f64);
                        allpasstemp = (self.outBL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleL -= (self.oBL[(allpasstemp) as usize] * constallpass);
                        self.oBL[(self.outBL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outBL = self.outBL.wrapping_sub(1);
                        if ((self.outBL < 0) || (self.outBL > self.delayB)) {
                            self.outBL = self.delayB;
                        }
                        inputSampleL += (self.oBL[(self.outBL) as usize]);
                        self.dBL[6] = self.dBL[5];
                        self.dBL[5] = self.dBL[4];
                        self.dBL[4] = inputSampleL;
                        inputSampleL = (((self.dBL[4] + self.dBL[5]) + self.dBL[6]) / 3_f64);
                        allpasstemp = (self.outCL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleL -= (self.oCL[(allpasstemp) as usize] * constallpass);
                        self.oCL[(self.outCL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outCL = self.outCL.wrapping_sub(1);
                        if ((self.outCL < 0) || (self.outCL > self.delayC)) {
                            self.outCL = self.delayC;
                        }
                        inputSampleL += (self.oCL[(self.outCL) as usize]);
                        self.dCL[6] = self.dCL[5];
                        self.dCL[5] = self.dCL[4];
                        self.dCL[4] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dCL[5]) + self.dCL[6]) / 3_f64);
                        allpasstemp = (self.outDL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleL -= (self.oDL[(allpasstemp) as usize] * constallpass);
                        self.oDL[(self.outDL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outDL = self.outDL.wrapping_sub(1);
                        if ((self.outDL < 0) || (self.outDL > self.delayD)) {
                            self.outDL = self.delayD;
                        }
                        inputSampleL += (self.oDL[(self.outDL) as usize]);
                        self.dDL[6] = self.dDL[5];
                        self.dDL[5] = self.dDL[4];
                        self.dDL[4] = inputSampleL;
                        inputSampleL = (((self.dDL[4] + self.dDL[5]) + self.dDL[6]) / 3_f64);
                        allpasstemp = (self.outEL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleL -= (self.oEL[(allpasstemp) as usize] * constallpass);
                        self.oEL[(self.outEL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outEL = self.outEL.wrapping_sub(1);
                        if ((self.outEL < 0) || (self.outEL > self.delayE)) {
                            self.outEL = self.delayE;
                        }
                        inputSampleL += (self.oEL[(self.outEL) as usize]);
                        self.dEL[6] = self.dEL[5];
                        self.dEL[5] = self.dEL[4];
                        self.dEL[4] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dEL[5]) + self.dEL[6]) / 3_f64);
                        allpasstemp = (self.outFL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleL -= (self.oFL[(allpasstemp) as usize] * constallpass);
                        self.oFL[(self.outFL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outFL = self.outFL.wrapping_sub(1);
                        if ((self.outFL < 0) || (self.outFL > self.delayF)) {
                            self.outFL = self.delayF;
                        }
                        inputSampleL += (self.oFL[(self.outFL) as usize]);
                        self.dFL[6] = self.dFL[5];
                        self.dFL[5] = self.dFL[4];
                        self.dFL[4] = inputSampleL;
                        inputSampleL = (((self.dFL[4] + self.dFL[5]) + self.dFL[6]) / 3_f64);
                        allpasstemp = (self.outGL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleL -= (self.oGL[(allpasstemp) as usize] * constallpass);
                        self.oGL[(self.outGL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outGL = self.outGL.wrapping_sub(1);
                        if ((self.outGL < 0) || (self.outGL > self.delayG)) {
                            self.outGL = self.delayG;
                        }
                        inputSampleL += (self.oGL[(self.outGL) as usize]);
                        self.dGL[6] = self.dGL[5];
                        self.dGL[5] = self.dGL[4];
                        self.dGL[4] = inputSampleL;
                        inputSampleL = (((self.dGL[4] + self.dGL[5]) + self.dGL[6]) / 3_f64);
                        allpasstemp = (self.outHL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleL -= (self.oHL[(allpasstemp) as usize] * constallpass);
                        self.oHL[(self.outHL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outHL = self.outHL.wrapping_sub(1);
                        if ((self.outHL < 0) || (self.outHL > self.delayH)) {
                            self.outHL = self.delayH;
                        }
                        inputSampleL += (self.oHL[(self.outHL) as usize]);
                        self.dHL[6] = self.dHL[5];
                        self.dHL[5] = self.dHL[4];
                        self.dHL[4] = inputSampleL;
                        inputSampleL = (((self.dHL[4] + self.dHL[5]) + self.dHL[6]) / 3_f64);
                        allpasstemp = (self.outIL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleL -= (self.oIL[(allpasstemp) as usize] * constallpass);
                        self.oIL[(self.outIL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outIL = self.outIL.wrapping_sub(1);
                        if ((self.outIL < 0) || (self.outIL > self.delayI)) {
                            self.outIL = self.delayI;
                        }
                        inputSampleL += (self.oIL[(self.outIL) as usize]);
                        self.dIL[6] = self.dIL[5];
                        self.dIL[5] = self.dIL[4];
                        self.dIL[4] = inputSampleL;
                        inputSampleL = (((self.dIL[4] + self.dIL[5]) + self.dIL[6]) / 3_f64);
                        allpasstemp = (self.outJL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleL -= (self.oJL[(allpasstemp) as usize] * constallpass);
                        self.oJL[(self.outJL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outJL = self.outJL.wrapping_sub(1);
                        if ((self.outJL < 0) || (self.outJL > self.delayJ)) {
                            self.outJL = self.delayJ;
                        }
                        inputSampleL += (self.oJL[(self.outJL) as usize]);
                        self.dJL[6] = self.dJL[5];
                        self.dJL[5] = self.dJL[4];
                        self.dJL[4] = inputSampleL;
                        inputSampleL = (((self.dJL[4] + self.dJL[5]) + self.dJL[6]) / 3_f64);
                        allpasstemp = (self.outKL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleL -= (self.oKL[(allpasstemp) as usize] * constallpass);
                        self.oKL[(self.outKL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outKL = self.outKL.wrapping_sub(1);
                        if ((self.outKL < 0) || (self.outKL > self.delayK)) {
                            self.outKL = self.delayK;
                        }
                        inputSampleL += (self.oKL[(self.outKL) as usize]);
                        self.dKL[6] = self.dKL[5];
                        self.dKL[5] = self.dKL[4];
                        self.dKL[4] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dKL[5]) + self.dKL[6]) / 3_f64);
                        allpasstemp = (self.outLL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleL -= (self.oLL[(allpasstemp) as usize] * constallpass);
                        self.oLL[(self.outLL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outLL = self.outLL.wrapping_sub(1);
                        if ((self.outLL < 0) || (self.outLL > self.delayL)) {
                            self.outLL = self.delayL;
                        }
                        inputSampleL += (self.oLL[(self.outLL) as usize]);
                        self.dLL[6] = self.dLL[5];
                        self.dLL[5] = self.dLL[4];
                        self.dLL[4] = inputSampleL;
                        inputSampleL = (((self.dLL[4] + self.dLL[5]) + self.dLL[6]) / 3_f64);
                        allpasstemp = (self.outML).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleL -= (self.oML[(allpasstemp) as usize] * constallpass);
                        self.oML[(self.outML) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outML = self.outML.wrapping_sub(1);
                        if ((self.outML < 0) || (self.outML > self.delayM)) {
                            self.outML = self.delayM;
                        }
                        inputSampleL += (self.oML[(self.outML) as usize]);
                        self.dML[6] = self.dML[5];
                        self.dML[5] = self.dML[4];
                        self.dML[4] = inputSampleL;
                        inputSampleL = (((self.dML[4] + self.dML[5]) + self.dML[6]) / 3_f64);
                        allpasstemp = (self.outNL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleL -= (self.oNL[(allpasstemp) as usize] * constallpass);
                        self.oNL[(self.outNL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outNL = self.outNL.wrapping_sub(1);
                        if ((self.outNL < 0) || (self.outNL > self.delayN)) {
                            self.outNL = self.delayN;
                        }
                        inputSampleL += (self.oNL[(self.outNL) as usize]);
                        self.dNL[6] = self.dNL[5];
                        self.dNL[5] = self.dNL[4];
                        self.dNL[4] = inputSampleL;
                        inputSampleL = (((self.dNL[4] + self.dNL[5]) + self.dNL[6]) / 3_f64);
                        allpasstemp = (self.outOL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleL -= (self.oOL[(allpasstemp) as usize] * constallpass);
                        self.oOL[(self.outOL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outOL = self.outOL.wrapping_sub(1);
                        if ((self.outOL < 0) || (self.outOL > self.delayO)) {
                            self.outOL = self.delayO;
                        }
                        inputSampleL += (self.oOL[(self.outOL) as usize]);
                        self.dOL[6] = self.dOL[5];
                        self.dOL[5] = self.dOL[4];
                        self.dOL[4] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dOL[5]) + self.dOL[6]) / 3_f64);
                        allpasstemp = (self.outPL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleL -= (self.oPL[(allpasstemp) as usize] * constallpass);
                        self.oPL[(self.outPL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outPL = self.outPL.wrapping_sub(1);
                        if ((self.outPL < 0) || (self.outPL > self.delayP)) {
                            self.outPL = self.delayP;
                        }
                        inputSampleL += (self.oPL[(self.outPL) as usize]);
                        self.dPL[6] = self.dPL[5];
                        self.dPL[5] = self.dPL[4];
                        self.dPL[4] = inputSampleL;
                        inputSampleL = (((self.dPL[4] + self.dPL[5]) + self.dPL[6]) / 3_f64);
                        allpasstemp = (self.outQL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleL -= (self.oQL[(allpasstemp) as usize] * constallpass);
                        self.oQL[(self.outQL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outQL = self.outQL.wrapping_sub(1);
                        if ((self.outQL < 0) || (self.outQL > self.delayQ)) {
                            self.outQL = self.delayQ;
                        }
                        inputSampleL += (self.oQL[(self.outQL) as usize]);
                        self.dQL[6] = self.dQL[5];
                        self.dQL[5] = self.dQL[4];
                        self.dQL[4] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dQL[5]) + self.dQL[6]) / 3_f64);
                        allpasstemp = (self.outRL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleL -= (self.oRL[(allpasstemp) as usize] * constallpass);
                        self.oRL[(self.outRL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outRL = self.outRL.wrapping_sub(1);
                        if ((self.outRL < 0) || (self.outRL > self.delayR)) {
                            self.outRL = self.delayR;
                        }
                        inputSampleL += (self.oRL[(self.outRL) as usize]);
                        self.dRL[6] = self.dRL[5];
                        self.dRL[5] = self.dRL[4];
                        self.dRL[4] = inputSampleL;
                        inputSampleL = (((self.dRL[4] + self.dRL[5]) + self.dRL[6]) / 3_f64);
                        allpasstemp = (self.outSL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleL -= (self.oSL[(allpasstemp) as usize] * constallpass);
                        self.oSL[(self.outSL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outSL = self.outSL.wrapping_sub(1);
                        if ((self.outSL < 0) || (self.outSL > self.delayS)) {
                            self.outSL = self.delayS;
                        }
                        inputSampleL += (self.oSL[(self.outSL) as usize]);
                        self.dSL[6] = self.dSL[5];
                        self.dSL[5] = self.dSL[4];
                        self.dSL[4] = inputSampleL;
                        inputSampleL = (((self.dSL[4] + self.dSL[5]) + self.dSL[6]) / 3_f64);
                        allpasstemp = (self.outTL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleL -= (self.oTL[(allpasstemp) as usize] * constallpass);
                        self.oTL[(self.outTL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outTL = self.outTL.wrapping_sub(1);
                        if ((self.outTL < 0) || (self.outTL > self.delayT)) {
                            self.outTL = self.delayT;
                        }
                        inputSampleL += (self.oTL[(self.outTL) as usize]);
                        self.dTL[6] = self.dTL[5];
                        self.dTL[5] = self.dTL[4];
                        self.dTL[4] = inputSampleL;
                        inputSampleL = (((self.dTL[4] + self.dTL[5]) + self.dTL[6]) / 3_f64);
                        allpasstemp = (self.outUL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleL -= (self.oUL[(allpasstemp) as usize] * constallpass);
                        self.oUL[(self.outUL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outUL = self.outUL.wrapping_sub(1);
                        if ((self.outUL < 0) || (self.outUL > self.delayU)) {
                            self.outUL = self.delayU;
                        }
                        inputSampleL += (self.oUL[(self.outUL) as usize]);
                        self.dUL[6] = self.dUL[5];
                        self.dUL[5] = self.dUL[4];
                        self.dUL[4] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dUL[5]) + self.dUL[6]) / 3_f64);
                        allpasstemp = (self.outVL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleL -= (self.oVL[(allpasstemp) as usize] * constallpass);
                        self.oVL[(self.outVL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outVL = self.outVL.wrapping_sub(1);
                        if ((self.outVL < 0) || (self.outVL > self.delayV)) {
                            self.outVL = self.delayV;
                        }
                        inputSampleL += (self.oVL[(self.outVL) as usize]);
                        self.dVL[6] = self.dVL[5];
                        self.dVL[5] = self.dVL[4];
                        self.dVL[4] = inputSampleL;
                        inputSampleL = (((self.dVL[4] + self.dVL[5]) + self.dVL[6]) / 3_f64);
                        allpasstemp = (self.outWL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleL -= (self.oWL[(allpasstemp) as usize] * constallpass);
                        self.oWL[(self.outWL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outWL = self.outWL.wrapping_sub(1);
                        if ((self.outWL < 0) || (self.outWL > self.delayW)) {
                            self.outWL = self.delayW;
                        }
                        inputSampleL += (self.oWL[(self.outWL) as usize]);
                        self.dWL[6] = self.dWL[5];
                        self.dWL[5] = self.dWL[4];
                        self.dWL[4] = inputSampleL;
                        inputSampleL = (((self.dWL[4] + self.dWL[5]) + self.dWL[6]) / 3_f64);
                        allpasstemp = (self.outXL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleL -= (self.oXL[(allpasstemp) as usize] * constallpass);
                        self.oXL[(self.outXL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outXL = self.outXL.wrapping_sub(1);
                        if ((self.outXL < 0) || (self.outXL > self.delayX)) {
                            self.outXL = self.delayX;
                        }
                        inputSampleL += (self.oXL[(self.outXL) as usize]);
                        self.dXL[6] = self.dXL[5];
                        self.dXL[5] = self.dXL[4];
                        self.dXL[4] = inputSampleL;
                        inputSampleL = (((self.dXL[4] + self.dXL[5]) + self.dXL[6]) / 3_f64);
                        allpasstemp = (self.outYL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleL -= (self.oYL[(allpasstemp) as usize] * constallpass);
                        self.oYL[(self.outYL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outYL = self.outYL.wrapping_sub(1);
                        if ((self.outYL < 0) || (self.outYL > self.delayY)) {
                            self.outYL = self.delayY;
                        }
                        inputSampleL += (self.oYL[(self.outYL) as usize]);
                        self.dYL[6] = self.dYL[5];
                        self.dYL[5] = self.dYL[4];
                        self.dYL[4] = inputSampleL;
                        inputSampleL = (((self.dYL[4] + self.dYL[5]) + self.dYL[6]) / 3_f64);
                        allpasstemp = (self.outZL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleL -= (self.oZL[(allpasstemp) as usize] * constallpass);
                        self.oZL[(self.outZL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outZL = self.outZL.wrapping_sub(1);
                        if ((self.outZL < 0) || (self.outZL > self.delayZ)) {
                            self.outZL = self.delayZ;
                        }
                        inputSampleL += (self.oZL[(self.outZL) as usize]);
                        self.dZL[6] = self.dZL[5];
                        self.dZL[5] = self.dZL[4];
                        self.dZL[4] = inputSampleL;
                        inputSampleL = ((self.dZL[4] + self.dZL[5]) + self.dZL[6]);
                        break 'sw3;
                    }
                    2 => {
                        allpasstemp = (self.alpAL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleL -= (self.aAL[(allpasstemp) as usize] * constallpass);
                        self.aAL[(self.alpAL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpAL = self.alpAL.wrapping_sub(1);
                        if ((self.alpAL < 0) || (self.alpAL > self.delayA)) {
                            self.alpAL = self.delayA;
                        }
                        inputSampleL += (self.aAL[(self.alpAL) as usize]);
                        self.dAL[3] = self.dAL[2];
                        self.dAL[2] = self.dAL[1];
                        self.dAL[1] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dAL[2]) + self.dAL[3]) / 3_f64);
                        allpasstemp = (self.alpBL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleL -= (self.aBL[(allpasstemp) as usize] * constallpass);
                        self.aBL[(self.alpBL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpBL = self.alpBL.wrapping_sub(1);
                        if ((self.alpBL < 0) || (self.alpBL > self.delayB)) {
                            self.alpBL = self.delayB;
                        }
                        inputSampleL += (self.aBL[(self.alpBL) as usize]);
                        self.dBL[3] = self.dBL[2];
                        self.dBL[2] = self.dBL[1];
                        self.dBL[1] = inputSampleL;
                        inputSampleL = (((self.dBL[1] + self.dBL[2]) + self.dBL[3]) / 3_f64);
                        allpasstemp = (self.alpCL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleL -= (self.aCL[(allpasstemp) as usize] * constallpass);
                        self.aCL[(self.alpCL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpCL = self.alpCL.wrapping_sub(1);
                        if ((self.alpCL < 0) || (self.alpCL > self.delayC)) {
                            self.alpCL = self.delayC;
                        }
                        inputSampleL += (self.aCL[(self.alpCL) as usize]);
                        self.dCL[3] = self.dCL[2];
                        self.dCL[2] = self.dCL[1];
                        self.dCL[1] = inputSampleL;
                        inputSampleL = (((self.dCL[1] + self.dCL[2]) + self.dCL[3]) / 3_f64);
                        allpasstemp = (self.alpDL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleL -= (self.aDL[(allpasstemp) as usize] * constallpass);
                        self.aDL[(self.alpDL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpDL = self.alpDL.wrapping_sub(1);
                        if ((self.alpDL < 0) || (self.alpDL > self.delayD)) {
                            self.alpDL = self.delayD;
                        }
                        inputSampleL += (self.aDL[(self.alpDL) as usize]);
                        self.dDL[3] = self.dDL[2];
                        self.dDL[2] = self.dDL[1];
                        self.dDL[1] = inputSampleL;
                        inputSampleL = (((self.dDL[1] + self.dDL[2]) + self.dDL[3]) / 3_f64);
                        allpasstemp = (self.alpEL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleL -= (self.aEL[(allpasstemp) as usize] * constallpass);
                        self.aEL[(self.alpEL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpEL = self.alpEL.wrapping_sub(1);
                        if ((self.alpEL < 0) || (self.alpEL > self.delayE)) {
                            self.alpEL = self.delayE;
                        }
                        inputSampleL += (self.aEL[(self.alpEL) as usize]);
                        self.dEL[3] = self.dEL[2];
                        self.dEL[2] = self.dEL[1];
                        self.dEL[1] = inputSampleL;
                        inputSampleL = (((self.dEL[1] + self.dEL[2]) + self.dEL[3]) / 3_f64);
                        allpasstemp = (self.alpFL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleL -= (self.aFL[(allpasstemp) as usize] * constallpass);
                        self.aFL[(self.alpFL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpFL = self.alpFL.wrapping_sub(1);
                        if ((self.alpFL < 0) || (self.alpFL > self.delayF)) {
                            self.alpFL = self.delayF;
                        }
                        inputSampleL += (self.aFL[(self.alpFL) as usize]);
                        self.dFL[3] = self.dFL[2];
                        self.dFL[2] = self.dFL[1];
                        self.dFL[1] = inputSampleL;
                        inputSampleL = (((self.dFL[1] + self.dFL[2]) + self.dFL[3]) / 3_f64);
                        allpasstemp = (self.alpGL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleL -= (self.aGL[(allpasstemp) as usize] * constallpass);
                        self.aGL[(self.alpGL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpGL = self.alpGL.wrapping_sub(1);
                        if ((self.alpGL < 0) || (self.alpGL > self.delayG)) {
                            self.alpGL = self.delayG;
                        }
                        inputSampleL += (self.aGL[(self.alpGL) as usize]);
                        self.dGL[3] = self.dGL[2];
                        self.dGL[2] = self.dGL[1];
                        self.dGL[1] = inputSampleL;
                        inputSampleL = (((self.dGL[1] + self.dGL[2]) + self.dGL[3]) / 3_f64);
                        allpasstemp = (self.alpHL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleL -= (self.aHL[(allpasstemp) as usize] * constallpass);
                        self.aHL[(self.alpHL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpHL = self.alpHL.wrapping_sub(1);
                        if ((self.alpHL < 0) || (self.alpHL > self.delayH)) {
                            self.alpHL = self.delayH;
                        }
                        inputSampleL += (self.aHL[(self.alpHL) as usize]);
                        self.dHL[3] = self.dHL[2];
                        self.dHL[2] = self.dHL[1];
                        self.dHL[1] = inputSampleL;
                        inputSampleL = (((self.dHL[1] + self.dHL[2]) + self.dHL[3]) / 3_f64);
                        allpasstemp = (self.alpIL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleL -= (self.aIL[(allpasstemp) as usize] * constallpass);
                        self.aIL[(self.alpIL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpIL = self.alpIL.wrapping_sub(1);
                        if ((self.alpIL < 0) || (self.alpIL > self.delayI)) {
                            self.alpIL = self.delayI;
                        }
                        inputSampleL += (self.aIL[(self.alpIL) as usize]);
                        self.dIL[3] = self.dIL[2];
                        self.dIL[2] = self.dIL[1];
                        self.dIL[1] = inputSampleL;
                        inputSampleL = (((self.dIL[1] + self.dIL[2]) + self.dIL[3]) / 3_f64);
                        allpasstemp = (self.alpJL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleL -= (self.aJL[(allpasstemp) as usize] * constallpass);
                        self.aJL[(self.alpJL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpJL = self.alpJL.wrapping_sub(1);
                        if ((self.alpJL < 0) || (self.alpJL > self.delayJ)) {
                            self.alpJL = self.delayJ;
                        }
                        inputSampleL += (self.aJL[(self.alpJL) as usize]);
                        self.dJL[3] = self.dJL[2];
                        self.dJL[2] = self.dJL[1];
                        self.dJL[1] = inputSampleL;
                        inputSampleL = (((self.dJL[1] + self.dJL[2]) + self.dJL[3]) / 3_f64);
                        allpasstemp = (self.alpKL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleL -= (self.aKL[(allpasstemp) as usize] * constallpass);
                        self.aKL[(self.alpKL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpKL = self.alpKL.wrapping_sub(1);
                        if ((self.alpKL < 0) || (self.alpKL > self.delayK)) {
                            self.alpKL = self.delayK;
                        }
                        inputSampleL += (self.aKL[(self.alpKL) as usize]);
                        self.dKL[3] = self.dKL[2];
                        self.dKL[2] = self.dKL[1];
                        self.dKL[1] = inputSampleL;
                        inputSampleL = (((self.dKL[1] + self.dKL[2]) + self.dKL[3]) / 3_f64);
                        allpasstemp = (self.alpLL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleL -= (self.aLL[(allpasstemp) as usize] * constallpass);
                        self.aLL[(self.alpLL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpLL = self.alpLL.wrapping_sub(1);
                        if ((self.alpLL < 0) || (self.alpLL > self.delayL)) {
                            self.alpLL = self.delayL;
                        }
                        inputSampleL += (self.aLL[(self.alpLL) as usize]);
                        self.dLL[3] = self.dLL[2];
                        self.dLL[2] = self.dLL[1];
                        self.dLL[1] = inputSampleL;
                        inputSampleL = (((self.dLL[1] + self.dLL[2]) + self.dLL[3]) / 3_f64);
                        allpasstemp = (self.alpML).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleL -= (self.aML[(allpasstemp) as usize] * constallpass);
                        self.aML[(self.alpML) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpML = self.alpML.wrapping_sub(1);
                        if ((self.alpML < 0) || (self.alpML > self.delayM)) {
                            self.alpML = self.delayM;
                        }
                        inputSampleL += (self.aML[(self.alpML) as usize]);
                        self.dML[3] = self.dML[2];
                        self.dML[2] = self.dML[1];
                        self.dML[1] = inputSampleL;
                        inputSampleL = (((self.dML[1] + self.dML[2]) + self.dML[3]) / 3_f64);
                        allpasstemp = (self.alpNL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleL -= (self.aNL[(allpasstemp) as usize] * constallpass);
                        self.aNL[(self.alpNL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpNL = self.alpNL.wrapping_sub(1);
                        if ((self.alpNL < 0) || (self.alpNL > self.delayN)) {
                            self.alpNL = self.delayN;
                        }
                        inputSampleL += (self.aNL[(self.alpNL) as usize]);
                        self.dNL[3] = self.dNL[2];
                        self.dNL[2] = self.dNL[1];
                        self.dNL[1] = inputSampleL;
                        inputSampleL = (((self.dNL[1] + self.dNL[2]) + self.dNL[3]) / 3_f64);
                        allpasstemp = (self.alpOL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleL -= (self.aOL[(allpasstemp) as usize] * constallpass);
                        self.aOL[(self.alpOL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpOL = self.alpOL.wrapping_sub(1);
                        if ((self.alpOL < 0) || (self.alpOL > self.delayO)) {
                            self.alpOL = self.delayO;
                        }
                        inputSampleL += (self.aOL[(self.alpOL) as usize]);
                        self.dOL[3] = self.dOL[2];
                        self.dOL[2] = self.dOL[1];
                        self.dOL[1] = inputSampleL;
                        inputSampleL = (((self.dOL[1] + self.dOL[2]) + self.dOL[3]) / 3_f64);
                        allpasstemp = (self.alpPL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleL -= (self.aPL[(allpasstemp) as usize] * constallpass);
                        self.aPL[(self.alpPL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpPL = self.alpPL.wrapping_sub(1);
                        if ((self.alpPL < 0) || (self.alpPL > self.delayP)) {
                            self.alpPL = self.delayP;
                        }
                        inputSampleL += (self.aPL[(self.alpPL) as usize]);
                        self.dPL[3] = self.dPL[2];
                        self.dPL[2] = self.dPL[1];
                        self.dPL[1] = inputSampleL;
                        inputSampleL = (((self.dPL[1] + self.dPL[2]) + self.dPL[3]) / 3_f64);
                        allpasstemp = (self.alpQL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleL -= (self.aQL[(allpasstemp) as usize] * constallpass);
                        self.aQL[(self.alpQL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpQL = self.alpQL.wrapping_sub(1);
                        if ((self.alpQL < 0) || (self.alpQL > self.delayQ)) {
                            self.alpQL = self.delayQ;
                        }
                        inputSampleL += (self.aQL[(self.alpQL) as usize]);
                        self.dQL[3] = self.dQL[2];
                        self.dQL[2] = self.dQL[1];
                        self.dQL[1] = inputSampleL;
                        inputSampleL = (((self.dQL[1] + self.dQL[2]) + self.dQL[3]) / 3_f64);
                        allpasstemp = (self.alpRL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleL -= (self.aRL[(allpasstemp) as usize] * constallpass);
                        self.aRL[(self.alpRL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpRL = self.alpRL.wrapping_sub(1);
                        if ((self.alpRL < 0) || (self.alpRL > self.delayR)) {
                            self.alpRL = self.delayR;
                        }
                        inputSampleL += (self.aRL[(self.alpRL) as usize]);
                        self.dRL[3] = self.dRL[2];
                        self.dRL[2] = self.dRL[1];
                        self.dRL[1] = inputSampleL;
                        inputSampleL = (((self.dRL[1] + self.dRL[2]) + self.dRL[3]) / 3_f64);
                        allpasstemp = (self.alpSL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleL -= (self.aSL[(allpasstemp) as usize] * constallpass);
                        self.aSL[(self.alpSL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpSL = self.alpSL.wrapping_sub(1);
                        if ((self.alpSL < 0) || (self.alpSL > self.delayS)) {
                            self.alpSL = self.delayS;
                        }
                        inputSampleL += (self.aSL[(self.alpSL) as usize]);
                        self.dSL[3] = self.dSL[2];
                        self.dSL[2] = self.dSL[1];
                        self.dSL[1] = inputSampleL;
                        inputSampleL = (((self.dSL[1] + self.dSL[2]) + self.dSL[3]) / 3_f64);
                        allpasstemp = (self.alpTL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleL -= (self.aTL[(allpasstemp) as usize] * constallpass);
                        self.aTL[(self.alpTL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpTL = self.alpTL.wrapping_sub(1);
                        if ((self.alpTL < 0) || (self.alpTL > self.delayT)) {
                            self.alpTL = self.delayT;
                        }
                        inputSampleL += (self.aTL[(self.alpTL) as usize]);
                        self.dTL[3] = self.dTL[2];
                        self.dTL[2] = self.dTL[1];
                        self.dTL[1] = inputSampleL;
                        inputSampleL = (((self.dTL[1] + self.dTL[2]) + self.dTL[3]) / 3_f64);
                        allpasstemp = (self.alpUL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleL -= (self.aUL[(allpasstemp) as usize] * constallpass);
                        self.aUL[(self.alpUL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpUL = self.alpUL.wrapping_sub(1);
                        if ((self.alpUL < 0) || (self.alpUL > self.delayU)) {
                            self.alpUL = self.delayU;
                        }
                        inputSampleL += (self.aUL[(self.alpUL) as usize]);
                        self.dUL[3] = self.dUL[2];
                        self.dUL[2] = self.dUL[1];
                        self.dUL[1] = inputSampleL;
                        inputSampleL = (((self.dUL[1] + self.dUL[2]) + self.dUL[3]) / 3_f64);
                        allpasstemp = (self.alpVL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleL -= (self.aVL[(allpasstemp) as usize] * constallpass);
                        self.aVL[(self.alpVL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpVL = self.alpVL.wrapping_sub(1);
                        if ((self.alpVL < 0) || (self.alpVL > self.delayV)) {
                            self.alpVL = self.delayV;
                        }
                        inputSampleL += (self.aVL[(self.alpVL) as usize]);
                        self.dVL[3] = self.dVL[2];
                        self.dVL[2] = self.dVL[1];
                        self.dVL[1] = inputSampleL;
                        inputSampleL = (((self.dVL[1] + self.dVL[2]) + self.dVL[3]) / 3_f64);
                        allpasstemp = (self.alpWL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleL -= (self.aWL[(allpasstemp) as usize] * constallpass);
                        self.aWL[(self.alpWL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpWL = self.alpWL.wrapping_sub(1);
                        if ((self.alpWL < 0) || (self.alpWL > self.delayW)) {
                            self.alpWL = self.delayW;
                        }
                        inputSampleL += (self.aWL[(self.alpWL) as usize]);
                        self.dWL[3] = self.dWL[2];
                        self.dWL[2] = self.dWL[1];
                        self.dWL[1] = inputSampleL;
                        inputSampleL = (((self.dWL[1] + self.dWL[2]) + self.dWL[3]) / 3_f64);
                        allpasstemp = (self.alpXL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleL -= (self.aXL[(allpasstemp) as usize] * constallpass);
                        self.aXL[(self.alpXL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpXL = self.alpXL.wrapping_sub(1);
                        if ((self.alpXL < 0) || (self.alpXL > self.delayX)) {
                            self.alpXL = self.delayX;
                        }
                        inputSampleL += (self.aXL[(self.alpXL) as usize]);
                        self.dXL[3] = self.dXL[2];
                        self.dXL[2] = self.dXL[1];
                        self.dXL[1] = inputSampleL;
                        inputSampleL = (((self.dXL[1] + self.dXL[2]) + self.dXL[3]) / 3_f64);
                        allpasstemp = (self.alpYL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleL -= (self.aYL[(allpasstemp) as usize] * constallpass);
                        self.aYL[(self.alpYL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpYL = self.alpYL.wrapping_sub(1);
                        if ((self.alpYL < 0) || (self.alpYL > self.delayY)) {
                            self.alpYL = self.delayY;
                        }
                        inputSampleL += (self.aYL[(self.alpYL) as usize]);
                        self.dYL[3] = self.dYL[2];
                        self.dYL[2] = self.dYL[1];
                        self.dYL[1] = inputSampleL;
                        inputSampleL = (((self.dYL[1] + self.dYL[2]) + self.dYL[3]) / 3_f64);
                        allpasstemp = (self.alpZL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleL -= (self.aZL[(allpasstemp) as usize] * constallpass);
                        self.aZL[(self.alpZL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpZL = self.alpZL.wrapping_sub(1);
                        if ((self.alpZL < 0) || (self.alpZL > self.delayZ)) {
                            self.alpZL = self.delayZ;
                        }
                        inputSampleL += (self.aZL[(self.alpZL) as usize]);
                        self.dZL[3] = self.dZL[2];
                        self.dZL[2] = self.dZL[1];
                        self.dZL[1] = inputSampleL;
                        inputSampleL = (((self.dZL[1] + self.dZL[2]) + self.dZL[3]) / 3_f64);
                        allpasstemp = (self.outAL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleL -= (self.oAL[(allpasstemp) as usize] * constallpass);
                        self.oAL[(self.outAL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outAL = self.outAL.wrapping_sub(1);
                        if ((self.outAL < 0) || (self.outAL > self.delayA)) {
                            self.outAL = self.delayA;
                        }
                        inputSampleL += (self.oAL[(self.outAL) as usize]);
                        self.dAL[6] = self.dAL[5];
                        self.dAL[5] = self.dAL[4];
                        self.dAL[4] = inputSampleL;
                        inputSampleL = (((self.dYL[1] + self.dAL[5]) + self.dAL[6]) / 3_f64);
                        allpasstemp = (self.outBL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleL -= (self.oBL[(allpasstemp) as usize] * constallpass);
                        self.oBL[(self.outBL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outBL = self.outBL.wrapping_sub(1);
                        if ((self.outBL < 0) || (self.outBL > self.delayB)) {
                            self.outBL = self.delayB;
                        }
                        inputSampleL += (self.oBL[(self.outBL) as usize]);
                        self.dBL[6] = self.dBL[5];
                        self.dBL[5] = self.dBL[4];
                        self.dBL[4] = inputSampleL;
                        inputSampleL = (((self.dXL[1] + self.dBL[5]) + self.dBL[6]) / 3_f64);
                        allpasstemp = (self.outCL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleL -= (self.oCL[(allpasstemp) as usize] * constallpass);
                        self.oCL[(self.outCL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outCL = self.outCL.wrapping_sub(1);
                        if ((self.outCL < 0) || (self.outCL > self.delayC)) {
                            self.outCL = self.delayC;
                        }
                        inputSampleL += (self.oCL[(self.outCL) as usize]);
                        self.dCL[6] = self.dCL[5];
                        self.dCL[5] = self.dCL[4];
                        self.dCL[4] = inputSampleL;
                        inputSampleL = (((self.dWL[1] + self.dCL[5]) + self.dCL[6]) / 3_f64);
                        allpasstemp = (self.outDL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleL -= (self.oDL[(allpasstemp) as usize] * constallpass);
                        self.oDL[(self.outDL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outDL = self.outDL.wrapping_sub(1);
                        if ((self.outDL < 0) || (self.outDL > self.delayD)) {
                            self.outDL = self.delayD;
                        }
                        inputSampleL += (self.oDL[(self.outDL) as usize]);
                        self.dDL[6] = self.dDL[5];
                        self.dDL[5] = self.dDL[4];
                        self.dDL[4] = inputSampleL;
                        inputSampleL = (((self.dVL[1] + self.dDL[5]) + self.dDL[6]) / 3_f64);
                        allpasstemp = (self.outEL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleL -= (self.oEL[(allpasstemp) as usize] * constallpass);
                        self.oEL[(self.outEL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outEL = self.outEL.wrapping_sub(1);
                        if ((self.outEL < 0) || (self.outEL > self.delayE)) {
                            self.outEL = self.delayE;
                        }
                        inputSampleL += (self.oEL[(self.outEL) as usize]);
                        self.dEL[6] = self.dEL[5];
                        self.dEL[5] = self.dEL[4];
                        self.dEL[4] = inputSampleL;
                        inputSampleL = (((self.dUL[1] + self.dEL[5]) + self.dEL[6]) / 3_f64);
                        allpasstemp = (self.outFL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleL -= (self.oFL[(allpasstemp) as usize] * constallpass);
                        self.oFL[(self.outFL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outFL = self.outFL.wrapping_sub(1);
                        if ((self.outFL < 0) || (self.outFL > self.delayF)) {
                            self.outFL = self.delayF;
                        }
                        inputSampleL += (self.oFL[(self.outFL) as usize]);
                        self.dFL[6] = self.dFL[5];
                        self.dFL[5] = self.dFL[4];
                        self.dFL[4] = inputSampleL;
                        inputSampleL = (((self.dTL[1] + self.dFL[5]) + self.dFL[6]) / 3_f64);
                        allpasstemp = (self.outGL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleL -= (self.oGL[(allpasstemp) as usize] * constallpass);
                        self.oGL[(self.outGL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outGL = self.outGL.wrapping_sub(1);
                        if ((self.outGL < 0) || (self.outGL > self.delayG)) {
                            self.outGL = self.delayG;
                        }
                        inputSampleL += (self.oGL[(self.outGL) as usize]);
                        self.dGL[6] = self.dGL[5];
                        self.dGL[5] = self.dGL[4];
                        self.dGL[4] = inputSampleL;
                        inputSampleL = (((self.dSL[1] + self.dGL[5]) + self.dGL[6]) / 3_f64);
                        allpasstemp = (self.outHL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleL -= (self.oHL[(allpasstemp) as usize] * constallpass);
                        self.oHL[(self.outHL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outHL = self.outHL.wrapping_sub(1);
                        if ((self.outHL < 0) || (self.outHL > self.delayH)) {
                            self.outHL = self.delayH;
                        }
                        inputSampleL += (self.oHL[(self.outHL) as usize]);
                        self.dHL[6] = self.dHL[5];
                        self.dHL[5] = self.dHL[4];
                        self.dHL[4] = inputSampleL;
                        inputSampleL = (((self.dRL[1] + self.dHL[5]) + self.dHL[6]) / 3_f64);
                        allpasstemp = (self.outIL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleL -= (self.oIL[(allpasstemp) as usize] * constallpass);
                        self.oIL[(self.outIL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outIL = self.outIL.wrapping_sub(1);
                        if ((self.outIL < 0) || (self.outIL > self.delayI)) {
                            self.outIL = self.delayI;
                        }
                        inputSampleL += (self.oIL[(self.outIL) as usize]);
                        self.dIL[6] = self.dIL[5];
                        self.dIL[5] = self.dIL[4];
                        self.dIL[4] = inputSampleL;
                        inputSampleL = (((self.dQL[1] + self.dIL[5]) + self.dIL[6]) / 3_f64);
                        allpasstemp = (self.outJL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleL -= (self.oJL[(allpasstemp) as usize] * constallpass);
                        self.oJL[(self.outJL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outJL = self.outJL.wrapping_sub(1);
                        if ((self.outJL < 0) || (self.outJL > self.delayJ)) {
                            self.outJL = self.delayJ;
                        }
                        inputSampleL += (self.oJL[(self.outJL) as usize]);
                        self.dJL[6] = self.dJL[5];
                        self.dJL[5] = self.dJL[4];
                        self.dJL[4] = inputSampleL;
                        inputSampleL = (((self.dPL[1] + self.dJL[5]) + self.dJL[6]) / 3_f64);
                        allpasstemp = (self.outKL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleL -= (self.oKL[(allpasstemp) as usize] * constallpass);
                        self.oKL[(self.outKL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outKL = self.outKL.wrapping_sub(1);
                        if ((self.outKL < 0) || (self.outKL > self.delayK)) {
                            self.outKL = self.delayK;
                        }
                        inputSampleL += (self.oKL[(self.outKL) as usize]);
                        self.dKL[6] = self.dKL[5];
                        self.dKL[5] = self.dKL[4];
                        self.dKL[4] = inputSampleL;
                        inputSampleL = (((self.dOL[1] + self.dKL[5]) + self.dKL[6]) / 3_f64);
                        allpasstemp = (self.outLL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleL -= (self.oLL[(allpasstemp) as usize] * constallpass);
                        self.oLL[(self.outLL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outLL = self.outLL.wrapping_sub(1);
                        if ((self.outLL < 0) || (self.outLL > self.delayL)) {
                            self.outLL = self.delayL;
                        }
                        inputSampleL += (self.oLL[(self.outLL) as usize]);
                        self.dLL[6] = self.dLL[5];
                        self.dLL[5] = self.dLL[4];
                        self.dLL[4] = inputSampleL;
                        inputSampleL = (((self.dNL[1] + self.dLL[5]) + self.dLL[6]) / 3_f64);
                        allpasstemp = (self.outML).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleL -= (self.oML[(allpasstemp) as usize] * constallpass);
                        self.oML[(self.outML) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outML = self.outML.wrapping_sub(1);
                        if ((self.outML < 0) || (self.outML > self.delayM)) {
                            self.outML = self.delayM;
                        }
                        inputSampleL += (self.oML[(self.outML) as usize]);
                        self.dML[6] = self.dML[5];
                        self.dML[5] = self.dML[4];
                        self.dML[4] = inputSampleL;
                        inputSampleL = (((self.dML[1] + self.dML[5]) + self.dML[6]) / 3_f64);
                        allpasstemp = (self.outNL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleL -= (self.oNL[(allpasstemp) as usize] * constallpass);
                        self.oNL[(self.outNL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outNL = self.outNL.wrapping_sub(1);
                        if ((self.outNL < 0) || (self.outNL > self.delayN)) {
                            self.outNL = self.delayN;
                        }
                        inputSampleL += (self.oNL[(self.outNL) as usize]);
                        self.dNL[6] = self.dNL[5];
                        self.dNL[5] = self.dNL[4];
                        self.dNL[4] = inputSampleL;
                        inputSampleL = (((self.dLL[1] + self.dNL[5]) + self.dNL[6]) / 3_f64);
                        allpasstemp = (self.outOL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleL -= (self.oOL[(allpasstemp) as usize] * constallpass);
                        self.oOL[(self.outOL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outOL = self.outOL.wrapping_sub(1);
                        if ((self.outOL < 0) || (self.outOL > self.delayO)) {
                            self.outOL = self.delayO;
                        }
                        inputSampleL += (self.oOL[(self.outOL) as usize]);
                        self.dOL[6] = self.dOL[5];
                        self.dOL[5] = self.dOL[4];
                        self.dOL[4] = inputSampleL;
                        inputSampleL = (((self.dKL[1] + self.dOL[5]) + self.dOL[6]) / 3_f64);
                        allpasstemp = (self.outPL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleL -= (self.oPL[(allpasstemp) as usize] * constallpass);
                        self.oPL[(self.outPL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outPL = self.outPL.wrapping_sub(1);
                        if ((self.outPL < 0) || (self.outPL > self.delayP)) {
                            self.outPL = self.delayP;
                        }
                        inputSampleL += (self.oPL[(self.outPL) as usize]);
                        self.dPL[6] = self.dPL[5];
                        self.dPL[5] = self.dPL[4];
                        self.dPL[4] = inputSampleL;
                        inputSampleL = (((self.dJL[1] + self.dPL[5]) + self.dPL[6]) / 3_f64);
                        allpasstemp = (self.outQL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleL -= (self.oQL[(allpasstemp) as usize] * constallpass);
                        self.oQL[(self.outQL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outQL = self.outQL.wrapping_sub(1);
                        if ((self.outQL < 0) || (self.outQL > self.delayQ)) {
                            self.outQL = self.delayQ;
                        }
                        inputSampleL += (self.oQL[(self.outQL) as usize]);
                        self.dQL[6] = self.dQL[5];
                        self.dQL[5] = self.dQL[4];
                        self.dQL[4] = inputSampleL;
                        inputSampleL = (((self.dIL[1] + self.dQL[5]) + self.dQL[6]) / 3_f64);
                        allpasstemp = (self.outRL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleL -= (self.oRL[(allpasstemp) as usize] * constallpass);
                        self.oRL[(self.outRL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outRL = self.outRL.wrapping_sub(1);
                        if ((self.outRL < 0) || (self.outRL > self.delayR)) {
                            self.outRL = self.delayR;
                        }
                        inputSampleL += (self.oRL[(self.outRL) as usize]);
                        self.dRL[6] = self.dRL[5];
                        self.dRL[5] = self.dRL[4];
                        self.dRL[4] = inputSampleL;
                        inputSampleL = (((self.dHL[1] + self.dRL[5]) + self.dRL[6]) / 3_f64);
                        allpasstemp = (self.outSL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleL -= (self.oSL[(allpasstemp) as usize] * constallpass);
                        self.oSL[(self.outSL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outSL = self.outSL.wrapping_sub(1);
                        if ((self.outSL < 0) || (self.outSL > self.delayS)) {
                            self.outSL = self.delayS;
                        }
                        inputSampleL += (self.oSL[(self.outSL) as usize]);
                        self.dSL[6] = self.dSL[5];
                        self.dSL[5] = self.dSL[4];
                        self.dSL[4] = inputSampleL;
                        inputSampleL = (((self.dGL[1] + self.dSL[5]) + self.dSL[6]) / 3_f64);
                        allpasstemp = (self.outTL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleL -= (self.oTL[(allpasstemp) as usize] * constallpass);
                        self.oTL[(self.outTL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outTL = self.outTL.wrapping_sub(1);
                        if ((self.outTL < 0) || (self.outTL > self.delayT)) {
                            self.outTL = self.delayT;
                        }
                        inputSampleL += (self.oTL[(self.outTL) as usize]);
                        self.dTL[6] = self.dTL[5];
                        self.dTL[5] = self.dTL[4];
                        self.dTL[4] = inputSampleL;
                        inputSampleL = (((self.dFL[1] + self.dTL[5]) + self.dTL[6]) / 3_f64);
                        allpasstemp = (self.outUL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleL -= (self.oUL[(allpasstemp) as usize] * constallpass);
                        self.oUL[(self.outUL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outUL = self.outUL.wrapping_sub(1);
                        if ((self.outUL < 0) || (self.outUL > self.delayU)) {
                            self.outUL = self.delayU;
                        }
                        inputSampleL += (self.oUL[(self.outUL) as usize]);
                        self.dUL[6] = self.dUL[5];
                        self.dUL[5] = self.dUL[4];
                        self.dUL[4] = inputSampleL;
                        inputSampleL = (((self.dEL[1] + self.dUL[5]) + self.dUL[6]) / 3_f64);
                        allpasstemp = (self.outVL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleL -= (self.oVL[(allpasstemp) as usize] * constallpass);
                        self.oVL[(self.outVL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outVL = self.outVL.wrapping_sub(1);
                        if ((self.outVL < 0) || (self.outVL > self.delayV)) {
                            self.outVL = self.delayV;
                        }
                        inputSampleL += (self.oVL[(self.outVL) as usize]);
                        self.dVL[6] = self.dVL[5];
                        self.dVL[5] = self.dVL[4];
                        self.dVL[4] = inputSampleL;
                        inputSampleL = (((self.dDL[1] + self.dVL[5]) + self.dVL[6]) / 3_f64);
                        allpasstemp = (self.outWL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleL -= (self.oWL[(allpasstemp) as usize] * constallpass);
                        self.oWL[(self.outWL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outWL = self.outWL.wrapping_sub(1);
                        if ((self.outWL < 0) || (self.outWL > self.delayW)) {
                            self.outWL = self.delayW;
                        }
                        inputSampleL += (self.oWL[(self.outWL) as usize]);
                        self.dWL[6] = self.dWL[5];
                        self.dWL[5] = self.dWL[4];
                        self.dWL[4] = inputSampleL;
                        inputSampleL = (((self.dCL[1] + self.dWL[5]) + self.dWL[6]) / 3_f64);
                        allpasstemp = (self.outXL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleL -= (self.oXL[(allpasstemp) as usize] * constallpass);
                        self.oXL[(self.outXL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outXL = self.outXL.wrapping_sub(1);
                        if ((self.outXL < 0) || (self.outXL > self.delayX)) {
                            self.outXL = self.delayX;
                        }
                        inputSampleL += (self.oXL[(self.outXL) as usize]);
                        self.dXL[6] = self.dXL[5];
                        self.dXL[5] = self.dXL[4];
                        self.dXL[4] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dXL[5]) + self.dXL[6]) / 3_f64);
                        allpasstemp = (self.outYL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleL -= (self.oYL[(allpasstemp) as usize] * constallpass);
                        self.oYL[(self.outYL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outYL = self.outYL.wrapping_sub(1);
                        if ((self.outYL < 0) || (self.outYL > self.delayY)) {
                            self.outYL = self.delayY;
                        }
                        inputSampleL += (self.oYL[(self.outYL) as usize]);
                        self.dYL[6] = self.dYL[5];
                        self.dYL[5] = self.dYL[4];
                        self.dYL[4] = inputSampleL;
                        inputSampleL = (((self.dBL[1] + self.dYL[5]) + self.dYL[6]) / 3_f64);
                        allpasstemp = (self.outZL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleL -= (self.oZL[(allpasstemp) as usize] * constallpass);
                        self.oZL[(self.outZL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outZL = self.outZL.wrapping_sub(1);
                        if ((self.outZL < 0) || (self.outZL > self.delayZ)) {
                            self.outZL = self.delayZ;
                        }
                        inputSampleL += (self.oZL[(self.outZL) as usize]);
                        self.dZL[6] = self.dZL[5];
                        self.dZL[5] = self.dZL[4];
                        self.dZL[4] = inputSampleL;
                        inputSampleL = (self.dZL[5] + self.dZL[6]);
                        break 'sw3;
                    }
                    3 => {
                        allpasstemp = (self.alpAL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleL -= (self.aAL[(allpasstemp) as usize] * constallpass);
                        self.aAL[(self.alpAL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpAL = self.alpAL.wrapping_sub(1);
                        if ((self.alpAL < 0) || (self.alpAL > self.delayA)) {
                            self.alpAL = self.delayA;
                        }
                        inputSampleL += (self.aAL[(self.alpAL) as usize]);
                        self.dAL[2] = self.dAL[1];
                        self.dAL[1] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dAL[2]) / 2_f64);
                        allpasstemp = (self.alpBL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleL -= (self.aBL[(allpasstemp) as usize] * constallpass);
                        self.aBL[(self.alpBL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpBL = self.alpBL.wrapping_sub(1);
                        if ((self.alpBL < 0) || (self.alpBL > self.delayB)) {
                            self.alpBL = self.delayB;
                        }
                        inputSampleL += (self.aBL[(self.alpBL) as usize]);
                        self.dBL[2] = self.dBL[1];
                        self.dBL[1] = inputSampleL;
                        inputSampleL = ((self.dBL[1] + self.dBL[2]) / 2_f64);
                        allpasstemp = (self.alpCL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleL -= (self.aCL[(allpasstemp) as usize] * constallpass);
                        self.aCL[(self.alpCL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpCL = self.alpCL.wrapping_sub(1);
                        if ((self.alpCL < 0) || (self.alpCL > self.delayC)) {
                            self.alpCL = self.delayC;
                        }
                        inputSampleL += (self.aCL[(self.alpCL) as usize]);
                        self.dCL[2] = self.dCL[1];
                        self.dCL[1] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dCL[2]) / 2_f64);
                        allpasstemp = (self.alpDL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleL -= (self.aDL[(allpasstemp) as usize] * constallpass);
                        self.aDL[(self.alpDL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpDL = self.alpDL.wrapping_sub(1);
                        if ((self.alpDL < 0) || (self.alpDL > self.delayD)) {
                            self.alpDL = self.delayD;
                        }
                        inputSampleL += (self.aDL[(self.alpDL) as usize]);
                        self.dDL[2] = self.dDL[1];
                        self.dDL[1] = inputSampleL;
                        inputSampleL = ((self.dDL[1] + self.dDL[2]) / 2_f64);
                        allpasstemp = (self.alpEL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleL -= (self.aEL[(allpasstemp) as usize] * constallpass);
                        self.aEL[(self.alpEL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpEL = self.alpEL.wrapping_sub(1);
                        if ((self.alpEL < 0) || (self.alpEL > self.delayE)) {
                            self.alpEL = self.delayE;
                        }
                        inputSampleL += (self.aEL[(self.alpEL) as usize]);
                        self.dEL[2] = self.dEL[1];
                        self.dEL[1] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dEL[2]) / 2_f64);
                        allpasstemp = (self.alpFL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleL -= (self.aFL[(allpasstemp) as usize] * constallpass);
                        self.aFL[(self.alpFL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpFL = self.alpFL.wrapping_sub(1);
                        if ((self.alpFL < 0) || (self.alpFL > self.delayF)) {
                            self.alpFL = self.delayF;
                        }
                        inputSampleL += (self.aFL[(self.alpFL) as usize]);
                        self.dFL[2] = self.dFL[1];
                        self.dFL[1] = inputSampleL;
                        inputSampleL = ((self.dFL[1] + self.dFL[2]) / 2_f64);
                        allpasstemp = (self.alpGL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleL -= (self.aGL[(allpasstemp) as usize] * constallpass);
                        self.aGL[(self.alpGL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpGL = self.alpGL.wrapping_sub(1);
                        if ((self.alpGL < 0) || (self.alpGL > self.delayG)) {
                            self.alpGL = self.delayG;
                        }
                        inputSampleL += (self.aGL[(self.alpGL) as usize]);
                        self.dGL[2] = self.dGL[1];
                        self.dGL[1] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dGL[2]) / 2_f64);
                        allpasstemp = (self.alpHL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleL -= (self.aHL[(allpasstemp) as usize] * constallpass);
                        self.aHL[(self.alpHL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpHL = self.alpHL.wrapping_sub(1);
                        if ((self.alpHL < 0) || (self.alpHL > self.delayH)) {
                            self.alpHL = self.delayH;
                        }
                        inputSampleL += (self.aHL[(self.alpHL) as usize]);
                        self.dHL[2] = self.dHL[1];
                        self.dHL[1] = inputSampleL;
                        inputSampleL = ((self.dHL[1] + self.dHL[2]) / 2_f64);
                        allpasstemp = (self.alpIL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleL -= (self.aIL[(allpasstemp) as usize] * constallpass);
                        self.aIL[(self.alpIL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpIL = self.alpIL.wrapping_sub(1);
                        if ((self.alpIL < 0) || (self.alpIL > self.delayI)) {
                            self.alpIL = self.delayI;
                        }
                        inputSampleL += (self.aIL[(self.alpIL) as usize]);
                        self.dIL[2] = self.dIL[1];
                        self.dIL[1] = inputSampleL;
                        inputSampleL = ((self.dIL[1] + self.dIL[2]) / 2_f64);
                        allpasstemp = (self.alpJL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleL -= (self.aJL[(allpasstemp) as usize] * constallpass);
                        self.aJL[(self.alpJL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpJL = self.alpJL.wrapping_sub(1);
                        if ((self.alpJL < 0) || (self.alpJL > self.delayJ)) {
                            self.alpJL = self.delayJ;
                        }
                        inputSampleL += (self.aJL[(self.alpJL) as usize]);
                        self.dJL[2] = self.dJL[1];
                        self.dJL[1] = inputSampleL;
                        inputSampleL = ((self.dJL[1] + self.dJL[2]) / 2_f64);
                        allpasstemp = (self.alpKL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleL -= (self.aKL[(allpasstemp) as usize] * constallpass);
                        self.aKL[(self.alpKL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpKL = self.alpKL.wrapping_sub(1);
                        if ((self.alpKL < 0) || (self.alpKL > self.delayK)) {
                            self.alpKL = self.delayK;
                        }
                        inputSampleL += (self.aKL[(self.alpKL) as usize]);
                        self.dKL[2] = self.dKL[1];
                        self.dKL[1] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dKL[2]) / 2_f64);
                        allpasstemp = (self.alpLL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleL -= (self.aLL[(allpasstemp) as usize] * constallpass);
                        self.aLL[(self.alpLL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpLL = self.alpLL.wrapping_sub(1);
                        if ((self.alpLL < 0) || (self.alpLL > self.delayL)) {
                            self.alpLL = self.delayL;
                        }
                        inputSampleL += (self.aLL[(self.alpLL) as usize]);
                        self.dLL[2] = self.dLL[1];
                        self.dLL[1] = inputSampleL;
                        inputSampleL = ((self.dLL[1] + self.dLL[2]) / 2_f64);
                        allpasstemp = (self.alpML).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleL -= (self.aML[(allpasstemp) as usize] * constallpass);
                        self.aML[(self.alpML) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpML = self.alpML.wrapping_sub(1);
                        if ((self.alpML < 0) || (self.alpML > self.delayM)) {
                            self.alpML = self.delayM;
                        }
                        inputSampleL += (self.aML[(self.alpML) as usize]);
                        self.dML[2] = self.dML[1];
                        self.dML[1] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dML[2]) / 2_f64);
                        allpasstemp = (self.alpNL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleL -= (self.aNL[(allpasstemp) as usize] * constallpass);
                        self.aNL[(self.alpNL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpNL = self.alpNL.wrapping_sub(1);
                        if ((self.alpNL < 0) || (self.alpNL > self.delayN)) {
                            self.alpNL = self.delayN;
                        }
                        inputSampleL += (self.aNL[(self.alpNL) as usize]);
                        self.dNL[2] = self.dNL[1];
                        self.dNL[1] = inputSampleL;
                        inputSampleL = ((self.dNL[1] + self.dNL[2]) / 2_f64);
                        allpasstemp = (self.alpOL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleL -= (self.aOL[(allpasstemp) as usize] * constallpass);
                        self.aOL[(self.alpOL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpOL = self.alpOL.wrapping_sub(1);
                        if ((self.alpOL < 0) || (self.alpOL > self.delayO)) {
                            self.alpOL = self.delayO;
                        }
                        inputSampleL += (self.aOL[(self.alpOL) as usize]);
                        self.dOL[2] = self.dOL[1];
                        self.dOL[1] = inputSampleL;
                        inputSampleL = ((self.dOL[1] + self.dOL[2]) / 2_f64);
                        allpasstemp = (self.alpPL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleL -= (self.aPL[(allpasstemp) as usize] * constallpass);
                        self.aPL[(self.alpPL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpPL = self.alpPL.wrapping_sub(1);
                        if ((self.alpPL < 0) || (self.alpPL > self.delayP)) {
                            self.alpPL = self.delayP;
                        }
                        inputSampleL += (self.aPL[(self.alpPL) as usize]);
                        self.dPL[2] = self.dPL[1];
                        self.dPL[1] = inputSampleL;
                        inputSampleL = ((self.dPL[1] + self.dPL[2]) / 2_f64);
                        allpasstemp = (self.alpQL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleL -= (self.aQL[(allpasstemp) as usize] * constallpass);
                        self.aQL[(self.alpQL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpQL = self.alpQL.wrapping_sub(1);
                        if ((self.alpQL < 0) || (self.alpQL > self.delayQ)) {
                            self.alpQL = self.delayQ;
                        }
                        inputSampleL += (self.aQL[(self.alpQL) as usize]);
                        self.dQL[2] = self.dQL[1];
                        self.dQL[1] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dQL[2]) / 2_f64);
                        allpasstemp = (self.alpRL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleL -= (self.aRL[(allpasstemp) as usize] * constallpass);
                        self.aRL[(self.alpRL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpRL = self.alpRL.wrapping_sub(1);
                        if ((self.alpRL < 0) || (self.alpRL > self.delayR)) {
                            self.alpRL = self.delayR;
                        }
                        inputSampleL += (self.aRL[(self.alpRL) as usize]);
                        self.dRL[2] = self.dRL[1];
                        self.dRL[1] = inputSampleL;
                        inputSampleL = ((self.dRL[1] + self.dRL[2]) / 2_f64);
                        allpasstemp = (self.alpSL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleL -= (self.aSL[(allpasstemp) as usize] * constallpass);
                        self.aSL[(self.alpSL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpSL = self.alpSL.wrapping_sub(1);
                        if ((self.alpSL < 0) || (self.alpSL > self.delayS)) {
                            self.alpSL = self.delayS;
                        }
                        inputSampleL += (self.aSL[(self.alpSL) as usize]);
                        self.dSL[2] = self.dSL[1];
                        self.dSL[1] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dSL[2]) / 2_f64);
                        allpasstemp = (self.alpTL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleL -= (self.aTL[(allpasstemp) as usize] * constallpass);
                        self.aTL[(self.alpTL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpTL = self.alpTL.wrapping_sub(1);
                        if ((self.alpTL < 0) || (self.alpTL > self.delayT)) {
                            self.alpTL = self.delayT;
                        }
                        inputSampleL += (self.aTL[(self.alpTL) as usize]);
                        self.dTL[2] = self.dTL[1];
                        self.dTL[1] = inputSampleL;
                        inputSampleL = ((self.dTL[1] + self.dTL[2]) / 2_f64);
                        allpasstemp = (self.alpUL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleL -= (self.aUL[(allpasstemp) as usize] * constallpass);
                        self.aUL[(self.alpUL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpUL = self.alpUL.wrapping_sub(1);
                        if ((self.alpUL < 0) || (self.alpUL > self.delayU)) {
                            self.alpUL = self.delayU;
                        }
                        inputSampleL += (self.aUL[(self.alpUL) as usize]);
                        self.dUL[2] = self.dUL[1];
                        self.dUL[1] = inputSampleL;
                        inputSampleL = ((self.dUL[1] + self.dUL[2]) / 2_f64);
                        allpasstemp = (self.alpVL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleL -= (self.aVL[(allpasstemp) as usize] * constallpass);
                        self.aVL[(self.alpVL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpVL = self.alpVL.wrapping_sub(1);
                        if ((self.alpVL < 0) || (self.alpVL > self.delayV)) {
                            self.alpVL = self.delayV;
                        }
                        inputSampleL += (self.aVL[(self.alpVL) as usize]);
                        self.dVL[2] = self.dVL[1];
                        self.dVL[1] = inputSampleL;
                        inputSampleL = ((self.dVL[1] + self.dVL[2]) / 2_f64);
                        allpasstemp = (self.alpWL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleL -= (self.aWL[(allpasstemp) as usize] * constallpass);
                        self.aWL[(self.alpWL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpWL = self.alpWL.wrapping_sub(1);
                        if ((self.alpWL < 0) || (self.alpWL > self.delayW)) {
                            self.alpWL = self.delayW;
                        }
                        inputSampleL += (self.aWL[(self.alpWL) as usize]);
                        self.dWL[2] = self.dWL[1];
                        self.dWL[1] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dWL[2]) / 2_f64);
                        allpasstemp = (self.alpXL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleL -= (self.aXL[(allpasstemp) as usize] * constallpass);
                        self.aXL[(self.alpXL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpXL = self.alpXL.wrapping_sub(1);
                        if ((self.alpXL < 0) || (self.alpXL > self.delayX)) {
                            self.alpXL = self.delayX;
                        }
                        inputSampleL += (self.aXL[(self.alpXL) as usize]);
                        self.dXL[2] = self.dXL[1];
                        self.dXL[1] = inputSampleL;
                        inputSampleL = ((self.dXL[1] + self.dXL[2]) / 2_f64);
                        allpasstemp = (self.alpYL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleL -= (self.aYL[(allpasstemp) as usize] * constallpass);
                        self.aYL[(self.alpYL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpYL = self.alpYL.wrapping_sub(1);
                        if ((self.alpYL < 0) || (self.alpYL > self.delayY)) {
                            self.alpYL = self.delayY;
                        }
                        inputSampleL += (self.aYL[(self.alpYL) as usize]);
                        self.dYL[2] = self.dYL[1];
                        self.dYL[1] = inputSampleL;
                        inputSampleL = ((self.dYL[1] + self.dYL[2]) / 2_f64);
                        allpasstemp = (self.alpZL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleL -= (self.aZL[(allpasstemp) as usize] * constallpass);
                        self.aZL[(self.alpZL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpZL = self.alpZL.wrapping_sub(1);
                        if ((self.alpZL < 0) || (self.alpZL > self.delayZ)) {
                            self.alpZL = self.delayZ;
                        }
                        inputSampleL += (self.aZL[(self.alpZL) as usize]);
                        self.dZL[2] = self.dZL[1];
                        self.dZL[1] = inputSampleL;
                        inputSampleL = ((self.dZL[1] + self.dZL[2]) / 2_f64);
                        allpasstemp = (self.outAL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleL -= (self.oAL[(allpasstemp) as usize] * constallpass);
                        self.oAL[(self.outAL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outAL = self.outAL.wrapping_sub(1);
                        if ((self.outAL < 0) || (self.outAL > self.delayA)) {
                            self.outAL = self.delayA;
                        }
                        inputSampleL += (self.oAL[(self.outAL) as usize]);
                        self.dAL[5] = self.dAL[4];
                        self.dAL[4] = inputSampleL;
                        inputSampleL = ((self.dAL[4] + self.dAL[5]) / 2_f64);
                        allpasstemp = (self.outBL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleL -= (self.oBL[(allpasstemp) as usize] * constallpass);
                        self.oBL[(self.outBL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outBL = self.outBL.wrapping_sub(1);
                        if ((self.outBL < 0) || (self.outBL > self.delayB)) {
                            self.outBL = self.delayB;
                        }
                        inputSampleL += (self.oBL[(self.outBL) as usize]);
                        self.dBL[5] = self.dBL[4];
                        self.dBL[4] = inputSampleL;
                        inputSampleL = ((self.dBL[4] + self.dBL[5]) / 2_f64);
                        allpasstemp = (self.outCL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleL -= (self.oCL[(allpasstemp) as usize] * constallpass);
                        self.oCL[(self.outCL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outCL = self.outCL.wrapping_sub(1);
                        if ((self.outCL < 0) || (self.outCL > self.delayC)) {
                            self.outCL = self.delayC;
                        }
                        inputSampleL += (self.oCL[(self.outCL) as usize]);
                        self.dCL[5] = self.dCL[4];
                        self.dCL[4] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dCL[5]) / 2_f64);
                        allpasstemp = (self.outDL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleL -= (self.oDL[(allpasstemp) as usize] * constallpass);
                        self.oDL[(self.outDL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outDL = self.outDL.wrapping_sub(1);
                        if ((self.outDL < 0) || (self.outDL > self.delayD)) {
                            self.outDL = self.delayD;
                        }
                        inputSampleL += (self.oDL[(self.outDL) as usize]);
                        self.dDL[5] = self.dDL[4];
                        self.dDL[4] = inputSampleL;
                        inputSampleL = ((self.dDL[4] + self.dDL[5]) / 2_f64);
                        allpasstemp = (self.outEL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleL -= (self.oEL[(allpasstemp) as usize] * constallpass);
                        self.oEL[(self.outEL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outEL = self.outEL.wrapping_sub(1);
                        if ((self.outEL < 0) || (self.outEL > self.delayE)) {
                            self.outEL = self.delayE;
                        }
                        inputSampleL += (self.oEL[(self.outEL) as usize]);
                        self.dEL[5] = self.dEL[4];
                        self.dEL[4] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dEL[5]) / 2_f64);
                        allpasstemp = (self.outFL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleL -= (self.oFL[(allpasstemp) as usize] * constallpass);
                        self.oFL[(self.outFL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outFL = self.outFL.wrapping_sub(1);
                        if ((self.outFL < 0) || (self.outFL > self.delayF)) {
                            self.outFL = self.delayF;
                        }
                        inputSampleL += (self.oFL[(self.outFL) as usize]);
                        self.dFL[5] = self.dFL[4];
                        self.dFL[4] = inputSampleL;
                        inputSampleL = ((self.dFL[4] + self.dFL[5]) / 2_f64);
                        allpasstemp = (self.outGL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleL -= (self.oGL[(allpasstemp) as usize] * constallpass);
                        self.oGL[(self.outGL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outGL = self.outGL.wrapping_sub(1);
                        if ((self.outGL < 0) || (self.outGL > self.delayG)) {
                            self.outGL = self.delayG;
                        }
                        inputSampleL += (self.oGL[(self.outGL) as usize]);
                        self.dGL[5] = self.dGL[4];
                        self.dGL[4] = inputSampleL;
                        inputSampleL = ((self.dGL[4] + self.dGL[5]) / 2_f64);
                        allpasstemp = (self.outHL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleL -= (self.oHL[(allpasstemp) as usize] * constallpass);
                        self.oHL[(self.outHL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outHL = self.outHL.wrapping_sub(1);
                        if ((self.outHL < 0) || (self.outHL > self.delayH)) {
                            self.outHL = self.delayH;
                        }
                        inputSampleL += (self.oHL[(self.outHL) as usize]);
                        self.dHL[5] = self.dHL[4];
                        self.dHL[4] = inputSampleL;
                        inputSampleL = ((self.dHL[4] + self.dHL[5]) / 2_f64);
                        allpasstemp = (self.outIL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleL -= (self.oIL[(allpasstemp) as usize] * constallpass);
                        self.oIL[(self.outIL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outIL = self.outIL.wrapping_sub(1);
                        if ((self.outIL < 0) || (self.outIL > self.delayI)) {
                            self.outIL = self.delayI;
                        }
                        inputSampleL += (self.oIL[(self.outIL) as usize]);
                        self.dIL[5] = self.dIL[4];
                        self.dIL[4] = inputSampleL;
                        inputSampleL = ((self.dIL[4] + self.dIL[5]) / 2_f64);
                        allpasstemp = (self.outJL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleL -= (self.oJL[(allpasstemp) as usize] * constallpass);
                        self.oJL[(self.outJL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outJL = self.outJL.wrapping_sub(1);
                        if ((self.outJL < 0) || (self.outJL > self.delayJ)) {
                            self.outJL = self.delayJ;
                        }
                        inputSampleL += (self.oJL[(self.outJL) as usize]);
                        self.dJL[5] = self.dJL[4];
                        self.dJL[4] = inputSampleL;
                        inputSampleL = ((self.dJL[4] + self.dJL[5]) / 2_f64);
                        allpasstemp = (self.outKL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleL -= (self.oKL[(allpasstemp) as usize] * constallpass);
                        self.oKL[(self.outKL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outKL = self.outKL.wrapping_sub(1);
                        if ((self.outKL < 0) || (self.outKL > self.delayK)) {
                            self.outKL = self.delayK;
                        }
                        inputSampleL += (self.oKL[(self.outKL) as usize]);
                        self.dKL[5] = self.dKL[4];
                        self.dKL[4] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dKL[5]) / 2_f64);
                        allpasstemp = (self.outLL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleL -= (self.oLL[(allpasstemp) as usize] * constallpass);
                        self.oLL[(self.outLL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outLL = self.outLL.wrapping_sub(1);
                        if ((self.outLL < 0) || (self.outLL > self.delayL)) {
                            self.outLL = self.delayL;
                        }
                        inputSampleL += (self.oLL[(self.outLL) as usize]);
                        self.dLL[5] = self.dLL[4];
                        self.dLL[4] = inputSampleL;
                        inputSampleL = ((self.dLL[4] + self.dLL[5]) / 2_f64);
                        allpasstemp = (self.outML).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleL -= (self.oML[(allpasstemp) as usize] * constallpass);
                        self.oML[(self.outML) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outML = self.outML.wrapping_sub(1);
                        if ((self.outML < 0) || (self.outML > self.delayM)) {
                            self.outML = self.delayM;
                        }
                        inputSampleL += (self.oML[(self.outML) as usize]);
                        self.dML[5] = self.dML[4];
                        self.dML[4] = inputSampleL;
                        inputSampleL = ((self.dML[4] + self.dML[5]) / 2_f64);
                        allpasstemp = (self.outNL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleL -= (self.oNL[(allpasstemp) as usize] * constallpass);
                        self.oNL[(self.outNL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outNL = self.outNL.wrapping_sub(1);
                        if ((self.outNL < 0) || (self.outNL > self.delayN)) {
                            self.outNL = self.delayN;
                        }
                        inputSampleL += (self.oNL[(self.outNL) as usize]);
                        self.dNL[5] = self.dNL[4];
                        self.dNL[4] = inputSampleL;
                        inputSampleL = ((self.dNL[4] + self.dNL[5]) / 2_f64);
                        allpasstemp = (self.outOL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleL -= (self.oOL[(allpasstemp) as usize] * constallpass);
                        self.oOL[(self.outOL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outOL = self.outOL.wrapping_sub(1);
                        if ((self.outOL < 0) || (self.outOL > self.delayO)) {
                            self.outOL = self.delayO;
                        }
                        inputSampleL += (self.oOL[(self.outOL) as usize]);
                        self.dOL[5] = self.dOL[4];
                        self.dOL[4] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dOL[5]) / 2_f64);
                        allpasstemp = (self.outPL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleL -= (self.oPL[(allpasstemp) as usize] * constallpass);
                        self.oPL[(self.outPL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outPL = self.outPL.wrapping_sub(1);
                        if ((self.outPL < 0) || (self.outPL > self.delayP)) {
                            self.outPL = self.delayP;
                        }
                        inputSampleL += (self.oPL[(self.outPL) as usize]);
                        self.dPL[5] = self.dPL[4];
                        self.dPL[4] = inputSampleL;
                        inputSampleL = ((self.dPL[4] + self.dPL[5]) / 2_f64);
                        allpasstemp = (self.outQL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleL -= (self.oQL[(allpasstemp) as usize] * constallpass);
                        self.oQL[(self.outQL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outQL = self.outQL.wrapping_sub(1);
                        if ((self.outQL < 0) || (self.outQL > self.delayQ)) {
                            self.outQL = self.delayQ;
                        }
                        inputSampleL += (self.oQL[(self.outQL) as usize]);
                        self.dQL[5] = self.dQL[4];
                        self.dQL[4] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dQL[5]) / 2_f64);
                        allpasstemp = (self.outRL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleL -= (self.oRL[(allpasstemp) as usize] * constallpass);
                        self.oRL[(self.outRL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outRL = self.outRL.wrapping_sub(1);
                        if ((self.outRL < 0) || (self.outRL > self.delayR)) {
                            self.outRL = self.delayR;
                        }
                        inputSampleL += (self.oRL[(self.outRL) as usize]);
                        self.dRL[5] = self.dRL[4];
                        self.dRL[4] = inputSampleL;
                        inputSampleL = ((self.dRL[4] + self.dRL[5]) / 2_f64);
                        allpasstemp = (self.outSL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleL -= (self.oSL[(allpasstemp) as usize] * constallpass);
                        self.oSL[(self.outSL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outSL = self.outSL.wrapping_sub(1);
                        if ((self.outSL < 0) || (self.outSL > self.delayS)) {
                            self.outSL = self.delayS;
                        }
                        inputSampleL += (self.oSL[(self.outSL) as usize]);
                        self.dSL[5] = self.dSL[4];
                        self.dSL[4] = inputSampleL;
                        inputSampleL = ((self.dSL[4] + self.dSL[5]) / 2_f64);
                        allpasstemp = (self.outTL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleL -= (self.oTL[(allpasstemp) as usize] * constallpass);
                        self.oTL[(self.outTL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outTL = self.outTL.wrapping_sub(1);
                        if ((self.outTL < 0) || (self.outTL > self.delayT)) {
                            self.outTL = self.delayT;
                        }
                        inputSampleL += (self.oTL[(self.outTL) as usize]);
                        self.dTL[5] = self.dTL[4];
                        self.dTL[4] = inputSampleL;
                        inputSampleL = ((self.dTL[4] + self.dTL[5]) / 2_f64);
                        allpasstemp = (self.outUL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleL -= (self.oUL[(allpasstemp) as usize] * constallpass);
                        self.oUL[(self.outUL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outUL = self.outUL.wrapping_sub(1);
                        if ((self.outUL < 0) || (self.outUL > self.delayU)) {
                            self.outUL = self.delayU;
                        }
                        inputSampleL += (self.oUL[(self.outUL) as usize]);
                        self.dUL[5] = self.dUL[4];
                        self.dUL[4] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dUL[5]) / 2_f64);
                        allpasstemp = (self.outVL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleL -= (self.oVL[(allpasstemp) as usize] * constallpass);
                        self.oVL[(self.outVL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outVL = self.outVL.wrapping_sub(1);
                        if ((self.outVL < 0) || (self.outVL > self.delayV)) {
                            self.outVL = self.delayV;
                        }
                        inputSampleL += (self.oVL[(self.outVL) as usize]);
                        self.dVL[5] = self.dVL[4];
                        self.dVL[4] = inputSampleL;
                        inputSampleL = ((self.dVL[4] + self.dVL[5]) / 2_f64);
                        allpasstemp = (self.outWL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleL -= (self.oWL[(allpasstemp) as usize] * constallpass);
                        self.oWL[(self.outWL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outWL = self.outWL.wrapping_sub(1);
                        if ((self.outWL < 0) || (self.outWL > self.delayW)) {
                            self.outWL = self.delayW;
                        }
                        inputSampleL += (self.oWL[(self.outWL) as usize]);
                        self.dWL[5] = self.dWL[4];
                        self.dWL[4] = inputSampleL;
                        inputSampleL = ((self.dWL[4] + self.dWL[5]) / 2_f64);
                        allpasstemp = (self.outXL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleL -= (self.oXL[(allpasstemp) as usize] * constallpass);
                        self.oXL[(self.outXL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outXL = self.outXL.wrapping_sub(1);
                        if ((self.outXL < 0) || (self.outXL > self.delayX)) {
                            self.outXL = self.delayX;
                        }
                        inputSampleL += (self.oXL[(self.outXL) as usize]);
                        self.dXL[5] = self.dXL[4];
                        self.dXL[4] = inputSampleL;
                        inputSampleL = ((self.dXL[4] + self.dXL[5]) / 2_f64);
                        allpasstemp = (self.outYL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleL -= (self.oYL[(allpasstemp) as usize] * constallpass);
                        self.oYL[(self.outYL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outYL = self.outYL.wrapping_sub(1);
                        if ((self.outYL < 0) || (self.outYL > self.delayY)) {
                            self.outYL = self.delayY;
                        }
                        inputSampleL += (self.oYL[(self.outYL) as usize]);
                        self.dYL[5] = self.dYL[4];
                        self.dYL[4] = inputSampleL;
                        inputSampleL = ((self.dYL[4] + self.dYL[5]) / 2_f64);
                        allpasstemp = (self.outZL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleL -= (self.oZL[(allpasstemp) as usize] * constallpass);
                        self.oZL[(self.outZL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outZL = self.outZL.wrapping_sub(1);
                        if ((self.outZL < 0) || (self.outZL > self.delayZ)) {
                            self.outZL = self.delayZ;
                        }
                        inputSampleL += (self.oZL[(self.outZL) as usize]);
                        self.dZL[5] = self.dZL[4];
                        self.dZL[4] = inputSampleL;
                        inputSampleL = (self.dZL[4] + self.dZL[5]);
                        break 'sw3;
                    }
                    4 => {
                        allpasstemp = (self.alpAL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleL -= (self.aAL[(allpasstemp) as usize] * constallpass);
                        self.aAL[(self.alpAL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpAL = self.alpAL.wrapping_sub(1);
                        if ((self.alpAL < 0) || (self.alpAL > self.delayA)) {
                            self.alpAL = self.delayA;
                        }
                        inputSampleL += (self.aAL[(self.alpAL) as usize]);
                        self.dAL[2] = self.dAL[1];
                        self.dAL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpBL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleL -= (self.aBL[(allpasstemp) as usize] * constallpass);
                        self.aBL[(self.alpBL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpBL = self.alpBL.wrapping_sub(1);
                        if ((self.alpBL < 0) || (self.alpBL > self.delayB)) {
                            self.alpBL = self.delayB;
                        }
                        inputSampleL += (self.aBL[(self.alpBL) as usize]);
                        self.dBL[2] = self.dBL[1];
                        self.dBL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpCL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleL -= (self.aCL[(allpasstemp) as usize] * constallpass);
                        self.aCL[(self.alpCL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpCL = self.alpCL.wrapping_sub(1);
                        if ((self.alpCL < 0) || (self.alpCL > self.delayC)) {
                            self.alpCL = self.delayC;
                        }
                        inputSampleL += (self.aCL[(self.alpCL) as usize]);
                        self.dCL[2] = self.dCL[1];
                        self.dCL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpDL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleL -= (self.aDL[(allpasstemp) as usize] * constallpass);
                        self.aDL[(self.alpDL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpDL = self.alpDL.wrapping_sub(1);
                        if ((self.alpDL < 0) || (self.alpDL > self.delayD)) {
                            self.alpDL = self.delayD;
                        }
                        inputSampleL += (self.aDL[(self.alpDL) as usize]);
                        self.dDL[2] = self.dDL[1];
                        self.dDL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpEL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleL -= (self.aEL[(allpasstemp) as usize] * constallpass);
                        self.aEL[(self.alpEL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpEL = self.alpEL.wrapping_sub(1);
                        if ((self.alpEL < 0) || (self.alpEL > self.delayE)) {
                            self.alpEL = self.delayE;
                        }
                        inputSampleL += (self.aEL[(self.alpEL) as usize]);
                        self.dEL[2] = self.dEL[1];
                        self.dEL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpFL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleL -= (self.aFL[(allpasstemp) as usize] * constallpass);
                        self.aFL[(self.alpFL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpFL = self.alpFL.wrapping_sub(1);
                        if ((self.alpFL < 0) || (self.alpFL > self.delayF)) {
                            self.alpFL = self.delayF;
                        }
                        inputSampleL += (self.aFL[(self.alpFL) as usize]);
                        self.dFL[2] = self.dFL[1];
                        self.dFL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpGL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleL -= (self.aGL[(allpasstemp) as usize] * constallpass);
                        self.aGL[(self.alpGL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpGL = self.alpGL.wrapping_sub(1);
                        if ((self.alpGL < 0) || (self.alpGL > self.delayG)) {
                            self.alpGL = self.delayG;
                        }
                        inputSampleL += (self.aGL[(self.alpGL) as usize]);
                        self.dGL[2] = self.dGL[1];
                        self.dGL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpHL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleL -= (self.aHL[(allpasstemp) as usize] * constallpass);
                        self.aHL[(self.alpHL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpHL = self.alpHL.wrapping_sub(1);
                        if ((self.alpHL < 0) || (self.alpHL > self.delayH)) {
                            self.alpHL = self.delayH;
                        }
                        inputSampleL += (self.aHL[(self.alpHL) as usize]);
                        self.dHL[2] = self.dHL[1];
                        self.dHL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpIL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleL -= (self.aIL[(allpasstemp) as usize] * constallpass);
                        self.aIL[(self.alpIL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpIL = self.alpIL.wrapping_sub(1);
                        if ((self.alpIL < 0) || (self.alpIL > self.delayI)) {
                            self.alpIL = self.delayI;
                        }
                        inputSampleL += (self.aIL[(self.alpIL) as usize]);
                        self.dIL[2] = self.dIL[1];
                        self.dIL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpJL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleL -= (self.aJL[(allpasstemp) as usize] * constallpass);
                        self.aJL[(self.alpJL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpJL = self.alpJL.wrapping_sub(1);
                        if ((self.alpJL < 0) || (self.alpJL > self.delayJ)) {
                            self.alpJL = self.delayJ;
                        }
                        inputSampleL += (self.aJL[(self.alpJL) as usize]);
                        self.dJL[2] = self.dJL[1];
                        self.dJL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpKL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleL -= (self.aKL[(allpasstemp) as usize] * constallpass);
                        self.aKL[(self.alpKL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpKL = self.alpKL.wrapping_sub(1);
                        if ((self.alpKL < 0) || (self.alpKL > self.delayK)) {
                            self.alpKL = self.delayK;
                        }
                        inputSampleL += (self.aKL[(self.alpKL) as usize]);
                        self.dKL[2] = self.dKL[1];
                        self.dKL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpLL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleL -= (self.aLL[(allpasstemp) as usize] * constallpass);
                        self.aLL[(self.alpLL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpLL = self.alpLL.wrapping_sub(1);
                        if ((self.alpLL < 0) || (self.alpLL > self.delayL)) {
                            self.alpLL = self.delayL;
                        }
                        inputSampleL += (self.aLL[(self.alpLL) as usize]);
                        self.dLL[2] = self.dLL[1];
                        self.dLL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpML).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleL -= (self.aML[(allpasstemp) as usize] * constallpass);
                        self.aML[(self.alpML) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpML = self.alpML.wrapping_sub(1);
                        if ((self.alpML < 0) || (self.alpML > self.delayM)) {
                            self.alpML = self.delayM;
                        }
                        inputSampleL += (self.aML[(self.alpML) as usize]);
                        self.dML[2] = self.dML[1];
                        self.dML[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpNL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleL -= (self.aNL[(allpasstemp) as usize] * constallpass);
                        self.aNL[(self.alpNL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpNL = self.alpNL.wrapping_sub(1);
                        if ((self.alpNL < 0) || (self.alpNL > self.delayN)) {
                            self.alpNL = self.delayN;
                        }
                        inputSampleL += (self.aNL[(self.alpNL) as usize]);
                        self.dNL[2] = self.dNL[1];
                        self.dNL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpOL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleL -= (self.aOL[(allpasstemp) as usize] * constallpass);
                        self.aOL[(self.alpOL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpOL = self.alpOL.wrapping_sub(1);
                        if ((self.alpOL < 0) || (self.alpOL > self.delayO)) {
                            self.alpOL = self.delayO;
                        }
                        inputSampleL += (self.aOL[(self.alpOL) as usize]);
                        self.dOL[2] = self.dOL[1];
                        self.dOL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpPL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleL -= (self.aPL[(allpasstemp) as usize] * constallpass);
                        self.aPL[(self.alpPL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpPL = self.alpPL.wrapping_sub(1);
                        if ((self.alpPL < 0) || (self.alpPL > self.delayP)) {
                            self.alpPL = self.delayP;
                        }
                        inputSampleL += (self.aPL[(self.alpPL) as usize]);
                        self.dPL[2] = self.dPL[1];
                        self.dPL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpQL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleL -= (self.aQL[(allpasstemp) as usize] * constallpass);
                        self.aQL[(self.alpQL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpQL = self.alpQL.wrapping_sub(1);
                        if ((self.alpQL < 0) || (self.alpQL > self.delayQ)) {
                            self.alpQL = self.delayQ;
                        }
                        inputSampleL += (self.aQL[(self.alpQL) as usize]);
                        self.dQL[2] = self.dQL[1];
                        self.dQL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpRL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleL -= (self.aRL[(allpasstemp) as usize] * constallpass);
                        self.aRL[(self.alpRL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpRL = self.alpRL.wrapping_sub(1);
                        if ((self.alpRL < 0) || (self.alpRL > self.delayR)) {
                            self.alpRL = self.delayR;
                        }
                        inputSampleL += (self.aRL[(self.alpRL) as usize]);
                        self.dRL[2] = self.dRL[1];
                        self.dRL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpSL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleL -= (self.aSL[(allpasstemp) as usize] * constallpass);
                        self.aSL[(self.alpSL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpSL = self.alpSL.wrapping_sub(1);
                        if ((self.alpSL < 0) || (self.alpSL > self.delayS)) {
                            self.alpSL = self.delayS;
                        }
                        inputSampleL += (self.aSL[(self.alpSL) as usize]);
                        self.dSL[2] = self.dSL[1];
                        self.dSL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpTL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleL -= (self.aTL[(allpasstemp) as usize] * constallpass);
                        self.aTL[(self.alpTL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpTL = self.alpTL.wrapping_sub(1);
                        if ((self.alpTL < 0) || (self.alpTL > self.delayT)) {
                            self.alpTL = self.delayT;
                        }
                        inputSampleL += (self.aTL[(self.alpTL) as usize]);
                        self.dTL[2] = self.dTL[1];
                        self.dTL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpUL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleL -= (self.aUL[(allpasstemp) as usize] * constallpass);
                        self.aUL[(self.alpUL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpUL = self.alpUL.wrapping_sub(1);
                        if ((self.alpUL < 0) || (self.alpUL > self.delayU)) {
                            self.alpUL = self.delayU;
                        }
                        inputSampleL += (self.aUL[(self.alpUL) as usize]);
                        self.dUL[2] = self.dUL[1];
                        self.dUL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpVL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleL -= (self.aVL[(allpasstemp) as usize] * constallpass);
                        self.aVL[(self.alpVL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpVL = self.alpVL.wrapping_sub(1);
                        if ((self.alpVL < 0) || (self.alpVL > self.delayV)) {
                            self.alpVL = self.delayV;
                        }
                        inputSampleL += (self.aVL[(self.alpVL) as usize]);
                        self.dVL[2] = self.dVL[1];
                        self.dVL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpWL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleL -= (self.aWL[(allpasstemp) as usize] * constallpass);
                        self.aWL[(self.alpWL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpWL = self.alpWL.wrapping_sub(1);
                        if ((self.alpWL < 0) || (self.alpWL > self.delayW)) {
                            self.alpWL = self.delayW;
                        }
                        inputSampleL += (self.aWL[(self.alpWL) as usize]);
                        self.dWL[2] = self.dWL[1];
                        self.dWL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpXL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleL -= (self.aXL[(allpasstemp) as usize] * constallpass);
                        self.aXL[(self.alpXL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpXL = self.alpXL.wrapping_sub(1);
                        if ((self.alpXL < 0) || (self.alpXL > self.delayX)) {
                            self.alpXL = self.delayX;
                        }
                        inputSampleL += (self.aXL[(self.alpXL) as usize]);
                        self.dXL[2] = self.dXL[1];
                        self.dXL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpYL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleL -= (self.aYL[(allpasstemp) as usize] * constallpass);
                        self.aYL[(self.alpYL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpYL = self.alpYL.wrapping_sub(1);
                        if ((self.alpYL < 0) || (self.alpYL > self.delayY)) {
                            self.alpYL = self.delayY;
                        }
                        inputSampleL += (self.aYL[(self.alpYL) as usize]);
                        self.dYL[2] = self.dYL[1];
                        self.dYL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.alpZL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleL -= (self.aZL[(allpasstemp) as usize] * constallpass);
                        self.aZL[(self.alpZL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpZL = self.alpZL.wrapping_sub(1);
                        if ((self.alpZL < 0) || (self.alpZL > self.delayZ)) {
                            self.alpZL = self.delayZ;
                        }
                        inputSampleL += (self.aZL[(self.alpZL) as usize]);
                        self.dZL[2] = self.dZL[1];
                        self.dZL[1] = inputSampleL;
                        inputSampleL = drySampleL;
                        allpasstemp = (self.outAL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleL -= (self.oAL[(allpasstemp) as usize] * constallpass);
                        self.oAL[(self.outAL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outAL = self.outAL.wrapping_sub(1);
                        if ((self.outAL < 0) || (self.outAL > self.delayA)) {
                            self.outAL = self.delayA;
                        }
                        inputSampleL += (self.oAL[(self.outAL) as usize]);
                        self.dAL[5] = self.dAL[4];
                        self.dAL[4] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dAL[2]) / 2_f64);
                        allpasstemp = (self.outBL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleL -= (self.oBL[(allpasstemp) as usize] * constallpass);
                        self.oBL[(self.outBL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outBL = self.outBL.wrapping_sub(1);
                        if ((self.outBL < 0) || (self.outBL > self.delayB)) {
                            self.outBL = self.delayB;
                        }
                        inputSampleL += (self.oBL[(self.outBL) as usize]);
                        self.dBL[5] = self.dBL[4];
                        self.dBL[4] = inputSampleL;
                        inputSampleL = ((self.dBL[1] + self.dBL[2]) / 2_f64);
                        allpasstemp = (self.outCL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleL -= (self.oCL[(allpasstemp) as usize] * constallpass);
                        self.oCL[(self.outCL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outCL = self.outCL.wrapping_sub(1);
                        if ((self.outCL < 0) || (self.outCL > self.delayC)) {
                            self.outCL = self.delayC;
                        }
                        inputSampleL += (self.oCL[(self.outCL) as usize]);
                        self.dCL[5] = self.dCL[4];
                        self.dCL[4] = inputSampleL;
                        inputSampleL = ((self.dCL[1] + self.dCL[2]) / 2_f64);
                        allpasstemp = (self.outDL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleL -= (self.oDL[(allpasstemp) as usize] * constallpass);
                        self.oDL[(self.outDL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outDL = self.outDL.wrapping_sub(1);
                        if ((self.outDL < 0) || (self.outDL > self.delayD)) {
                            self.outDL = self.delayD;
                        }
                        inputSampleL += (self.oDL[(self.outDL) as usize]);
                        self.dDL[5] = self.dDL[4];
                        self.dDL[4] = inputSampleL;
                        inputSampleL = ((self.dDL[1] + self.dDL[2]) / 2_f64);
                        allpasstemp = (self.outEL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleL -= (self.oEL[(allpasstemp) as usize] * constallpass);
                        self.oEL[(self.outEL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outEL = self.outEL.wrapping_sub(1);
                        if ((self.outEL < 0) || (self.outEL > self.delayE)) {
                            self.outEL = self.delayE;
                        }
                        inputSampleL += (self.oEL[(self.outEL) as usize]);
                        self.dEL[5] = self.dEL[4];
                        self.dEL[4] = inputSampleL;
                        inputSampleL = ((self.dEL[1] + self.dEL[2]) / 2_f64);
                        allpasstemp = (self.outFL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleL -= (self.oFL[(allpasstemp) as usize] * constallpass);
                        self.oFL[(self.outFL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outFL = self.outFL.wrapping_sub(1);
                        if ((self.outFL < 0) || (self.outFL > self.delayF)) {
                            self.outFL = self.delayF;
                        }
                        inputSampleL += (self.oFL[(self.outFL) as usize]);
                        self.dFL[5] = self.dFL[4];
                        self.dFL[4] = inputSampleL;
                        inputSampleL = ((self.dFL[1] + self.dFL[2]) / 2_f64);
                        allpasstemp = (self.outGL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleL -= (self.oGL[(allpasstemp) as usize] * constallpass);
                        self.oGL[(self.outGL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outGL = self.outGL.wrapping_sub(1);
                        if ((self.outGL < 0) || (self.outGL > self.delayG)) {
                            self.outGL = self.delayG;
                        }
                        inputSampleL += (self.oGL[(self.outGL) as usize]);
                        self.dGL[5] = self.dGL[4];
                        self.dGL[4] = inputSampleL;
                        inputSampleL = ((self.dGL[1] + self.dGL[2]) / 2_f64);
                        allpasstemp = (self.outHL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleL -= (self.oHL[(allpasstemp) as usize] * constallpass);
                        self.oHL[(self.outHL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outHL = self.outHL.wrapping_sub(1);
                        if ((self.outHL < 0) || (self.outHL > self.delayH)) {
                            self.outHL = self.delayH;
                        }
                        inputSampleL += (self.oHL[(self.outHL) as usize]);
                        self.dHL[5] = self.dHL[4];
                        self.dHL[4] = inputSampleL;
                        inputSampleL = ((self.dHL[1] + self.dHL[2]) / 2_f64);
                        allpasstemp = (self.outIL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleL -= (self.oIL[(allpasstemp) as usize] * constallpass);
                        self.oIL[(self.outIL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outIL = self.outIL.wrapping_sub(1);
                        if ((self.outIL < 0) || (self.outIL > self.delayI)) {
                            self.outIL = self.delayI;
                        }
                        inputSampleL += (self.oIL[(self.outIL) as usize]);
                        self.dIL[5] = self.dIL[4];
                        self.dIL[4] = inputSampleL;
                        inputSampleL = ((self.dIL[1] + self.dIL[2]) / 2_f64);
                        allpasstemp = (self.outJL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleL -= (self.oJL[(allpasstemp) as usize] * constallpass);
                        self.oJL[(self.outJL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outJL = self.outJL.wrapping_sub(1);
                        if ((self.outJL < 0) || (self.outJL > self.delayJ)) {
                            self.outJL = self.delayJ;
                        }
                        inputSampleL += (self.oJL[(self.outJL) as usize]);
                        self.dJL[5] = self.dJL[4];
                        self.dJL[4] = inputSampleL;
                        inputSampleL = ((self.dJL[1] + self.dJL[2]) / 2_f64);
                        allpasstemp = (self.outKL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleL -= (self.oKL[(allpasstemp) as usize] * constallpass);
                        self.oKL[(self.outKL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outKL = self.outKL.wrapping_sub(1);
                        if ((self.outKL < 0) || (self.outKL > self.delayK)) {
                            self.outKL = self.delayK;
                        }
                        inputSampleL += (self.oKL[(self.outKL) as usize]);
                        self.dKL[5] = self.dKL[4];
                        self.dKL[4] = inputSampleL;
                        inputSampleL = ((self.dKL[1] + self.dKL[2]) / 2_f64);
                        allpasstemp = (self.outLL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleL -= (self.oLL[(allpasstemp) as usize] * constallpass);
                        self.oLL[(self.outLL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outLL = self.outLL.wrapping_sub(1);
                        if ((self.outLL < 0) || (self.outLL > self.delayL)) {
                            self.outLL = self.delayL;
                        }
                        inputSampleL += (self.oLL[(self.outLL) as usize]);
                        self.dLL[5] = self.dLL[4];
                        self.dLL[4] = inputSampleL;
                        inputSampleL = ((self.dLL[1] + self.dLL[2]) / 2_f64);
                        allpasstemp = (self.outML).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleL -= (self.oML[(allpasstemp) as usize] * constallpass);
                        self.oML[(self.outML) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outML = self.outML.wrapping_sub(1);
                        if ((self.outML < 0) || (self.outML > self.delayM)) {
                            self.outML = self.delayM;
                        }
                        inputSampleL += (self.oML[(self.outML) as usize]);
                        self.dML[5] = self.dML[4];
                        self.dML[4] = inputSampleL;
                        inputSampleL = ((self.dML[1] + self.dML[2]) / 2_f64);
                        allpasstemp = (self.outNL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleL -= (self.oNL[(allpasstemp) as usize] * constallpass);
                        self.oNL[(self.outNL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outNL = self.outNL.wrapping_sub(1);
                        if ((self.outNL < 0) || (self.outNL > self.delayN)) {
                            self.outNL = self.delayN;
                        }
                        inputSampleL += (self.oNL[(self.outNL) as usize]);
                        self.dNL[5] = self.dNL[4];
                        self.dNL[4] = inputSampleL;
                        inputSampleL = ((self.dNL[1] + self.dNL[2]) / 2_f64);
                        allpasstemp = (self.outOL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleL -= (self.oOL[(allpasstemp) as usize] * constallpass);
                        self.oOL[(self.outOL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outOL = self.outOL.wrapping_sub(1);
                        if ((self.outOL < 0) || (self.outOL > self.delayO)) {
                            self.outOL = self.delayO;
                        }
                        inputSampleL += (self.oOL[(self.outOL) as usize]);
                        self.dOL[5] = self.dOL[4];
                        self.dOL[4] = inputSampleL;
                        inputSampleL = ((self.dOL[1] + self.dOL[2]) / 2_f64);
                        allpasstemp = (self.outPL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleL -= (self.oPL[(allpasstemp) as usize] * constallpass);
                        self.oPL[(self.outPL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outPL = self.outPL.wrapping_sub(1);
                        if ((self.outPL < 0) || (self.outPL > self.delayP)) {
                            self.outPL = self.delayP;
                        }
                        inputSampleL += (self.oPL[(self.outPL) as usize]);
                        self.dPL[5] = self.dPL[4];
                        self.dPL[4] = inputSampleL;
                        inputSampleL = ((self.dPL[1] + self.dPL[2]) / 2_f64);
                        allpasstemp = (self.outQL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleL -= (self.oQL[(allpasstemp) as usize] * constallpass);
                        self.oQL[(self.outQL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outQL = self.outQL.wrapping_sub(1);
                        if ((self.outQL < 0) || (self.outQL > self.delayQ)) {
                            self.outQL = self.delayQ;
                        }
                        inputSampleL += (self.oQL[(self.outQL) as usize]);
                        self.dQL[5] = self.dQL[4];
                        self.dQL[4] = inputSampleL;
                        inputSampleL = ((self.dQL[1] + self.dQL[2]) / 2_f64);
                        allpasstemp = (self.outRL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleL -= (self.oRL[(allpasstemp) as usize] * constallpass);
                        self.oRL[(self.outRL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outRL = self.outRL.wrapping_sub(1);
                        if ((self.outRL < 0) || (self.outRL > self.delayR)) {
                            self.outRL = self.delayR;
                        }
                        inputSampleL += (self.oRL[(self.outRL) as usize]);
                        self.dRL[5] = self.dRL[4];
                        self.dRL[4] = inputSampleL;
                        inputSampleL = ((self.dRL[1] + self.dRL[2]) / 2_f64);
                        allpasstemp = (self.outSL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleL -= (self.oSL[(allpasstemp) as usize] * constallpass);
                        self.oSL[(self.outSL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outSL = self.outSL.wrapping_sub(1);
                        if ((self.outSL < 0) || (self.outSL > self.delayS)) {
                            self.outSL = self.delayS;
                        }
                        inputSampleL += (self.oSL[(self.outSL) as usize]);
                        self.dSL[5] = self.dSL[4];
                        self.dSL[4] = inputSampleL;
                        inputSampleL = ((self.dSL[1] + self.dSL[2]) / 2_f64);
                        allpasstemp = (self.outTL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleL -= (self.oTL[(allpasstemp) as usize] * constallpass);
                        self.oTL[(self.outTL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outTL = self.outTL.wrapping_sub(1);
                        if ((self.outTL < 0) || (self.outTL > self.delayT)) {
                            self.outTL = self.delayT;
                        }
                        inputSampleL += (self.oTL[(self.outTL) as usize]);
                        self.dTL[5] = self.dTL[4];
                        self.dTL[4] = inputSampleL;
                        inputSampleL = ((self.dTL[1] + self.dTL[2]) / 2_f64);
                        allpasstemp = (self.outUL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleL -= (self.oUL[(allpasstemp) as usize] * constallpass);
                        self.oUL[(self.outUL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outUL = self.outUL.wrapping_sub(1);
                        if ((self.outUL < 0) || (self.outUL > self.delayU)) {
                            self.outUL = self.delayU;
                        }
                        inputSampleL += (self.oUL[(self.outUL) as usize]);
                        self.dUL[5] = self.dUL[4];
                        self.dUL[4] = inputSampleL;
                        inputSampleL = ((self.dUL[1] + self.dUL[2]) / 2_f64);
                        allpasstemp = (self.outVL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleL -= (self.oVL[(allpasstemp) as usize] * constallpass);
                        self.oVL[(self.outVL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outVL = self.outVL.wrapping_sub(1);
                        if ((self.outVL < 0) || (self.outVL > self.delayV)) {
                            self.outVL = self.delayV;
                        }
                        inputSampleL += (self.oVL[(self.outVL) as usize]);
                        self.dVL[5] = self.dVL[4];
                        self.dVL[4] = inputSampleL;
                        inputSampleL = ((self.dVL[1] + self.dVL[2]) / 2_f64);
                        allpasstemp = (self.outWL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleL -= (self.oWL[(allpasstemp) as usize] * constallpass);
                        self.oWL[(self.outWL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outWL = self.outWL.wrapping_sub(1);
                        if ((self.outWL < 0) || (self.outWL > self.delayW)) {
                            self.outWL = self.delayW;
                        }
                        inputSampleL += (self.oWL[(self.outWL) as usize]);
                        self.dWL[5] = self.dWL[4];
                        self.dWL[4] = inputSampleL;
                        inputSampleL = ((self.dWL[1] + self.dWL[2]) / 2_f64);
                        allpasstemp = (self.outXL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleL -= (self.oXL[(allpasstemp) as usize] * constallpass);
                        self.oXL[(self.outXL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outXL = self.outXL.wrapping_sub(1);
                        if ((self.outXL < 0) || (self.outXL > self.delayX)) {
                            self.outXL = self.delayX;
                        }
                        inputSampleL += (self.oXL[(self.outXL) as usize]);
                        self.dXL[5] = self.dXL[4];
                        self.dXL[4] = inputSampleL;
                        inputSampleL = ((self.dXL[1] + self.dXL[2]) / 2_f64);
                        allpasstemp = (self.outYL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleL -= (self.oYL[(allpasstemp) as usize] * constallpass);
                        self.oYL[(self.outYL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outYL = self.outYL.wrapping_sub(1);
                        if ((self.outYL < 0) || (self.outYL > self.delayY)) {
                            self.outYL = self.delayY;
                        }
                        inputSampleL += (self.oYL[(self.outYL) as usize]);
                        self.dYL[5] = self.dYL[4];
                        self.dYL[4] = inputSampleL;
                        inputSampleL = ((self.dYL[1] + self.dYL[2]) / 2_f64);
                        allpasstemp = (self.outZL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleL -= (self.oZL[(allpasstemp) as usize] * constallpass);
                        self.oZL[(self.outZL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outZL = self.outZL.wrapping_sub(1);
                        if ((self.outZL < 0) || (self.outZL > self.delayZ)) {
                            self.outZL = self.delayZ;
                        }
                        inputSampleL += (self.oZL[(self.outZL) as usize]);
                        self.dZL[5] = self.dZL[4];
                        self.dZL[4] = inputSampleL;
                        inputSampleL = (self.dBL[4] * dryness);
                        inputSampleL += (self.dCL[4] * dryness);
                        inputSampleL += self.dDL[4];
                        inputSampleL += self.dEL[4];
                        inputSampleL += self.dFL[4];
                        inputSampleL += self.dGL[4];
                        inputSampleL += self.dHL[4];
                        inputSampleL += self.dIL[4];
                        inputSampleL += self.dJL[4];
                        inputSampleL += self.dKL[4];
                        inputSampleL += self.dLL[4];
                        inputSampleL += self.dML[4];
                        inputSampleL += self.dNL[4];
                        inputSampleL += self.dOL[4];
                        inputSampleL += self.dPL[4];
                        inputSampleL += self.dQL[4];
                        inputSampleL += self.dRL[4];
                        inputSampleL += self.dSL[4];
                        inputSampleL += self.dTL[4];
                        inputSampleL += self.dUL[4];
                        inputSampleL += self.dVL[4];
                        inputSampleL += self.dWL[4];
                        inputSampleL += self.dXL[4];
                        inputSampleL += self.dYL[4];
                        inputSampleL += (self.dZL[4] * wetness);
                        inputSampleL += (self.dBL[5] * dryness);
                        inputSampleL += (self.dCL[5] * dryness);
                        inputSampleL += self.dDL[5];
                        inputSampleL += self.dEL[5];
                        inputSampleL += self.dFL[5];
                        inputSampleL += self.dGL[5];
                        inputSampleL += self.dHL[5];
                        inputSampleL += self.dIL[5];
                        inputSampleL += self.dJL[5];
                        inputSampleL += self.dKL[5];
                        inputSampleL += self.dLL[5];
                        inputSampleL += self.dML[5];
                        inputSampleL += self.dNL[5];
                        inputSampleL += self.dOL[5];
                        inputSampleL += self.dPL[5];
                        inputSampleL += self.dQL[5];
                        inputSampleL += self.dRL[5];
                        inputSampleL += self.dSL[5];
                        inputSampleL += self.dTL[5];
                        inputSampleL += self.dUL[5];
                        inputSampleL += self.dVL[5];
                        inputSampleL += self.dWL[5];
                        inputSampleL += self.dXL[5];
                        inputSampleL += self.dYL[5];
                        inputSampleL += (self.dZL[5] * wetness);
                        inputSampleL /= (26_f64 + (wetness * 4_f64));
                        break 'sw3;
                    }
                    5 => {
                        allpasstemp = (self.alpAL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleL -= (self.aAL[(allpasstemp) as usize] * constallpass);
                        self.aAL[(self.alpAL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpAL = self.alpAL.wrapping_sub(1);
                        if ((self.alpAL < 0) || (self.alpAL > self.delayA)) {
                            self.alpAL = self.delayA;
                        }
                        inputSampleL += (self.aAL[(self.alpAL) as usize]);
                        self.dAL[2] = self.dAL[1];
                        self.dAL[1] = inputSampleL;
                        inputSampleL = ((self.dAL[1] + self.dAL[2]) / 2_f64);
                        allpasstemp = (self.alpBL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleL -= (self.aBL[(allpasstemp) as usize] * constallpass);
                        self.aBL[(self.alpBL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpBL = self.alpBL.wrapping_sub(1);
                        if ((self.alpBL < 0) || (self.alpBL > self.delayB)) {
                            self.alpBL = self.delayB;
                        }
                        inputSampleL += (self.aBL[(self.alpBL) as usize]);
                        self.dBL[2] = self.dBL[1];
                        self.dBL[1] = inputSampleL;
                        inputSampleL = ((self.dBL[1] + self.dBL[2]) / 2_f64);
                        allpasstemp = (self.alpCL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleL -= (self.aCL[(allpasstemp) as usize] * constallpass);
                        self.aCL[(self.alpCL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpCL = self.alpCL.wrapping_sub(1);
                        if ((self.alpCL < 0) || (self.alpCL > self.delayC)) {
                            self.alpCL = self.delayC;
                        }
                        inputSampleL += (self.aCL[(self.alpCL) as usize]);
                        self.dCL[2] = self.dCL[1];
                        self.dCL[1] = inputSampleL;
                        inputSampleL = ((self.dCL[1] + self.dCL[2]) / 2_f64);
                        allpasstemp = (self.alpDL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleL -= (self.aDL[(allpasstemp) as usize] * constallpass);
                        self.aDL[(self.alpDL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpDL = self.alpDL.wrapping_sub(1);
                        if ((self.alpDL < 0) || (self.alpDL > self.delayD)) {
                            self.alpDL = self.delayD;
                        }
                        inputSampleL += (self.aDL[(self.alpDL) as usize]);
                        self.dDL[2] = self.dDL[1];
                        self.dDL[1] = inputSampleL;
                        inputSampleL = ((self.dDL[1] + self.dDL[2]) / 2_f64);
                        allpasstemp = (self.alpEL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleL -= (self.aEL[(allpasstemp) as usize] * constallpass);
                        self.aEL[(self.alpEL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpEL = self.alpEL.wrapping_sub(1);
                        if ((self.alpEL < 0) || (self.alpEL > self.delayE)) {
                            self.alpEL = self.delayE;
                        }
                        inputSampleL += (self.aEL[(self.alpEL) as usize]);
                        self.dEL[2] = self.dEL[1];
                        self.dEL[1] = inputSampleL;
                        inputSampleL = ((self.dEL[1] + self.dEL[2]) / 2_f64);
                        allpasstemp = (self.alpFL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleL -= (self.aFL[(allpasstemp) as usize] * constallpass);
                        self.aFL[(self.alpFL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpFL = self.alpFL.wrapping_sub(1);
                        if ((self.alpFL < 0) || (self.alpFL > self.delayF)) {
                            self.alpFL = self.delayF;
                        }
                        inputSampleL += (self.aFL[(self.alpFL) as usize]);
                        self.dFL[2] = self.dFL[1];
                        self.dFL[1] = inputSampleL;
                        inputSampleL = ((self.dFL[1] + self.dFL[2]) / 2_f64);
                        allpasstemp = (self.alpGL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleL -= (self.aGL[(allpasstemp) as usize] * constallpass);
                        self.aGL[(self.alpGL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpGL = self.alpGL.wrapping_sub(1);
                        if ((self.alpGL < 0) || (self.alpGL > self.delayG)) {
                            self.alpGL = self.delayG;
                        }
                        inputSampleL += (self.aGL[(self.alpGL) as usize]);
                        self.dGL[2] = self.dGL[1];
                        self.dGL[1] = inputSampleL;
                        inputSampleL = ((self.dGL[1] + self.dGL[2]) / 2_f64);
                        allpasstemp = (self.alpHL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleL -= (self.aHL[(allpasstemp) as usize] * constallpass);
                        self.aHL[(self.alpHL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpHL = self.alpHL.wrapping_sub(1);
                        if ((self.alpHL < 0) || (self.alpHL > self.delayH)) {
                            self.alpHL = self.delayH;
                        }
                        inputSampleL += (self.aHL[(self.alpHL) as usize]);
                        self.dHL[2] = self.dHL[1];
                        self.dHL[1] = inputSampleL;
                        inputSampleL = ((self.dHL[1] + self.dHL[2]) / 2_f64);
                        allpasstemp = (self.alpIL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleL -= (self.aIL[(allpasstemp) as usize] * constallpass);
                        self.aIL[(self.alpIL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpIL = self.alpIL.wrapping_sub(1);
                        if ((self.alpIL < 0) || (self.alpIL > self.delayI)) {
                            self.alpIL = self.delayI;
                        }
                        inputSampleL += (self.aIL[(self.alpIL) as usize]);
                        self.dIL[2] = self.dIL[1];
                        self.dIL[1] = inputSampleL;
                        inputSampleL = ((self.dIL[1] + self.dIL[2]) / 2_f64);
                        allpasstemp = (self.alpJL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleL -= (self.aJL[(allpasstemp) as usize] * constallpass);
                        self.aJL[(self.alpJL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpJL = self.alpJL.wrapping_sub(1);
                        if ((self.alpJL < 0) || (self.alpJL > self.delayJ)) {
                            self.alpJL = self.delayJ;
                        }
                        inputSampleL += (self.aJL[(self.alpJL) as usize]);
                        self.dJL[2] = self.dJL[1];
                        self.dJL[1] = inputSampleL;
                        inputSampleL = ((self.dJL[1] + self.dJL[2]) / 2_f64);
                        allpasstemp = (self.alpKL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleL -= (self.aKL[(allpasstemp) as usize] * constallpass);
                        self.aKL[(self.alpKL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpKL = self.alpKL.wrapping_sub(1);
                        if ((self.alpKL < 0) || (self.alpKL > self.delayK)) {
                            self.alpKL = self.delayK;
                        }
                        inputSampleL += (self.aKL[(self.alpKL) as usize]);
                        self.dKL[2] = self.dKL[1];
                        self.dKL[1] = inputSampleL;
                        inputSampleL = ((self.dKL[1] + self.dKL[2]) / 2_f64);
                        allpasstemp = (self.alpLL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleL -= (self.aLL[(allpasstemp) as usize] * constallpass);
                        self.aLL[(self.alpLL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpLL = self.alpLL.wrapping_sub(1);
                        if ((self.alpLL < 0) || (self.alpLL > self.delayL)) {
                            self.alpLL = self.delayL;
                        }
                        inputSampleL += (self.aLL[(self.alpLL) as usize]);
                        self.dLL[2] = self.dLL[1];
                        self.dLL[1] = inputSampleL;
                        inputSampleL = ((self.dLL[1] + self.dLL[2]) / 2_f64);
                        allpasstemp = (self.alpML).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleL -= (self.aML[(allpasstemp) as usize] * constallpass);
                        self.aML[(self.alpML) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpML = self.alpML.wrapping_sub(1);
                        if ((self.alpML < 0) || (self.alpML > self.delayM)) {
                            self.alpML = self.delayM;
                        }
                        inputSampleL += (self.aML[(self.alpML) as usize]);
                        self.dML[2] = self.dML[1];
                        self.dML[1] = inputSampleL;
                        inputSampleL = ((self.dML[1] + self.dML[2]) / 2_f64);
                        allpasstemp = (self.alpNL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleL -= (self.aNL[(allpasstemp) as usize] * constallpass);
                        self.aNL[(self.alpNL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpNL = self.alpNL.wrapping_sub(1);
                        if ((self.alpNL < 0) || (self.alpNL > self.delayN)) {
                            self.alpNL = self.delayN;
                        }
                        inputSampleL += (self.aNL[(self.alpNL) as usize]);
                        self.dNL[2] = self.dNL[1];
                        self.dNL[1] = inputSampleL;
                        inputSampleL = ((self.dNL[1] + self.dNL[2]) / 2_f64);
                        allpasstemp = (self.alpOL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleL -= (self.aOL[(allpasstemp) as usize] * constallpass);
                        self.aOL[(self.alpOL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpOL = self.alpOL.wrapping_sub(1);
                        if ((self.alpOL < 0) || (self.alpOL > self.delayO)) {
                            self.alpOL = self.delayO;
                        }
                        inputSampleL += (self.aOL[(self.alpOL) as usize]);
                        self.dOL[2] = self.dOL[1];
                        self.dOL[1] = inputSampleL;
                        inputSampleL = ((self.dOL[1] + self.dOL[2]) / 2_f64);
                        allpasstemp = (self.alpPL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleL -= (self.aPL[(allpasstemp) as usize] * constallpass);
                        self.aPL[(self.alpPL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpPL = self.alpPL.wrapping_sub(1);
                        if ((self.alpPL < 0) || (self.alpPL > self.delayP)) {
                            self.alpPL = self.delayP;
                        }
                        inputSampleL += (self.aPL[(self.alpPL) as usize]);
                        self.dPL[2] = self.dPL[1];
                        self.dPL[1] = inputSampleL;
                        inputSampleL = ((self.dPL[1] + self.dPL[2]) / 2_f64);
                        allpasstemp = (self.alpQL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleL -= (self.aQL[(allpasstemp) as usize] * constallpass);
                        self.aQL[(self.alpQL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpQL = self.alpQL.wrapping_sub(1);
                        if ((self.alpQL < 0) || (self.alpQL > self.delayQ)) {
                            self.alpQL = self.delayQ;
                        }
                        inputSampleL += (self.aQL[(self.alpQL) as usize]);
                        self.dQL[2] = self.dQL[1];
                        self.dQL[1] = inputSampleL;
                        inputSampleL = ((self.dQL[1] + self.dQL[2]) / 2_f64);
                        allpasstemp = (self.alpRL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleL -= (self.aRL[(allpasstemp) as usize] * constallpass);
                        self.aRL[(self.alpRL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpRL = self.alpRL.wrapping_sub(1);
                        if ((self.alpRL < 0) || (self.alpRL > self.delayR)) {
                            self.alpRL = self.delayR;
                        }
                        inputSampleL += (self.aRL[(self.alpRL) as usize]);
                        self.dRL[2] = self.dRL[1];
                        self.dRL[1] = inputSampleL;
                        inputSampleL = ((self.dRL[1] + self.dRL[2]) / 2_f64);
                        allpasstemp = (self.alpSL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleL -= (self.aSL[(allpasstemp) as usize] * constallpass);
                        self.aSL[(self.alpSL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpSL = self.alpSL.wrapping_sub(1);
                        if ((self.alpSL < 0) || (self.alpSL > self.delayS)) {
                            self.alpSL = self.delayS;
                        }
                        inputSampleL += (self.aSL[(self.alpSL) as usize]);
                        self.dSL[2] = self.dSL[1];
                        self.dSL[1] = inputSampleL;
                        inputSampleL = ((self.dSL[1] + self.dSL[2]) / 2_f64);
                        allpasstemp = (self.alpTL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleL -= (self.aTL[(allpasstemp) as usize] * constallpass);
                        self.aTL[(self.alpTL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpTL = self.alpTL.wrapping_sub(1);
                        if ((self.alpTL < 0) || (self.alpTL > self.delayT)) {
                            self.alpTL = self.delayT;
                        }
                        inputSampleL += (self.aTL[(self.alpTL) as usize]);
                        self.dTL[2] = self.dTL[1];
                        self.dTL[1] = inputSampleL;
                        inputSampleL = ((self.dTL[1] + self.dTL[2]) / 2_f64);
                        allpasstemp = (self.alpUL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleL -= (self.aUL[(allpasstemp) as usize] * constallpass);
                        self.aUL[(self.alpUL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpUL = self.alpUL.wrapping_sub(1);
                        if ((self.alpUL < 0) || (self.alpUL > self.delayU)) {
                            self.alpUL = self.delayU;
                        }
                        inputSampleL += (self.aUL[(self.alpUL) as usize]);
                        self.dUL[2] = self.dUL[1];
                        self.dUL[1] = inputSampleL;
                        inputSampleL = ((self.dUL[1] + self.dUL[2]) / 2_f64);
                        allpasstemp = (self.alpVL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleL -= (self.aVL[(allpasstemp) as usize] * constallpass);
                        self.aVL[(self.alpVL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpVL = self.alpVL.wrapping_sub(1);
                        if ((self.alpVL < 0) || (self.alpVL > self.delayV)) {
                            self.alpVL = self.delayV;
                        }
                        inputSampleL += (self.aVL[(self.alpVL) as usize]);
                        self.dVL[2] = self.dVL[1];
                        self.dVL[1] = inputSampleL;
                        inputSampleL = ((self.dVL[1] + self.dVL[2]) / 2_f64);
                        allpasstemp = (self.alpWL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleL -= (self.aWL[(allpasstemp) as usize] * constallpass);
                        self.aWL[(self.alpWL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpWL = self.alpWL.wrapping_sub(1);
                        if ((self.alpWL < 0) || (self.alpWL > self.delayW)) {
                            self.alpWL = self.delayW;
                        }
                        inputSampleL += (self.aWL[(self.alpWL) as usize]);
                        self.dWL[2] = self.dWL[1];
                        self.dWL[1] = inputSampleL;
                        inputSampleL = ((self.dWL[1] + self.dWL[2]) / 2_f64);
                        allpasstemp = (self.alpXL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleL -= (self.aXL[(allpasstemp) as usize] * constallpass);
                        self.aXL[(self.alpXL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpXL = self.alpXL.wrapping_sub(1);
                        if ((self.alpXL < 0) || (self.alpXL > self.delayX)) {
                            self.alpXL = self.delayX;
                        }
                        inputSampleL += (self.aXL[(self.alpXL) as usize]);
                        self.dXL[2] = self.dXL[1];
                        self.dXL[1] = inputSampleL;
                        inputSampleL = ((self.dXL[1] + self.dXL[2]) / 2_f64);
                        allpasstemp = (self.alpYL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleL -= (self.aYL[(allpasstemp) as usize] * constallpass);
                        self.aYL[(self.alpYL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpYL = self.alpYL.wrapping_sub(1);
                        if ((self.alpYL < 0) || (self.alpYL > self.delayY)) {
                            self.alpYL = self.delayY;
                        }
                        inputSampleL += (self.aYL[(self.alpYL) as usize]);
                        self.dYL[2] = self.dYL[1];
                        self.dYL[1] = inputSampleL;
                        inputSampleL = ((self.dYL[1] + self.dYL[2]) / 2_f64);
                        allpasstemp = (self.alpZL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleL -= (self.aZL[(allpasstemp) as usize] * constallpass);
                        self.aZL[(self.alpZL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpZL = self.alpZL.wrapping_sub(1);
                        if ((self.alpZL < 0) || (self.alpZL > self.delayZ)) {
                            self.alpZL = self.delayZ;
                        }
                        inputSampleL += (self.aZL[(self.alpZL) as usize]);
                        self.dZL[2] = self.dZL[1];
                        self.dZL[1] = inputSampleL;
                        inputSampleL = ((self.dZL[1] + self.dZL[2]) / 2_f64);
                        allpasstemp = (self.outAL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleL -= (self.oAL[(allpasstemp) as usize] * constallpass);
                        self.oAL[(self.outAL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outAL = self.outAL.wrapping_sub(1);
                        if ((self.outAL < 0) || (self.outAL > self.delayA)) {
                            self.outAL = self.delayA;
                        }
                        inputSampleL += (self.oAL[(self.outAL) as usize]);
                        self.dAL[5] = self.dAL[4];
                        self.dAL[4] = inputSampleL;
                        inputSampleL = ((self.dAL[4] + self.dAL[5]) / 2_f64);
                        allpasstemp = (self.outBL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleL -= (self.oBL[(allpasstemp) as usize] * constallpass);
                        self.oBL[(self.outBL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outBL = self.outBL.wrapping_sub(1);
                        if ((self.outBL < 0) || (self.outBL > self.delayB)) {
                            self.outBL = self.delayB;
                        }
                        inputSampleL += (self.oBL[(self.outBL) as usize]);
                        self.dBL[5] = self.dBL[4];
                        self.dBL[4] = inputSampleL;
                        inputSampleL = ((self.dBL[4] + self.dBL[5]) / 2_f64);
                        allpasstemp = (self.outCL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleL -= (self.oCL[(allpasstemp) as usize] * constallpass);
                        self.oCL[(self.outCL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outCL = self.outCL.wrapping_sub(1);
                        if ((self.outCL < 0) || (self.outCL > self.delayC)) {
                            self.outCL = self.delayC;
                        }
                        inputSampleL += (self.oCL[(self.outCL) as usize]);
                        self.dCL[5] = self.dCL[4];
                        self.dCL[4] = inputSampleL;
                        inputSampleL = ((self.dCL[4] + self.dCL[5]) / 2_f64);
                        allpasstemp = (self.outDL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleL -= (self.oDL[(allpasstemp) as usize] * constallpass);
                        self.oDL[(self.outDL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outDL = self.outDL.wrapping_sub(1);
                        if ((self.outDL < 0) || (self.outDL > self.delayD)) {
                            self.outDL = self.delayD;
                        }
                        inputSampleL += (self.oDL[(self.outDL) as usize]);
                        self.dDL[5] = self.dDL[4];
                        self.dDL[4] = inputSampleL;
                        inputSampleL = ((self.dDL[4] + self.dDL[5]) / 2_f64);
                        allpasstemp = (self.outEL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleL -= (self.oEL[(allpasstemp) as usize] * constallpass);
                        self.oEL[(self.outEL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outEL = self.outEL.wrapping_sub(1);
                        if ((self.outEL < 0) || (self.outEL > self.delayE)) {
                            self.outEL = self.delayE;
                        }
                        inputSampleL += (self.oEL[(self.outEL) as usize]);
                        self.dEL[5] = self.dEL[4];
                        self.dEL[4] = inputSampleL;
                        inputSampleL = ((self.dEL[4] + self.dEL[5]) / 2_f64);
                        allpasstemp = (self.outFL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleL -= (self.oFL[(allpasstemp) as usize] * constallpass);
                        self.oFL[(self.outFL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outFL = self.outFL.wrapping_sub(1);
                        if ((self.outFL < 0) || (self.outFL > self.delayF)) {
                            self.outFL = self.delayF;
                        }
                        inputSampleL += (self.oFL[(self.outFL) as usize]);
                        self.dFL[5] = self.dFL[4];
                        self.dFL[4] = inputSampleL;
                        inputSampleL = ((self.dFL[4] + self.dFL[5]) / 2_f64);
                        allpasstemp = (self.outGL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleL -= (self.oGL[(allpasstemp) as usize] * constallpass);
                        self.oGL[(self.outGL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outGL = self.outGL.wrapping_sub(1);
                        if ((self.outGL < 0) || (self.outGL > self.delayG)) {
                            self.outGL = self.delayG;
                        }
                        inputSampleL += (self.oGL[(self.outGL) as usize]);
                        self.dGL[5] = self.dGL[4];
                        self.dGL[4] = inputSampleL;
                        inputSampleL = ((self.dGL[4] + self.dGL[5]) / 2_f64);
                        allpasstemp = (self.outHL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleL -= (self.oHL[(allpasstemp) as usize] * constallpass);
                        self.oHL[(self.outHL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outHL = self.outHL.wrapping_sub(1);
                        if ((self.outHL < 0) || (self.outHL > self.delayH)) {
                            self.outHL = self.delayH;
                        }
                        inputSampleL += (self.oHL[(self.outHL) as usize]);
                        self.dHL[5] = self.dHL[4];
                        self.dHL[4] = inputSampleL;
                        inputSampleL = ((self.dHL[4] + self.dHL[5]) / 2_f64);
                        allpasstemp = (self.outIL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleL -= (self.oIL[(allpasstemp) as usize] * constallpass);
                        self.oIL[(self.outIL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outIL = self.outIL.wrapping_sub(1);
                        if ((self.outIL < 0) || (self.outIL > self.delayI)) {
                            self.outIL = self.delayI;
                        }
                        inputSampleL += (self.oIL[(self.outIL) as usize]);
                        self.dIL[5] = self.dIL[4];
                        self.dIL[4] = inputSampleL;
                        inputSampleL = ((self.dIL[4] + self.dIL[5]) / 2_f64);
                        allpasstemp = (self.outJL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleL -= (self.oJL[(allpasstemp) as usize] * constallpass);
                        self.oJL[(self.outJL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outJL = self.outJL.wrapping_sub(1);
                        if ((self.outJL < 0) || (self.outJL > self.delayJ)) {
                            self.outJL = self.delayJ;
                        }
                        inputSampleL += (self.oJL[(self.outJL) as usize]);
                        self.dJL[5] = self.dJL[4];
                        self.dJL[4] = inputSampleL;
                        inputSampleL = ((self.dJL[4] + self.dJL[5]) / 2_f64);
                        allpasstemp = (self.outKL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleL -= (self.oKL[(allpasstemp) as usize] * constallpass);
                        self.oKL[(self.outKL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outKL = self.outKL.wrapping_sub(1);
                        if ((self.outKL < 0) || (self.outKL > self.delayK)) {
                            self.outKL = self.delayK;
                        }
                        inputSampleL += (self.oKL[(self.outKL) as usize]);
                        self.dKL[5] = self.dKL[4];
                        self.dKL[4] = inputSampleL;
                        inputSampleL = ((self.dKL[4] + self.dKL[5]) / 2_f64);
                        allpasstemp = (self.outLL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleL -= (self.oLL[(allpasstemp) as usize] * constallpass);
                        self.oLL[(self.outLL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outLL = self.outLL.wrapping_sub(1);
                        if ((self.outLL < 0) || (self.outLL > self.delayL)) {
                            self.outLL = self.delayL;
                        }
                        inputSampleL += (self.oLL[(self.outLL) as usize]);
                        self.dLL[5] = self.dLL[4];
                        self.dLL[4] = inputSampleL;
                        inputSampleL = ((self.dLL[4] + self.dLL[5]) / 2_f64);
                        allpasstemp = (self.outML).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleL -= (self.oML[(allpasstemp) as usize] * constallpass);
                        self.oML[(self.outML) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outML = self.outML.wrapping_sub(1);
                        if ((self.outML < 0) || (self.outML > self.delayM)) {
                            self.outML = self.delayM;
                        }
                        inputSampleL += (self.oML[(self.outML) as usize]);
                        self.dML[5] = self.dML[4];
                        self.dML[4] = inputSampleL;
                        inputSampleL = ((self.dML[4] + self.dML[5]) / 2_f64);
                        allpasstemp = (self.outNL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleL -= (self.oNL[(allpasstemp) as usize] * constallpass);
                        self.oNL[(self.outNL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outNL = self.outNL.wrapping_sub(1);
                        if ((self.outNL < 0) || (self.outNL > self.delayN)) {
                            self.outNL = self.delayN;
                        }
                        inputSampleL += (self.oNL[(self.outNL) as usize]);
                        self.dNL[5] = self.dNL[4];
                        self.dNL[4] = inputSampleL;
                        inputSampleL = ((self.dNL[4] + self.dNL[5]) / 2_f64);
                        allpasstemp = (self.outOL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleL -= (self.oOL[(allpasstemp) as usize] * constallpass);
                        self.oOL[(self.outOL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outOL = self.outOL.wrapping_sub(1);
                        if ((self.outOL < 0) || (self.outOL > self.delayO)) {
                            self.outOL = self.delayO;
                        }
                        inputSampleL += (self.oOL[(self.outOL) as usize]);
                        self.dOL[5] = self.dOL[4];
                        self.dOL[4] = inputSampleL;
                        inputSampleL = ((self.dOL[4] + self.dOL[5]) / 2_f64);
                        allpasstemp = (self.outPL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleL -= (self.oPL[(allpasstemp) as usize] * constallpass);
                        self.oPL[(self.outPL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outPL = self.outPL.wrapping_sub(1);
                        if ((self.outPL < 0) || (self.outPL > self.delayP)) {
                            self.outPL = self.delayP;
                        }
                        inputSampleL += (self.oPL[(self.outPL) as usize]);
                        self.dPL[5] = self.dPL[4];
                        self.dPL[4] = inputSampleL;
                        inputSampleL = ((self.dPL[4] + self.dPL[5]) / 2_f64);
                        allpasstemp = (self.outQL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleL -= (self.oQL[(allpasstemp) as usize] * constallpass);
                        self.oQL[(self.outQL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outQL = self.outQL.wrapping_sub(1);
                        if ((self.outQL < 0) || (self.outQL > self.delayQ)) {
                            self.outQL = self.delayQ;
                        }
                        inputSampleL += (self.oQL[(self.outQL) as usize]);
                        self.dQL[5] = self.dQL[4];
                        self.dQL[4] = inputSampleL;
                        inputSampleL = ((self.dQL[4] + self.dQL[5]) / 2_f64);
                        allpasstemp = (self.outRL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleL -= (self.oRL[(allpasstemp) as usize] * constallpass);
                        self.oRL[(self.outRL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outRL = self.outRL.wrapping_sub(1);
                        if ((self.outRL < 0) || (self.outRL > self.delayR)) {
                            self.outRL = self.delayR;
                        }
                        inputSampleL += (self.oRL[(self.outRL) as usize]);
                        self.dRL[5] = self.dRL[4];
                        self.dRL[4] = inputSampleL;
                        inputSampleL = ((self.dRL[4] + self.dRL[5]) / 2_f64);
                        allpasstemp = (self.outSL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleL -= (self.oSL[(allpasstemp) as usize] * constallpass);
                        self.oSL[(self.outSL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outSL = self.outSL.wrapping_sub(1);
                        if ((self.outSL < 0) || (self.outSL > self.delayS)) {
                            self.outSL = self.delayS;
                        }
                        inputSampleL += (self.oSL[(self.outSL) as usize]);
                        self.dSL[5] = self.dSL[4];
                        self.dSL[4] = inputSampleL;
                        inputSampleL = ((self.dSL[4] + self.dSL[5]) / 2_f64);
                        allpasstemp = (self.outTL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleL -= (self.oTL[(allpasstemp) as usize] * constallpass);
                        self.oTL[(self.outTL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outTL = self.outTL.wrapping_sub(1);
                        if ((self.outTL < 0) || (self.outTL > self.delayT)) {
                            self.outTL = self.delayT;
                        }
                        inputSampleL += (self.oTL[(self.outTL) as usize]);
                        self.dTL[5] = self.dTL[4];
                        self.dTL[4] = inputSampleL;
                        inputSampleL = ((self.dTL[4] + self.dTL[5]) / 2_f64);
                        allpasstemp = (self.outUL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleL -= (self.oUL[(allpasstemp) as usize] * constallpass);
                        self.oUL[(self.outUL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outUL = self.outUL.wrapping_sub(1);
                        if ((self.outUL < 0) || (self.outUL > self.delayU)) {
                            self.outUL = self.delayU;
                        }
                        inputSampleL += (self.oUL[(self.outUL) as usize]);
                        self.dUL[5] = self.dUL[4];
                        self.dUL[4] = inputSampleL;
                        inputSampleL = ((self.dUL[4] + self.dUL[5]) / 2_f64);
                        allpasstemp = (self.outVL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleL -= (self.oVL[(allpasstemp) as usize] * constallpass);
                        self.oVL[(self.outVL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outVL = self.outVL.wrapping_sub(1);
                        if ((self.outVL < 0) || (self.outVL > self.delayV)) {
                            self.outVL = self.delayV;
                        }
                        inputSampleL += (self.oVL[(self.outVL) as usize]);
                        self.dVL[5] = self.dVL[4];
                        self.dVL[4] = inputSampleL;
                        inputSampleL = ((self.dVL[4] + self.dVL[5]) / 2_f64);
                        allpasstemp = (self.outWL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleL -= (self.oWL[(allpasstemp) as usize] * constallpass);
                        self.oWL[(self.outWL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outWL = self.outWL.wrapping_sub(1);
                        if ((self.outWL < 0) || (self.outWL > self.delayW)) {
                            self.outWL = self.delayW;
                        }
                        inputSampleL += (self.oWL[(self.outWL) as usize]);
                        self.dWL[5] = self.dWL[4];
                        self.dWL[4] = inputSampleL;
                        inputSampleL = ((self.dWL[4] + self.dWL[5]) / 2_f64);
                        allpasstemp = (self.outXL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleL -= (self.oXL[(allpasstemp) as usize] * constallpass);
                        self.oXL[(self.outXL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outXL = self.outXL.wrapping_sub(1);
                        if ((self.outXL < 0) || (self.outXL > self.delayX)) {
                            self.outXL = self.delayX;
                        }
                        inputSampleL += (self.oXL[(self.outXL) as usize]);
                        self.dXL[5] = self.dXL[4];
                        self.dXL[4] = inputSampleL;
                        inputSampleL = ((self.dXL[4] + self.dXL[5]) / 2_f64);
                        allpasstemp = (self.outYL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleL -= (self.oYL[(allpasstemp) as usize] * constallpass);
                        self.oYL[(self.outYL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outYL = self.outYL.wrapping_sub(1);
                        if ((self.outYL < 0) || (self.outYL > self.delayY)) {
                            self.outYL = self.delayY;
                        }
                        inputSampleL += (self.oYL[(self.outYL) as usize]);
                        self.dYL[5] = self.dYL[4];
                        self.dYL[4] = inputSampleL;
                        inputSampleL = ((self.dYL[4] + self.dYL[5]) / 2_f64);
                        allpasstemp = (self.outZL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleL -= (self.oZL[(allpasstemp) as usize] * constallpass);
                        self.oZL[(self.outZL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outZL = self.outZL.wrapping_sub(1);
                        if ((self.outZL < 0) || (self.outZL > self.delayZ)) {
                            self.outZL = self.delayZ;
                        }
                        inputSampleL += (self.oZL[(self.outZL) as usize]);
                        self.dZL[5] = self.dZL[4];
                        self.dZL[4] = inputSampleL;
                        inputSampleL = ((self.dZL[4] + self.dZL[5]) / 2_f64);
                        break 'sw3;
                    }
                    6 => {
                        allpasstemp = (self.alpAL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleL -= (self.aAL[(allpasstemp) as usize] * constallpass);
                        self.aAL[(self.alpAL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpAL = self.alpAL.wrapping_sub(1);
                        if ((self.alpAL < 0) || (self.alpAL > self.delayA)) {
                            self.alpAL = self.delayA;
                        }
                        inputSampleL += (self.aAL[(self.alpAL) as usize]);
                        self.dAL[3] = self.dAL[2];
                        self.dAL[2] = self.dAL[1];
                        self.dAL[1] = inputSampleL;
                        inputSampleL = (((self.dAL[1] + self.dAL[2]) + self.dZL[3]) / 3_f64);
                        allpasstemp = (self.alpBL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleL -= (self.aBL[(allpasstemp) as usize] * constallpass);
                        self.aBL[(self.alpBL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpBL = self.alpBL.wrapping_sub(1);
                        if ((self.alpBL < 0) || (self.alpBL > self.delayB)) {
                            self.alpBL = self.delayB;
                        }
                        inputSampleL += (self.aBL[(self.alpBL) as usize]);
                        self.dBL[3] = self.dBL[2];
                        self.dBL[2] = self.dBL[1];
                        self.dBL[1] = inputSampleL;
                        inputSampleL = (((self.dBL[1] + self.dBL[2]) + self.dBL[3]) / 3_f64);
                        allpasstemp = (self.alpCL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleL -= (self.aCL[(allpasstemp) as usize] * constallpass);
                        self.aCL[(self.alpCL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpCL = self.alpCL.wrapping_sub(1);
                        if ((self.alpCL < 0) || (self.alpCL > self.delayC)) {
                            self.alpCL = self.delayC;
                        }
                        inputSampleL += (self.aCL[(self.alpCL) as usize]);
                        self.dCL[3] = self.dCL[2];
                        self.dCL[2] = self.dCL[1];
                        self.dCL[1] = inputSampleL;
                        inputSampleL = (((self.dCL[1] + self.dCL[2]) + self.dCL[3]) / 3_f64);
                        allpasstemp = (self.alpDL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleL -= (self.aDL[(allpasstemp) as usize] * constallpass);
                        self.aDL[(self.alpDL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpDL = self.alpDL.wrapping_sub(1);
                        if ((self.alpDL < 0) || (self.alpDL > self.delayD)) {
                            self.alpDL = self.delayD;
                        }
                        inputSampleL += (self.aDL[(self.alpDL) as usize]);
                        self.dDL[3] = self.dDL[2];
                        self.dDL[2] = self.dDL[1];
                        self.dDL[1] = inputSampleL;
                        inputSampleL = (((self.dDL[1] + self.dDL[2]) + self.dDL[3]) / 3_f64);
                        allpasstemp = (self.alpEL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleL -= (self.aEL[(allpasstemp) as usize] * constallpass);
                        self.aEL[(self.alpEL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpEL = self.alpEL.wrapping_sub(1);
                        if ((self.alpEL < 0) || (self.alpEL > self.delayE)) {
                            self.alpEL = self.delayE;
                        }
                        inputSampleL += (self.aEL[(self.alpEL) as usize]);
                        self.dEL[3] = self.dEL[2];
                        self.dEL[2] = self.dEL[1];
                        self.dEL[1] = inputSampleL;
                        inputSampleL = (((self.dEL[1] + self.dEL[2]) + self.dEL[3]) / 3_f64);
                        allpasstemp = (self.alpFL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleL -= (self.aFL[(allpasstemp) as usize] * constallpass);
                        self.aFL[(self.alpFL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpFL = self.alpFL.wrapping_sub(1);
                        if ((self.alpFL < 0) || (self.alpFL > self.delayF)) {
                            self.alpFL = self.delayF;
                        }
                        inputSampleL += (self.aFL[(self.alpFL) as usize]);
                        self.dFL[3] = self.dFL[2];
                        self.dFL[2] = self.dFL[1];
                        self.dFL[1] = inputSampleL;
                        inputSampleL = (((self.dFL[1] + self.dFL[2]) + self.dFL[3]) / 3_f64);
                        allpasstemp = (self.alpGL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleL -= (self.aGL[(allpasstemp) as usize] * constallpass);
                        self.aGL[(self.alpGL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpGL = self.alpGL.wrapping_sub(1);
                        if ((self.alpGL < 0) || (self.alpGL > self.delayG)) {
                            self.alpGL = self.delayG;
                        }
                        inputSampleL += (self.aGL[(self.alpGL) as usize]);
                        self.dGL[3] = self.dGL[2];
                        self.dGL[2] = self.dGL[1];
                        self.dGL[1] = inputSampleL;
                        inputSampleL = (((self.dGL[1] + self.dGL[2]) + self.dGL[3]) / 3_f64);
                        allpasstemp = (self.alpHL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleL -= (self.aHL[(allpasstemp) as usize] * constallpass);
                        self.aHL[(self.alpHL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpHL = self.alpHL.wrapping_sub(1);
                        if ((self.alpHL < 0) || (self.alpHL > self.delayH)) {
                            self.alpHL = self.delayH;
                        }
                        inputSampleL += (self.aHL[(self.alpHL) as usize]);
                        self.dHL[3] = self.dHL[2];
                        self.dHL[2] = self.dHL[1];
                        self.dHL[1] = inputSampleL;
                        inputSampleL = (((self.dHL[1] + self.dHL[2]) + self.dHL[3]) / 3_f64);
                        allpasstemp = (self.alpIL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleL -= (self.aIL[(allpasstemp) as usize] * constallpass);
                        self.aIL[(self.alpIL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpIL = self.alpIL.wrapping_sub(1);
                        if ((self.alpIL < 0) || (self.alpIL > self.delayI)) {
                            self.alpIL = self.delayI;
                        }
                        inputSampleL += (self.aIL[(self.alpIL) as usize]);
                        self.dIL[3] = self.dIL[2];
                        self.dIL[2] = self.dIL[1];
                        self.dIL[1] = inputSampleL;
                        inputSampleL = (((self.dIL[1] + self.dIL[2]) + self.dIL[3]) / 3_f64);
                        allpasstemp = (self.alpJL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleL -= (self.aJL[(allpasstemp) as usize] * constallpass);
                        self.aJL[(self.alpJL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpJL = self.alpJL.wrapping_sub(1);
                        if ((self.alpJL < 0) || (self.alpJL > self.delayJ)) {
                            self.alpJL = self.delayJ;
                        }
                        inputSampleL += (self.aJL[(self.alpJL) as usize]);
                        self.dJL[3] = self.dJL[2];
                        self.dJL[2] = self.dJL[1];
                        self.dJL[1] = inputSampleL;
                        inputSampleL = (((self.dJL[1] + self.dJL[2]) + self.dJL[3]) / 3_f64);
                        allpasstemp = (self.alpKL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleL -= (self.aKL[(allpasstemp) as usize] * constallpass);
                        self.aKL[(self.alpKL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpKL = self.alpKL.wrapping_sub(1);
                        if ((self.alpKL < 0) || (self.alpKL > self.delayK)) {
                            self.alpKL = self.delayK;
                        }
                        inputSampleL += (self.aKL[(self.alpKL) as usize]);
                        self.dKL[3] = self.dKL[2];
                        self.dKL[2] = self.dKL[1];
                        self.dKL[1] = inputSampleL;
                        inputSampleL = (((self.dKL[1] + self.dKL[2]) + self.dKL[3]) / 3_f64);
                        allpasstemp = (self.alpLL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleL -= (self.aLL[(allpasstemp) as usize] * constallpass);
                        self.aLL[(self.alpLL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpLL = self.alpLL.wrapping_sub(1);
                        if ((self.alpLL < 0) || (self.alpLL > self.delayL)) {
                            self.alpLL = self.delayL;
                        }
                        inputSampleL += (self.aLL[(self.alpLL) as usize]);
                        self.dLL[3] = self.dLL[2];
                        self.dLL[2] = self.dLL[1];
                        self.dLL[1] = inputSampleL;
                        inputSampleL = (((self.dLL[1] + self.dLL[2]) + self.dLL[3]) / 3_f64);
                        allpasstemp = (self.alpML).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleL -= (self.aML[(allpasstemp) as usize] * constallpass);
                        self.aML[(self.alpML) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpML = self.alpML.wrapping_sub(1);
                        if ((self.alpML < 0) || (self.alpML > self.delayM)) {
                            self.alpML = self.delayM;
                        }
                        inputSampleL += (self.aML[(self.alpML) as usize]);
                        self.dML[3] = self.dML[2];
                        self.dML[2] = self.dML[1];
                        self.dML[1] = inputSampleL;
                        inputSampleL = (((self.dML[1] + self.dML[2]) + self.dML[3]) / 3_f64);
                        allpasstemp = (self.alpNL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleL -= (self.aNL[(allpasstemp) as usize] * constallpass);
                        self.aNL[(self.alpNL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpNL = self.alpNL.wrapping_sub(1);
                        if ((self.alpNL < 0) || (self.alpNL > self.delayN)) {
                            self.alpNL = self.delayN;
                        }
                        inputSampleL += (self.aNL[(self.alpNL) as usize]);
                        self.dNL[3] = self.dNL[2];
                        self.dNL[2] = self.dNL[1];
                        self.dNL[1] = inputSampleL;
                        inputSampleL = (((self.dNL[1] + self.dNL[2]) + self.dNL[3]) / 3_f64);
                        allpasstemp = (self.alpOL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleL -= (self.aOL[(allpasstemp) as usize] * constallpass);
                        self.aOL[(self.alpOL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpOL = self.alpOL.wrapping_sub(1);
                        if ((self.alpOL < 0) || (self.alpOL > self.delayO)) {
                            self.alpOL = self.delayO;
                        }
                        inputSampleL += (self.aOL[(self.alpOL) as usize]);
                        self.dOL[3] = self.dOL[2];
                        self.dOL[2] = self.dOL[1];
                        self.dOL[1] = inputSampleL;
                        inputSampleL = (((self.dOL[1] + self.dOL[2]) + self.dOL[3]) / 3_f64);
                        allpasstemp = (self.alpPL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleL -= (self.aPL[(allpasstemp) as usize] * constallpass);
                        self.aPL[(self.alpPL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpPL = self.alpPL.wrapping_sub(1);
                        if ((self.alpPL < 0) || (self.alpPL > self.delayP)) {
                            self.alpPL = self.delayP;
                        }
                        inputSampleL += (self.aPL[(self.alpPL) as usize]);
                        self.dPL[3] = self.dPL[2];
                        self.dPL[2] = self.dPL[1];
                        self.dPL[1] = inputSampleL;
                        inputSampleL = (((self.dPL[1] + self.dPL[2]) + self.dPL[3]) / 3_f64);
                        allpasstemp = (self.alpQL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleL -= (self.aQL[(allpasstemp) as usize] * constallpass);
                        self.aQL[(self.alpQL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpQL = self.alpQL.wrapping_sub(1);
                        if ((self.alpQL < 0) || (self.alpQL > self.delayQ)) {
                            self.alpQL = self.delayQ;
                        }
                        inputSampleL += (self.aQL[(self.alpQL) as usize]);
                        self.dQL[3] = self.dQL[2];
                        self.dQL[2] = self.dQL[1];
                        self.dQL[1] = inputSampleL;
                        inputSampleL = (((self.dQL[1] + self.dQL[2]) + self.dQL[3]) / 3_f64);
                        allpasstemp = (self.alpRL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleL -= (self.aRL[(allpasstemp) as usize] * constallpass);
                        self.aRL[(self.alpRL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpRL = self.alpRL.wrapping_sub(1);
                        if ((self.alpRL < 0) || (self.alpRL > self.delayR)) {
                            self.alpRL = self.delayR;
                        }
                        inputSampleL += (self.aRL[(self.alpRL) as usize]);
                        self.dRL[3] = self.dRL[2];
                        self.dRL[2] = self.dRL[1];
                        self.dRL[1] = inputSampleL;
                        inputSampleL = (((self.dRL[1] + self.dRL[2]) + self.dRL[3]) / 3_f64);
                        allpasstemp = (self.alpSL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleL -= (self.aSL[(allpasstemp) as usize] * constallpass);
                        self.aSL[(self.alpSL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpSL = self.alpSL.wrapping_sub(1);
                        if ((self.alpSL < 0) || (self.alpSL > self.delayS)) {
                            self.alpSL = self.delayS;
                        }
                        inputSampleL += (self.aSL[(self.alpSL) as usize]);
                        self.dSL[3] = self.dSL[2];
                        self.dSL[2] = self.dSL[1];
                        self.dSL[1] = inputSampleL;
                        inputSampleL = (((self.dSL[1] + self.dSL[2]) + self.dSL[3]) / 3_f64);
                        allpasstemp = (self.alpTL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleL -= (self.aTL[(allpasstemp) as usize] * constallpass);
                        self.aTL[(self.alpTL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpTL = self.alpTL.wrapping_sub(1);
                        if ((self.alpTL < 0) || (self.alpTL > self.delayT)) {
                            self.alpTL = self.delayT;
                        }
                        inputSampleL += (self.aTL[(self.alpTL) as usize]);
                        self.dTL[3] = self.dTL[2];
                        self.dTL[2] = self.dTL[1];
                        self.dTL[1] = inputSampleL;
                        inputSampleL = (((self.dTL[1] + self.dTL[2]) + self.dTL[3]) / 3_f64);
                        allpasstemp = (self.alpUL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleL -= (self.aUL[(allpasstemp) as usize] * constallpass);
                        self.aUL[(self.alpUL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpUL = self.alpUL.wrapping_sub(1);
                        if ((self.alpUL < 0) || (self.alpUL > self.delayU)) {
                            self.alpUL = self.delayU;
                        }
                        inputSampleL += (self.aUL[(self.alpUL) as usize]);
                        self.dUL[3] = self.dUL[2];
                        self.dUL[2] = self.dUL[1];
                        self.dUL[1] = inputSampleL;
                        inputSampleL = (((self.dUL[1] + self.dUL[2]) + self.dUL[3]) / 3_f64);
                        allpasstemp = (self.alpVL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleL -= (self.aVL[(allpasstemp) as usize] * constallpass);
                        self.aVL[(self.alpVL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpVL = self.alpVL.wrapping_sub(1);
                        if ((self.alpVL < 0) || (self.alpVL > self.delayV)) {
                            self.alpVL = self.delayV;
                        }
                        inputSampleL += (self.aVL[(self.alpVL) as usize]);
                        self.dVL[3] = self.dVL[2];
                        self.dVL[2] = self.dVL[1];
                        self.dVL[1] = inputSampleL;
                        inputSampleL = (((self.dVL[1] + self.dVL[2]) + self.dVL[3]) / 3_f64);
                        allpasstemp = (self.alpWL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleL -= (self.aWL[(allpasstemp) as usize] * constallpass);
                        self.aWL[(self.alpWL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpWL = self.alpWL.wrapping_sub(1);
                        if ((self.alpWL < 0) || (self.alpWL > self.delayW)) {
                            self.alpWL = self.delayW;
                        }
                        inputSampleL += (self.aWL[(self.alpWL) as usize]);
                        self.dWL[3] = self.dWL[2];
                        self.dWL[2] = self.dWL[1];
                        self.dWL[1] = inputSampleL;
                        inputSampleL = (((self.dWL[1] + self.dWL[2]) + self.dWL[3]) / 3_f64);
                        allpasstemp = (self.alpXL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleL -= (self.aXL[(allpasstemp) as usize] * constallpass);
                        self.aXL[(self.alpXL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpXL = self.alpXL.wrapping_sub(1);
                        if ((self.alpXL < 0) || (self.alpXL > self.delayX)) {
                            self.alpXL = self.delayX;
                        }
                        inputSampleL += (self.aXL[(self.alpXL) as usize]);
                        self.dXL[3] = self.dXL[2];
                        self.dXL[2] = self.dXL[1];
                        self.dXL[1] = inputSampleL;
                        inputSampleL = (((self.dXL[1] + self.dXL[2]) + self.dXL[3]) / 3_f64);
                        allpasstemp = (self.alpYL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleL -= (self.aYL[(allpasstemp) as usize] * constallpass);
                        self.aYL[(self.alpYL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpYL = self.alpYL.wrapping_sub(1);
                        if ((self.alpYL < 0) || (self.alpYL > self.delayY)) {
                            self.alpYL = self.delayY;
                        }
                        inputSampleL += (self.aYL[(self.alpYL) as usize]);
                        self.dYL[3] = self.dYL[2];
                        self.dYL[2] = self.dYL[1];
                        self.dYL[1] = inputSampleL;
                        inputSampleL = (((self.dYL[1] + self.dYL[2]) + self.dYL[3]) / 3_f64);
                        allpasstemp = (self.alpZL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleL -= (self.aZL[(allpasstemp) as usize] * constallpass);
                        self.aZL[(self.alpZL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.alpZL = self.alpZL.wrapping_sub(1);
                        if ((self.alpZL < 0) || (self.alpZL > self.delayZ)) {
                            self.alpZL = self.delayZ;
                        }
                        inputSampleL += (self.aZL[(self.alpZL) as usize]);
                        self.dZL[3] = self.dZL[2];
                        self.dZL[2] = self.dZL[1];
                        self.dZL[1] = inputSampleL;
                        inputSampleL = (((self.dZL[1] + self.dZL[2]) + self.dZL[3]) / 3_f64);
                        allpasstemp = (self.outAL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleL -= (self.oAL[(allpasstemp) as usize] * constallpass);
                        self.oAL[(self.outAL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outAL = self.outAL.wrapping_sub(1);
                        if ((self.outAL < 0) || (self.outAL > self.delayA)) {
                            self.outAL = self.delayA;
                        }
                        inputSampleL += (self.oAL[(self.outAL) as usize]);
                        self.dAL[6] = self.dAL[5];
                        self.dAL[5] = self.dAL[4];
                        self.dAL[4] = inputSampleL;
                        inputSampleL = (((self.dCL[1] + self.dAL[5]) + self.dAL[6]) / 3_f64);
                        allpasstemp = (self.outBL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleL -= (self.oBL[(allpasstemp) as usize] * constallpass);
                        self.oBL[(self.outBL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outBL = self.outBL.wrapping_sub(1);
                        if ((self.outBL < 0) || (self.outBL > self.delayB)) {
                            self.outBL = self.delayB;
                        }
                        inputSampleL += (self.oBL[(self.outBL) as usize]);
                        self.dBL[6] = self.dBL[5];
                        self.dBL[5] = self.dBL[4];
                        self.dBL[4] = inputSampleL;
                        inputSampleL = (((self.dBL[4] + self.dBL[5]) + self.dBL[6]) / 3_f64);
                        allpasstemp = (self.outCL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleL -= (self.oCL[(allpasstemp) as usize] * constallpass);
                        self.oCL[(self.outCL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outCL = self.outCL.wrapping_sub(1);
                        if ((self.outCL < 0) || (self.outCL > self.delayC)) {
                            self.outCL = self.delayC;
                        }
                        inputSampleL += (self.oCL[(self.outCL) as usize]);
                        self.dCL[6] = self.dCL[5];
                        self.dCL[5] = self.dCL[4];
                        self.dCL[4] = inputSampleL;
                        inputSampleL = (((self.dCL[4] + self.dCL[5]) + self.dCL[6]) / 3_f64);
                        allpasstemp = (self.outDL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleL -= (self.oDL[(allpasstemp) as usize] * constallpass);
                        self.oDL[(self.outDL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outDL = self.outDL.wrapping_sub(1);
                        if ((self.outDL < 0) || (self.outDL > self.delayD)) {
                            self.outDL = self.delayD;
                        }
                        inputSampleL += (self.oDL[(self.outDL) as usize]);
                        self.dDL[6] = self.dDL[5];
                        self.dDL[5] = self.dDL[4];
                        self.dDL[4] = inputSampleL;
                        inputSampleL = (((self.dDL[4] + self.dDL[5]) + self.dDL[6]) / 3_f64);
                        allpasstemp = (self.outEL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleL -= (self.oEL[(allpasstemp) as usize] * constallpass);
                        self.oEL[(self.outEL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outEL = self.outEL.wrapping_sub(1);
                        if ((self.outEL < 0) || (self.outEL > self.delayE)) {
                            self.outEL = self.delayE;
                        }
                        inputSampleL += (self.oEL[(self.outEL) as usize]);
                        self.dEL[6] = self.dEL[5];
                        self.dEL[5] = self.dEL[4];
                        self.dEL[4] = inputSampleL;
                        inputSampleL = (((self.dEL[4] + self.dEL[5]) + self.dEL[6]) / 3_f64);
                        allpasstemp = (self.outFL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleL -= (self.oFL[(allpasstemp) as usize] * constallpass);
                        self.oFL[(self.outFL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outFL = self.outFL.wrapping_sub(1);
                        if ((self.outFL < 0) || (self.outFL > self.delayF)) {
                            self.outFL = self.delayF;
                        }
                        inputSampleL += (self.oFL[(self.outFL) as usize]);
                        self.dFL[6] = self.dFL[5];
                        self.dFL[5] = self.dFL[4];
                        self.dFL[4] = inputSampleL;
                        inputSampleL = (((self.dFL[4] + self.dFL[5]) + self.dFL[6]) / 3_f64);
                        allpasstemp = (self.outGL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleL -= (self.oGL[(allpasstemp) as usize] * constallpass);
                        self.oGL[(self.outGL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outGL = self.outGL.wrapping_sub(1);
                        if ((self.outGL < 0) || (self.outGL > self.delayG)) {
                            self.outGL = self.delayG;
                        }
                        inputSampleL += (self.oGL[(self.outGL) as usize]);
                        self.dGL[6] = self.dGL[5];
                        self.dGL[5] = self.dGL[4];
                        self.dGL[4] = inputSampleL;
                        inputSampleL = (((self.dGL[4] + self.dGL[5]) + self.dGL[6]) / 3_f64);
                        allpasstemp = (self.outHL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleL -= (self.oHL[(allpasstemp) as usize] * constallpass);
                        self.oHL[(self.outHL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outHL = self.outHL.wrapping_sub(1);
                        if ((self.outHL < 0) || (self.outHL > self.delayH)) {
                            self.outHL = self.delayH;
                        }
                        inputSampleL += (self.oHL[(self.outHL) as usize]);
                        self.dHL[6] = self.dHL[5];
                        self.dHL[5] = self.dHL[4];
                        self.dHL[4] = inputSampleL;
                        inputSampleL = (((self.dHL[4] + self.dHL[5]) + self.dHL[6]) / 3_f64);
                        allpasstemp = (self.outIL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleL -= (self.oIL[(allpasstemp) as usize] * constallpass);
                        self.oIL[(self.outIL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outIL = self.outIL.wrapping_sub(1);
                        if ((self.outIL < 0) || (self.outIL > self.delayI)) {
                            self.outIL = self.delayI;
                        }
                        inputSampleL += (self.oIL[(self.outIL) as usize]);
                        self.dIL[6] = self.dIL[5];
                        self.dIL[5] = self.dIL[4];
                        self.dIL[4] = inputSampleL;
                        inputSampleL = (((self.dIL[4] + self.dIL[5]) + self.dIL[6]) / 3_f64);
                        allpasstemp = (self.outJL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleL -= (self.oJL[(allpasstemp) as usize] * constallpass);
                        self.oJL[(self.outJL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outJL = self.outJL.wrapping_sub(1);
                        if ((self.outJL < 0) || (self.outJL > self.delayJ)) {
                            self.outJL = self.delayJ;
                        }
                        inputSampleL += (self.oJL[(self.outJL) as usize]);
                        self.dJL[6] = self.dJL[5];
                        self.dJL[5] = self.dJL[4];
                        self.dJL[4] = inputSampleL;
                        inputSampleL = (((self.dJL[4] + self.dJL[5]) + self.dJL[6]) / 3_f64);
                        allpasstemp = (self.outKL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleL -= (self.oKL[(allpasstemp) as usize] * constallpass);
                        self.oKL[(self.outKL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outKL = self.outKL.wrapping_sub(1);
                        if ((self.outKL < 0) || (self.outKL > self.delayK)) {
                            self.outKL = self.delayK;
                        }
                        inputSampleL += (self.oKL[(self.outKL) as usize]);
                        self.dKL[6] = self.dKL[5];
                        self.dKL[5] = self.dKL[4];
                        self.dKL[4] = inputSampleL;
                        inputSampleL = (((self.dKL[4] + self.dKL[5]) + self.dKL[6]) / 3_f64);
                        allpasstemp = (self.outLL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleL -= (self.oLL[(allpasstemp) as usize] * constallpass);
                        self.oLL[(self.outLL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outLL = self.outLL.wrapping_sub(1);
                        if ((self.outLL < 0) || (self.outLL > self.delayL)) {
                            self.outLL = self.delayL;
                        }
                        inputSampleL += (self.oLL[(self.outLL) as usize]);
                        self.dLL[6] = self.dLL[5];
                        self.dLL[5] = self.dLL[4];
                        self.dLL[4] = inputSampleL;
                        inputSampleL = (((self.dLL[4] + self.dLL[5]) + self.dLL[6]) / 3_f64);
                        allpasstemp = (self.outML).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleL -= (self.oML[(allpasstemp) as usize] * constallpass);
                        self.oML[(self.outML) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outML = self.outML.wrapping_sub(1);
                        if ((self.outML < 0) || (self.outML > self.delayM)) {
                            self.outML = self.delayM;
                        }
                        inputSampleL += (self.oML[(self.outML) as usize]);
                        self.dML[6] = self.dML[5];
                        self.dML[5] = self.dML[4];
                        self.dML[4] = inputSampleL;
                        inputSampleL = (((self.dML[4] + self.dML[5]) + self.dML[6]) / 3_f64);
                        allpasstemp = (self.outNL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleL -= (self.oNL[(allpasstemp) as usize] * constallpass);
                        self.oNL[(self.outNL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outNL = self.outNL.wrapping_sub(1);
                        if ((self.outNL < 0) || (self.outNL > self.delayN)) {
                            self.outNL = self.delayN;
                        }
                        inputSampleL += (self.oNL[(self.outNL) as usize]);
                        self.dNL[6] = self.dNL[5];
                        self.dNL[5] = self.dNL[4];
                        self.dNL[4] = inputSampleL;
                        inputSampleL = (((self.dNL[4] + self.dNL[5]) + self.dNL[6]) / 3_f64);
                        allpasstemp = (self.outOL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleL -= (self.oOL[(allpasstemp) as usize] * constallpass);
                        self.oOL[(self.outOL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outOL = self.outOL.wrapping_sub(1);
                        if ((self.outOL < 0) || (self.outOL > self.delayO)) {
                            self.outOL = self.delayO;
                        }
                        inputSampleL += (self.oOL[(self.outOL) as usize]);
                        self.dOL[6] = self.dOL[5];
                        self.dOL[5] = self.dOL[4];
                        self.dOL[4] = inputSampleL;
                        inputSampleL = (((self.dOL[4] + self.dOL[5]) + self.dOL[6]) / 3_f64);
                        allpasstemp = (self.outPL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleL -= (self.oPL[(allpasstemp) as usize] * constallpass);
                        self.oPL[(self.outPL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outPL = self.outPL.wrapping_sub(1);
                        if ((self.outPL < 0) || (self.outPL > self.delayP)) {
                            self.outPL = self.delayP;
                        }
                        inputSampleL += (self.oPL[(self.outPL) as usize]);
                        self.dPL[6] = self.dPL[5];
                        self.dPL[5] = self.dPL[4];
                        self.dPL[4] = inputSampleL;
                        inputSampleL = (((self.dPL[4] + self.dPL[5]) + self.dPL[6]) / 3_f64);
                        allpasstemp = (self.outQL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleL -= (self.oQL[(allpasstemp) as usize] * constallpass);
                        self.oQL[(self.outQL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outQL = self.outQL.wrapping_sub(1);
                        if ((self.outQL < 0) || (self.outQL > self.delayQ)) {
                            self.outQL = self.delayQ;
                        }
                        inputSampleL += (self.oQL[(self.outQL) as usize]);
                        self.dQL[6] = self.dQL[5];
                        self.dQL[5] = self.dQL[4];
                        self.dQL[4] = inputSampleL;
                        inputSampleL = (((self.dQL[4] + self.dQL[5]) + self.dQL[6]) / 3_f64);
                        allpasstemp = (self.outRL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleL -= (self.oRL[(allpasstemp) as usize] * constallpass);
                        self.oRL[(self.outRL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outRL = self.outRL.wrapping_sub(1);
                        if ((self.outRL < 0) || (self.outRL > self.delayR)) {
                            self.outRL = self.delayR;
                        }
                        inputSampleL += (self.oRL[(self.outRL) as usize]);
                        self.dRL[6] = self.dRL[5];
                        self.dRL[5] = self.dRL[4];
                        self.dRL[4] = inputSampleL;
                        inputSampleL = (((self.dRL[4] + self.dRL[5]) + self.dRL[6]) / 3_f64);
                        allpasstemp = (self.outSL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleL -= (self.oSL[(allpasstemp) as usize] * constallpass);
                        self.oSL[(self.outSL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outSL = self.outSL.wrapping_sub(1);
                        if ((self.outSL < 0) || (self.outSL > self.delayS)) {
                            self.outSL = self.delayS;
                        }
                        inputSampleL += (self.oSL[(self.outSL) as usize]);
                        self.dSL[6] = self.dSL[5];
                        self.dSL[5] = self.dSL[4];
                        self.dSL[4] = inputSampleL;
                        inputSampleL = (((self.dSL[4] + self.dSL[5]) + self.dSL[6]) / 3_f64);
                        allpasstemp = (self.outTL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleL -= (self.oTL[(allpasstemp) as usize] * constallpass);
                        self.oTL[(self.outTL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outTL = self.outTL.wrapping_sub(1);
                        if ((self.outTL < 0) || (self.outTL > self.delayT)) {
                            self.outTL = self.delayT;
                        }
                        inputSampleL += (self.oTL[(self.outTL) as usize]);
                        self.dTL[6] = self.dTL[5];
                        self.dTL[5] = self.dTL[4];
                        self.dTL[4] = inputSampleL;
                        inputSampleL = (((self.dTL[4] + self.dTL[5]) + self.dTL[6]) / 3_f64);
                        allpasstemp = (self.outUL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleL -= (self.oUL[(allpasstemp) as usize] * constallpass);
                        self.oUL[(self.outUL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outUL = self.outUL.wrapping_sub(1);
                        if ((self.outUL < 0) || (self.outUL > self.delayU)) {
                            self.outUL = self.delayU;
                        }
                        inputSampleL += (self.oUL[(self.outUL) as usize]);
                        self.dUL[6] = self.dUL[5];
                        self.dUL[5] = self.dUL[4];
                        self.dUL[4] = inputSampleL;
                        inputSampleL = (((self.dUL[4] + self.dUL[5]) + self.dUL[6]) / 3_f64);
                        allpasstemp = (self.outVL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleL -= (self.oVL[(allpasstemp) as usize] * constallpass);
                        self.oVL[(self.outVL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outVL = self.outVL.wrapping_sub(1);
                        if ((self.outVL < 0) || (self.outVL > self.delayV)) {
                            self.outVL = self.delayV;
                        }
                        inputSampleL += (self.oVL[(self.outVL) as usize]);
                        self.dVL[6] = self.dVL[5];
                        self.dVL[5] = self.dVL[4];
                        self.dVL[4] = inputSampleL;
                        inputSampleL = (((self.dVL[4] + self.dVL[5]) + self.dVL[6]) / 3_f64);
                        allpasstemp = (self.outWL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleL -= (self.oWL[(allpasstemp) as usize] * constallpass);
                        self.oWL[(self.outWL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outWL = self.outWL.wrapping_sub(1);
                        if ((self.outWL < 0) || (self.outWL > self.delayW)) {
                            self.outWL = self.delayW;
                        }
                        inputSampleL += (self.oWL[(self.outWL) as usize]);
                        self.dWL[6] = self.dWL[5];
                        self.dWL[5] = self.dWL[4];
                        self.dWL[4] = inputSampleL;
                        inputSampleL = (((self.dWL[4] + self.dWL[5]) + self.dWL[6]) / 3_f64);
                        allpasstemp = (self.outXL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleL -= (self.oXL[(allpasstemp) as usize] * constallpass);
                        self.oXL[(self.outXL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outXL = self.outXL.wrapping_sub(1);
                        if ((self.outXL < 0) || (self.outXL > self.delayX)) {
                            self.outXL = self.delayX;
                        }
                        inputSampleL += (self.oXL[(self.outXL) as usize]);
                        self.dXL[6] = self.dXL[5];
                        self.dXL[5] = self.dXL[4];
                        self.dXL[4] = inputSampleL;
                        inputSampleL = (((self.dXL[4] + self.dXL[5]) + self.dXL[6]) / 3_f64);
                        allpasstemp = (self.outYL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleL -= (self.oYL[(allpasstemp) as usize] * constallpass);
                        self.oYL[(self.outYL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outYL = self.outYL.wrapping_sub(1);
                        if ((self.outYL < 0) || (self.outYL > self.delayY)) {
                            self.outYL = self.delayY;
                        }
                        inputSampleL += (self.oYL[(self.outYL) as usize]);
                        self.dYL[6] = self.dYL[5];
                        self.dYL[5] = self.dYL[4];
                        self.dYL[4] = inputSampleL;
                        inputSampleL = (((self.dYL[4] + self.dYL[5]) + self.dYL[6]) / 3_f64);
                        allpasstemp = (self.outZL).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleL -= (self.oZL[(allpasstemp) as usize] * constallpass);
                        self.oZL[(self.outZL) as usize] = inputSampleL;
                        inputSampleL *= constallpass;
                        self.outZL = self.outZL.wrapping_sub(1);
                        if ((self.outZL < 0) || (self.outZL > self.delayZ)) {
                            self.outZL = self.delayZ;
                        }
                        inputSampleL += (self.oZL[(self.outZL) as usize]);
                        self.dZL[6] = self.dZL[5];
                        self.dZL[5] = self.dZL[4];
                        self.dZL[4] = inputSampleL;
                        inputSampleL = ((self.dZL[4] + self.dZL[5]) + self.dZL[6]);
                        break 'sw3;
                    }
                    _ => {}
                }
            }
            'sw4: {
                let __sw = verbtype;
                match __sw {
                    1 => {
                        allpasstemp = (self.alpAR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleR -= (self.aAR[(allpasstemp) as usize] * constallpass);
                        self.aAR[(self.alpAR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpAR = self.alpAR.wrapping_sub(1);
                        if ((self.alpAR < 0) || (self.alpAR > self.delayA)) {
                            self.alpAR = self.delayA;
                        }
                        inputSampleR += (self.aAR[(self.alpAR) as usize]);
                        self.dAR[3] = self.dAR[2];
                        self.dAR[2] = self.dAR[1];
                        self.dAR[1] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dAR[2]) + self.dAR[3]) / 3_f64);
                        allpasstemp = (self.alpBR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleR -= (self.aBR[(allpasstemp) as usize] * constallpass);
                        self.aBR[(self.alpBR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpBR = self.alpBR.wrapping_sub(1);
                        if ((self.alpBR < 0) || (self.alpBR > self.delayB)) {
                            self.alpBR = self.delayB;
                        }
                        inputSampleR += (self.aBR[(self.alpBR) as usize]);
                        self.dBR[3] = self.dBR[2];
                        self.dBR[2] = self.dBR[1];
                        self.dBR[1] = inputSampleR;
                        inputSampleR = (((self.dBR[1] + self.dBR[2]) + self.dBR[3]) / 3_f64);
                        allpasstemp = (self.alpCR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleR -= (self.aCR[(allpasstemp) as usize] * constallpass);
                        self.aCR[(self.alpCR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpCR = self.alpCR.wrapping_sub(1);
                        if ((self.alpCR < 0) || (self.alpCR > self.delayC)) {
                            self.alpCR = self.delayC;
                        }
                        inputSampleR += (self.aCR[(self.alpCR) as usize]);
                        self.dCR[3] = self.dCR[2];
                        self.dCR[2] = self.dCR[1];
                        self.dCR[1] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dCR[2]) + self.dCR[3]) / 3_f64);
                        allpasstemp = (self.alpDR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleR -= (self.aDR[(allpasstemp) as usize] * constallpass);
                        self.aDR[(self.alpDR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpDR = self.alpDR.wrapping_sub(1);
                        if ((self.alpDR < 0) || (self.alpDR > self.delayD)) {
                            self.alpDR = self.delayD;
                        }
                        inputSampleR += (self.aDR[(self.alpDR) as usize]);
                        self.dDR[3] = self.dDR[2];
                        self.dDR[2] = self.dDR[1];
                        self.dDR[1] = inputSampleR;
                        inputSampleR = (((self.dDR[1] + self.dDR[2]) + self.dDR[3]) / 3_f64);
                        allpasstemp = (self.alpER).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleR -= (self.aER[(allpasstemp) as usize] * constallpass);
                        self.aER[(self.alpER) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpER = self.alpER.wrapping_sub(1);
                        if ((self.alpER < 0) || (self.alpER > self.delayE)) {
                            self.alpER = self.delayE;
                        }
                        inputSampleR += (self.aER[(self.alpER) as usize]);
                        self.dER[3] = self.dER[2];
                        self.dER[2] = self.dER[1];
                        self.dER[1] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dER[2]) + self.dER[3]) / 3_f64);
                        allpasstemp = (self.alpFR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleR -= (self.aFR[(allpasstemp) as usize] * constallpass);
                        self.aFR[(self.alpFR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpFR = self.alpFR.wrapping_sub(1);
                        if ((self.alpFR < 0) || (self.alpFR > self.delayF)) {
                            self.alpFR = self.delayF;
                        }
                        inputSampleR += (self.aFR[(self.alpFR) as usize]);
                        self.dFR[3] = self.dFR[2];
                        self.dFR[2] = self.dFR[1];
                        self.dFR[1] = inputSampleR;
                        inputSampleR = (((self.dFR[1] + self.dFR[2]) + self.dFR[3]) / 3_f64);
                        allpasstemp = (self.alpGR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleR -= (self.aGR[(allpasstemp) as usize] * constallpass);
                        self.aGR[(self.alpGR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpGR = self.alpGR.wrapping_sub(1);
                        if ((self.alpGR < 0) || (self.alpGR > self.delayG)) {
                            self.alpGR = self.delayG;
                        }
                        inputSampleR += (self.aGR[(self.alpGR) as usize]);
                        self.dGR[3] = self.dGR[2];
                        self.dGR[2] = self.dGR[1];
                        self.dGR[1] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dGR[2]) + self.dGR[3]) / 3_f64);
                        allpasstemp = (self.alpHR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleR -= (self.aHR[(allpasstemp) as usize] * constallpass);
                        self.aHR[(self.alpHR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpHR = self.alpHR.wrapping_sub(1);
                        if ((self.alpHR < 0) || (self.alpHR > self.delayH)) {
                            self.alpHR = self.delayH;
                        }
                        inputSampleR += (self.aHR[(self.alpHR) as usize]);
                        self.dHR[3] = self.dHR[2];
                        self.dHR[2] = self.dHR[1];
                        self.dHR[1] = inputSampleR;
                        inputSampleR = (((self.dHR[1] + self.dHR[2]) + self.dHR[3]) / 3_f64);
                        allpasstemp = (self.alpIR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleR -= (self.aIR[(allpasstemp) as usize] * constallpass);
                        self.aIR[(self.alpIR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpIR = self.alpIR.wrapping_sub(1);
                        if ((self.alpIR < 0) || (self.alpIR > self.delayI)) {
                            self.alpIR = self.delayI;
                        }
                        inputSampleR += (self.aIR[(self.alpIR) as usize]);
                        self.dIR[3] = self.dIR[2];
                        self.dIR[2] = self.dIR[1];
                        self.dIR[1] = inputSampleR;
                        inputSampleR = (((self.dIR[1] + self.dIR[2]) + self.dIR[3]) / 3_f64);
                        allpasstemp = (self.alpJR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleR -= (self.aJR[(allpasstemp) as usize] * constallpass);
                        self.aJR[(self.alpJR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpJR = self.alpJR.wrapping_sub(1);
                        if ((self.alpJR < 0) || (self.alpJR > self.delayJ)) {
                            self.alpJR = self.delayJ;
                        }
                        inputSampleR += (self.aJR[(self.alpJR) as usize]);
                        self.dJR[3] = self.dJR[2];
                        self.dJR[2] = self.dJR[1];
                        self.dJR[1] = inputSampleR;
                        inputSampleR = (((self.dJR[1] + self.dJR[2]) + self.dJR[3]) / 3_f64);
                        allpasstemp = (self.alpKR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleR -= (self.aKR[(allpasstemp) as usize] * constallpass);
                        self.aKR[(self.alpKR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpKR = self.alpKR.wrapping_sub(1);
                        if ((self.alpKR < 0) || (self.alpKR > self.delayK)) {
                            self.alpKR = self.delayK;
                        }
                        inputSampleR += (self.aKR[(self.alpKR) as usize]);
                        self.dKR[3] = self.dKR[2];
                        self.dKR[2] = self.dKR[1];
                        self.dKR[1] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dKR[2]) + self.dKR[3]) / 3_f64);
                        allpasstemp = (self.alpLR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleR -= (self.aLR[(allpasstemp) as usize] * constallpass);
                        self.aLR[(self.alpLR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpLR = self.alpLR.wrapping_sub(1);
                        if ((self.alpLR < 0) || (self.alpLR > self.delayL)) {
                            self.alpLR = self.delayL;
                        }
                        inputSampleR += (self.aLR[(self.alpLR) as usize]);
                        self.dLR[3] = self.dLR[2];
                        self.dLR[2] = self.dLR[1];
                        self.dLR[1] = inputSampleR;
                        inputSampleR = (((self.dLR[1] + self.dLR[2]) + self.dLR[3]) / 3_f64);
                        allpasstemp = (self.alpMR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleR -= (self.aMR[(allpasstemp) as usize] * constallpass);
                        self.aMR[(self.alpMR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpMR = self.alpMR.wrapping_sub(1);
                        if ((self.alpMR < 0) || (self.alpMR > self.delayM)) {
                            self.alpMR = self.delayM;
                        }
                        inputSampleR += (self.aMR[(self.alpMR) as usize]);
                        self.dMR[3] = self.dMR[2];
                        self.dMR[2] = self.dMR[1];
                        self.dMR[1] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dMR[2]) + self.dMR[3]) / 3_f64);
                        allpasstemp = (self.alpNR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleR -= (self.aNR[(allpasstemp) as usize] * constallpass);
                        self.aNR[(self.alpNR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpNR = self.alpNR.wrapping_sub(1);
                        if ((self.alpNR < 0) || (self.alpNR > self.delayN)) {
                            self.alpNR = self.delayN;
                        }
                        inputSampleR += (self.aNR[(self.alpNR) as usize]);
                        self.dNR[3] = self.dNR[2];
                        self.dNR[2] = self.dNR[1];
                        self.dNR[1] = inputSampleR;
                        inputSampleR = (((self.dNR[1] + self.dNR[2]) + self.dNR[3]) / 3_f64);
                        allpasstemp = (self.alpOR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleR -= (self.aOR[(allpasstemp) as usize] * constallpass);
                        self.aOR[(self.alpOR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpOR = self.alpOR.wrapping_sub(1);
                        if ((self.alpOR < 0) || (self.alpOR > self.delayO)) {
                            self.alpOR = self.delayO;
                        }
                        inputSampleR += (self.aOR[(self.alpOR) as usize]);
                        self.dOR[3] = self.dOR[2];
                        self.dOR[2] = self.dOR[1];
                        self.dOR[1] = inputSampleR;
                        inputSampleR = (((self.dOR[1] + self.dOR[2]) + self.dOR[3]) / 3_f64);
                        allpasstemp = (self.alpPR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleR -= (self.aPR[(allpasstemp) as usize] * constallpass);
                        self.aPR[(self.alpPR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpPR = self.alpPR.wrapping_sub(1);
                        if ((self.alpPR < 0) || (self.alpPR > self.delayP)) {
                            self.alpPR = self.delayP;
                        }
                        inputSampleR += (self.aPR[(self.alpPR) as usize]);
                        self.dPR[3] = self.dPR[2];
                        self.dPR[2] = self.dPR[1];
                        self.dPR[1] = inputSampleR;
                        inputSampleR = (((self.dPR[1] + self.dPR[2]) + self.dPR[3]) / 3_f64);
                        allpasstemp = (self.alpQR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleR -= (self.aQR[(allpasstemp) as usize] * constallpass);
                        self.aQR[(self.alpQR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpQR = self.alpQR.wrapping_sub(1);
                        if ((self.alpQR < 0) || (self.alpQR > self.delayQ)) {
                            self.alpQR = self.delayQ;
                        }
                        inputSampleR += (self.aQR[(self.alpQR) as usize]);
                        self.dQR[3] = self.dQR[2];
                        self.dQR[2] = self.dQR[1];
                        self.dQR[1] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dQR[2]) + self.dQR[3]) / 3_f64);
                        allpasstemp = (self.alpRR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleR -= (self.aRR[(allpasstemp) as usize] * constallpass);
                        self.aRR[(self.alpRR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpRR = self.alpRR.wrapping_sub(1);
                        if ((self.alpRR < 0) || (self.alpRR > self.delayR)) {
                            self.alpRR = self.delayR;
                        }
                        inputSampleR += (self.aRR[(self.alpRR) as usize]);
                        self.dRR[3] = self.dRR[2];
                        self.dRR[2] = self.dRR[1];
                        self.dRR[1] = inputSampleR;
                        inputSampleR = (((self.dRR[1] + self.dRR[2]) + self.dRR[3]) / 3_f64);
                        allpasstemp = (self.alpSR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleR -= (self.aSR[(allpasstemp) as usize] * constallpass);
                        self.aSR[(self.alpSR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpSR = self.alpSR.wrapping_sub(1);
                        if ((self.alpSR < 0) || (self.alpSR > self.delayS)) {
                            self.alpSR = self.delayS;
                        }
                        inputSampleR += (self.aSR[(self.alpSR) as usize]);
                        self.dSR[3] = self.dSR[2];
                        self.dSR[2] = self.dSR[1];
                        self.dSR[1] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dSR[2]) + self.dSR[3]) / 3_f64);
                        allpasstemp = (self.alpTR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleR -= (self.aTR[(allpasstemp) as usize] * constallpass);
                        self.aTR[(self.alpTR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpTR = self.alpTR.wrapping_sub(1);
                        if ((self.alpTR < 0) || (self.alpTR > self.delayT)) {
                            self.alpTR = self.delayT;
                        }
                        inputSampleR += (self.aTR[(self.alpTR) as usize]);
                        self.dTR[3] = self.dTR[2];
                        self.dTR[2] = self.dTR[1];
                        self.dTR[1] = inputSampleR;
                        inputSampleR = (((self.dTR[1] + self.dTR[2]) + self.dTR[3]) / 3_f64);
                        allpasstemp = (self.alpUR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleR -= (self.aUR[(allpasstemp) as usize] * constallpass);
                        self.aUR[(self.alpUR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpUR = self.alpUR.wrapping_sub(1);
                        if ((self.alpUR < 0) || (self.alpUR > self.delayU)) {
                            self.alpUR = self.delayU;
                        }
                        inputSampleR += (self.aUR[(self.alpUR) as usize]);
                        self.dUR[3] = self.dUR[2];
                        self.dUR[2] = self.dUR[1];
                        self.dUR[1] = inputSampleR;
                        inputSampleR = (((self.dUR[1] + self.dUR[2]) + self.dUR[3]) / 3_f64);
                        allpasstemp = (self.alpVR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleR -= (self.aVR[(allpasstemp) as usize] * constallpass);
                        self.aVR[(self.alpVR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpVR = self.alpVR.wrapping_sub(1);
                        if ((self.alpVR < 0) || (self.alpVR > self.delayV)) {
                            self.alpVR = self.delayV;
                        }
                        inputSampleR += (self.aVR[(self.alpVR) as usize]);
                        self.dVR[3] = self.dVR[2];
                        self.dVR[2] = self.dVR[1];
                        self.dVR[1] = inputSampleR;
                        inputSampleR = (((self.dVR[1] + self.dVR[2]) + self.dVR[3]) / 3_f64);
                        allpasstemp = (self.alpWR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleR -= (self.aWR[(allpasstemp) as usize] * constallpass);
                        self.aWR[(self.alpWR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpWR = self.alpWR.wrapping_sub(1);
                        if ((self.alpWR < 0) || (self.alpWR > self.delayW)) {
                            self.alpWR = self.delayW;
                        }
                        inputSampleR += (self.aWR[(self.alpWR) as usize]);
                        self.dWR[3] = self.dWR[2];
                        self.dWR[2] = self.dWR[1];
                        self.dWR[1] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dWR[2]) + self.dWR[3]) / 3_f64);
                        allpasstemp = (self.alpXR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleR -= (self.aXR[(allpasstemp) as usize] * constallpass);
                        self.aXR[(self.alpXR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpXR = self.alpXR.wrapping_sub(1);
                        if ((self.alpXR < 0) || (self.alpXR > self.delayX)) {
                            self.alpXR = self.delayX;
                        }
                        inputSampleR += (self.aXR[(self.alpXR) as usize]);
                        self.dXR[3] = self.dXR[2];
                        self.dXR[2] = self.dXR[1];
                        self.dXR[1] = inputSampleR;
                        inputSampleR = (((self.dXR[1] + self.dXR[2]) + self.dXR[3]) / 3_f64);
                        allpasstemp = (self.alpYR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleR -= (self.aYR[(allpasstemp) as usize] * constallpass);
                        self.aYR[(self.alpYR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpYR = self.alpYR.wrapping_sub(1);
                        if ((self.alpYR < 0) || (self.alpYR > self.delayY)) {
                            self.alpYR = self.delayY;
                        }
                        inputSampleR += (self.aYR[(self.alpYR) as usize]);
                        self.dYR[3] = self.dYR[2];
                        self.dYR[2] = self.dYR[1];
                        self.dYR[1] = inputSampleR;
                        inputSampleR = (((self.dYR[1] + self.dYR[2]) + self.dYR[3]) / 3_f64);
                        allpasstemp = (self.alpZR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleR -= (self.aZR[(allpasstemp) as usize] * constallpass);
                        self.aZR[(self.alpZR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpZR = self.alpZR.wrapping_sub(1);
                        if ((self.alpZR < 0) || (self.alpZR > self.delayZ)) {
                            self.alpZR = self.delayZ;
                        }
                        inputSampleR += (self.aZR[(self.alpZR) as usize]);
                        self.dZR[3] = self.dZR[2];
                        self.dZR[2] = self.dZR[1];
                        self.dZR[1] = inputSampleR;
                        inputSampleR = (((self.dZR[1] + self.dZR[2]) + self.dZR[3]) / 3_f64);
                        allpasstemp = (self.outAR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleR -= (self.oAR[(allpasstemp) as usize] * constallpass);
                        self.oAR[(self.outAR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outAR = self.outAR.wrapping_sub(1);
                        if ((self.outAR < 0) || (self.outAR > self.delayA)) {
                            self.outAR = self.delayA;
                        }
                        inputSampleR += (self.oAR[(self.outAR) as usize]);
                        self.dAR[6] = self.dAR[5];
                        self.dAR[5] = self.dAR[4];
                        self.dAR[4] = inputSampleR;
                        inputSampleR = (((self.dAR[4] + self.dAR[5]) + self.dAR[6]) / 3_f64);
                        allpasstemp = (self.outBR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleR -= (self.oBR[(allpasstemp) as usize] * constallpass);
                        self.oBR[(self.outBR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outBR = self.outBR.wrapping_sub(1);
                        if ((self.outBR < 0) || (self.outBR > self.delayB)) {
                            self.outBR = self.delayB;
                        }
                        inputSampleR += (self.oBR[(self.outBR) as usize]);
                        self.dBR[6] = self.dBR[5];
                        self.dBR[5] = self.dBR[4];
                        self.dBR[4] = inputSampleR;
                        inputSampleR = (((self.dBR[4] + self.dBR[5]) + self.dBR[6]) / 3_f64);
                        allpasstemp = (self.outCR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleR -= (self.oCR[(allpasstemp) as usize] * constallpass);
                        self.oCR[(self.outCR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outCR = self.outCR.wrapping_sub(1);
                        if ((self.outCR < 0) || (self.outCR > self.delayC)) {
                            self.outCR = self.delayC;
                        }
                        inputSampleR += (self.oCR[(self.outCR) as usize]);
                        self.dCR[6] = self.dCR[5];
                        self.dCR[5] = self.dCR[4];
                        self.dCR[4] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dCR[5]) + self.dCR[6]) / 3_f64);
                        allpasstemp = (self.outDR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleR -= (self.oDR[(allpasstemp) as usize] * constallpass);
                        self.oDR[(self.outDR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outDR = self.outDR.wrapping_sub(1);
                        if ((self.outDR < 0) || (self.outDR > self.delayD)) {
                            self.outDR = self.delayD;
                        }
                        inputSampleR += (self.oDR[(self.outDR) as usize]);
                        self.dDR[6] = self.dDR[5];
                        self.dDR[5] = self.dDR[4];
                        self.dDR[4] = inputSampleR;
                        inputSampleR = (((self.dDR[4] + self.dDR[5]) + self.dDR[6]) / 3_f64);
                        allpasstemp = (self.outER).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleR -= (self.oER[(allpasstemp) as usize] * constallpass);
                        self.oER[(self.outER) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outER = self.outER.wrapping_sub(1);
                        if ((self.outER < 0) || (self.outER > self.delayE)) {
                            self.outER = self.delayE;
                        }
                        inputSampleR += (self.oER[(self.outER) as usize]);
                        self.dER[6] = self.dER[5];
                        self.dER[5] = self.dER[4];
                        self.dER[4] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dER[5]) + self.dER[6]) / 3_f64);
                        allpasstemp = (self.outFR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleR -= (self.oFR[(allpasstemp) as usize] * constallpass);
                        self.oFR[(self.outFR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outFR = self.outFR.wrapping_sub(1);
                        if ((self.outFR < 0) || (self.outFR > self.delayF)) {
                            self.outFR = self.delayF;
                        }
                        inputSampleR += (self.oFR[(self.outFR) as usize]);
                        self.dFR[6] = self.dFR[5];
                        self.dFR[5] = self.dFR[4];
                        self.dFR[4] = inputSampleR;
                        inputSampleR = (((self.dFR[4] + self.dFR[5]) + self.dFR[6]) / 3_f64);
                        allpasstemp = (self.outGR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleR -= (self.oGR[(allpasstemp) as usize] * constallpass);
                        self.oGR[(self.outGR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outGR = self.outGR.wrapping_sub(1);
                        if ((self.outGR < 0) || (self.outGR > self.delayG)) {
                            self.outGR = self.delayG;
                        }
                        inputSampleR += (self.oGR[(self.outGR) as usize]);
                        self.dGR[6] = self.dGR[5];
                        self.dGR[5] = self.dGR[4];
                        self.dGR[4] = inputSampleR;
                        inputSampleR = (((self.dGR[4] + self.dGR[5]) + self.dGR[6]) / 3_f64);
                        allpasstemp = (self.outHR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleR -= (self.oHR[(allpasstemp) as usize] * constallpass);
                        self.oHR[(self.outHR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outHR = self.outHR.wrapping_sub(1);
                        if ((self.outHR < 0) || (self.outHR > self.delayH)) {
                            self.outHR = self.delayH;
                        }
                        inputSampleR += (self.oHR[(self.outHR) as usize]);
                        self.dHR[6] = self.dHR[5];
                        self.dHR[5] = self.dHR[4];
                        self.dHR[4] = inputSampleR;
                        inputSampleR = (((self.dHR[4] + self.dHR[5]) + self.dHR[6]) / 3_f64);
                        allpasstemp = (self.outIR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleR -= (self.oIR[(allpasstemp) as usize] * constallpass);
                        self.oIR[(self.outIR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outIR = self.outIR.wrapping_sub(1);
                        if ((self.outIR < 0) || (self.outIR > self.delayI)) {
                            self.outIR = self.delayI;
                        }
                        inputSampleR += (self.oIR[(self.outIR) as usize]);
                        self.dIR[6] = self.dIR[5];
                        self.dIR[5] = self.dIR[4];
                        self.dIR[4] = inputSampleR;
                        inputSampleR = (((self.dIR[4] + self.dIR[5]) + self.dIR[6]) / 3_f64);
                        allpasstemp = (self.outJR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleR -= (self.oJR[(allpasstemp) as usize] * constallpass);
                        self.oJR[(self.outJR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outJR = self.outJR.wrapping_sub(1);
                        if ((self.outJR < 0) || (self.outJR > self.delayJ)) {
                            self.outJR = self.delayJ;
                        }
                        inputSampleR += (self.oJR[(self.outJR) as usize]);
                        self.dJR[6] = self.dJR[5];
                        self.dJR[5] = self.dJR[4];
                        self.dJR[4] = inputSampleR;
                        inputSampleR = (((self.dJR[4] + self.dJR[5]) + self.dJR[6]) / 3_f64);
                        allpasstemp = (self.outKR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleR -= (self.oKR[(allpasstemp) as usize] * constallpass);
                        self.oKR[(self.outKR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outKR = self.outKR.wrapping_sub(1);
                        if ((self.outKR < 0) || (self.outKR > self.delayK)) {
                            self.outKR = self.delayK;
                        }
                        inputSampleR += (self.oKR[(self.outKR) as usize]);
                        self.dKR[6] = self.dKR[5];
                        self.dKR[5] = self.dKR[4];
                        self.dKR[4] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dKR[5]) + self.dKR[6]) / 3_f64);
                        allpasstemp = (self.outLR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleR -= (self.oLR[(allpasstemp) as usize] * constallpass);
                        self.oLR[(self.outLR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outLR = self.outLR.wrapping_sub(1);
                        if ((self.outLR < 0) || (self.outLR > self.delayL)) {
                            self.outLR = self.delayL;
                        }
                        inputSampleR += (self.oLR[(self.outLR) as usize]);
                        self.dLR[6] = self.dLR[5];
                        self.dLR[5] = self.dLR[4];
                        self.dLR[4] = inputSampleR;
                        inputSampleR = (((self.dLR[4] + self.dLR[5]) + self.dLR[6]) / 3_f64);
                        allpasstemp = (self.outMR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleR -= (self.oMR[(allpasstemp) as usize] * constallpass);
                        self.oMR[(self.outMR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outMR = self.outMR.wrapping_sub(1);
                        if ((self.outMR < 0) || (self.outMR > self.delayM)) {
                            self.outMR = self.delayM;
                        }
                        inputSampleR += (self.oMR[(self.outMR) as usize]);
                        self.dMR[6] = self.dMR[5];
                        self.dMR[5] = self.dMR[4];
                        self.dMR[4] = inputSampleR;
                        inputSampleR = (((self.dMR[4] + self.dMR[5]) + self.dMR[6]) / 3_f64);
                        allpasstemp = (self.outNR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleR -= (self.oNR[(allpasstemp) as usize] * constallpass);
                        self.oNR[(self.outNR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outNR = self.outNR.wrapping_sub(1);
                        if ((self.outNR < 0) || (self.outNR > self.delayN)) {
                            self.outNR = self.delayN;
                        }
                        inputSampleR += (self.oNR[(self.outNR) as usize]);
                        self.dNR[6] = self.dNR[5];
                        self.dNR[5] = self.dNR[4];
                        self.dNR[4] = inputSampleR;
                        inputSampleR = (((self.dNR[4] + self.dNR[5]) + self.dNR[6]) / 3_f64);
                        allpasstemp = (self.outOR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleR -= (self.oOR[(allpasstemp) as usize] * constallpass);
                        self.oOR[(self.outOR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outOR = self.outOR.wrapping_sub(1);
                        if ((self.outOR < 0) || (self.outOR > self.delayO)) {
                            self.outOR = self.delayO;
                        }
                        inputSampleR += (self.oOR[(self.outOR) as usize]);
                        self.dOR[6] = self.dOR[5];
                        self.dOR[5] = self.dOR[4];
                        self.dOR[4] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dOR[5]) + self.dOR[6]) / 3_f64);
                        allpasstemp = (self.outPR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleR -= (self.oPR[(allpasstemp) as usize] * constallpass);
                        self.oPR[(self.outPR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outPR = self.outPR.wrapping_sub(1);
                        if ((self.outPR < 0) || (self.outPR > self.delayP)) {
                            self.outPR = self.delayP;
                        }
                        inputSampleR += (self.oPR[(self.outPR) as usize]);
                        self.dPR[6] = self.dPR[5];
                        self.dPR[5] = self.dPR[4];
                        self.dPR[4] = inputSampleR;
                        inputSampleR = (((self.dPR[4] + self.dPR[5]) + self.dPR[6]) / 3_f64);
                        allpasstemp = (self.outQR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleR -= (self.oQR[(allpasstemp) as usize] * constallpass);
                        self.oQR[(self.outQR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outQR = self.outQR.wrapping_sub(1);
                        if ((self.outQR < 0) || (self.outQR > self.delayQ)) {
                            self.outQR = self.delayQ;
                        }
                        inputSampleR += (self.oQR[(self.outQR) as usize]);
                        self.dQR[6] = self.dQR[5];
                        self.dQR[5] = self.dQR[4];
                        self.dQR[4] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dQR[5]) + self.dQR[6]) / 3_f64);
                        allpasstemp = (self.outRR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleR -= (self.oRR[(allpasstemp) as usize] * constallpass);
                        self.oRR[(self.outRR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outRR = self.outRR.wrapping_sub(1);
                        if ((self.outRR < 0) || (self.outRR > self.delayR)) {
                            self.outRR = self.delayR;
                        }
                        inputSampleR += (self.oRR[(self.outRR) as usize]);
                        self.dRR[6] = self.dRR[5];
                        self.dRR[5] = self.dRR[4];
                        self.dRR[4] = inputSampleR;
                        inputSampleR = (((self.dRR[4] + self.dRR[5]) + self.dRR[6]) / 3_f64);
                        allpasstemp = (self.outSR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleR -= (self.oSR[(allpasstemp) as usize] * constallpass);
                        self.oSR[(self.outSR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outSR = self.outSR.wrapping_sub(1);
                        if ((self.outSR < 0) || (self.outSR > self.delayS)) {
                            self.outSR = self.delayS;
                        }
                        inputSampleR += (self.oSR[(self.outSR) as usize]);
                        self.dSR[6] = self.dSR[5];
                        self.dSR[5] = self.dSR[4];
                        self.dSR[4] = inputSampleR;
                        inputSampleR = (((self.dSR[4] + self.dSR[5]) + self.dSR[6]) / 3_f64);
                        allpasstemp = (self.outTR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleR -= (self.oTR[(allpasstemp) as usize] * constallpass);
                        self.oTR[(self.outTR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outTR = self.outTR.wrapping_sub(1);
                        if ((self.outTR < 0) || (self.outTR > self.delayT)) {
                            self.outTR = self.delayT;
                        }
                        inputSampleR += (self.oTR[(self.outTR) as usize]);
                        self.dTR[6] = self.dTR[5];
                        self.dTR[5] = self.dTR[4];
                        self.dTR[4] = inputSampleR;
                        inputSampleR = (((self.dTR[4] + self.dTR[5]) + self.dTR[6]) / 3_f64);
                        allpasstemp = (self.outUR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleR -= (self.oUR[(allpasstemp) as usize] * constallpass);
                        self.oUR[(self.outUR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outUR = self.outUR.wrapping_sub(1);
                        if ((self.outUR < 0) || (self.outUR > self.delayU)) {
                            self.outUR = self.delayU;
                        }
                        inputSampleR += (self.oUR[(self.outUR) as usize]);
                        self.dUR[6] = self.dUR[5];
                        self.dUR[5] = self.dUR[4];
                        self.dUR[4] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dUR[5]) + self.dUR[6]) / 3_f64);
                        allpasstemp = (self.outVR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleR -= (self.oVR[(allpasstemp) as usize] * constallpass);
                        self.oVR[(self.outVR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outVR = self.outVR.wrapping_sub(1);
                        if ((self.outVR < 0) || (self.outVR > self.delayV)) {
                            self.outVR = self.delayV;
                        }
                        inputSampleR += (self.oVR[(self.outVR) as usize]);
                        self.dVR[6] = self.dVR[5];
                        self.dVR[5] = self.dVR[4];
                        self.dVR[4] = inputSampleR;
                        inputSampleR = (((self.dVR[4] + self.dVR[5]) + self.dVR[6]) / 3_f64);
                        allpasstemp = (self.outWR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleR -= (self.oWR[(allpasstemp) as usize] * constallpass);
                        self.oWR[(self.outWR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outWR = self.outWR.wrapping_sub(1);
                        if ((self.outWR < 0) || (self.outWR > self.delayW)) {
                            self.outWR = self.delayW;
                        }
                        inputSampleR += (self.oWR[(self.outWR) as usize]);
                        self.dWR[6] = self.dWR[5];
                        self.dWR[5] = self.dWR[4];
                        self.dWR[4] = inputSampleR;
                        inputSampleR = (((self.dWR[4] + self.dWR[5]) + self.dWR[6]) / 3_f64);
                        allpasstemp = (self.outXR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleR -= (self.oXR[(allpasstemp) as usize] * constallpass);
                        self.oXR[(self.outXR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outXR = self.outXR.wrapping_sub(1);
                        if ((self.outXR < 0) || (self.outXR > self.delayX)) {
                            self.outXR = self.delayX;
                        }
                        inputSampleR += (self.oXR[(self.outXR) as usize]);
                        self.dXR[6] = self.dXR[5];
                        self.dXR[5] = self.dXR[4];
                        self.dXR[4] = inputSampleR;
                        inputSampleR = (((self.dXR[4] + self.dXR[5]) + self.dXR[6]) / 3_f64);
                        allpasstemp = (self.outYR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleR -= (self.oYR[(allpasstemp) as usize] * constallpass);
                        self.oYR[(self.outYR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outYR = self.outYR.wrapping_sub(1);
                        if ((self.outYR < 0) || (self.outYR > self.delayY)) {
                            self.outYR = self.delayY;
                        }
                        inputSampleR += (self.oYR[(self.outYR) as usize]);
                        self.dYR[6] = self.dYR[5];
                        self.dYR[5] = self.dYR[4];
                        self.dYR[4] = inputSampleR;
                        inputSampleR = (((self.dYR[4] + self.dYR[5]) + self.dYR[6]) / 3_f64);
                        allpasstemp = (self.outZR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleR -= (self.oZR[(allpasstemp) as usize] * constallpass);
                        self.oZR[(self.outZR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outZR = self.outZR.wrapping_sub(1);
                        if ((self.outZR < 0) || (self.outZR > self.delayZ)) {
                            self.outZR = self.delayZ;
                        }
                        inputSampleR += (self.oZR[(self.outZR) as usize]);
                        self.dZR[6] = self.dZR[5];
                        self.dZR[5] = self.dZR[4];
                        self.dZR[4] = inputSampleR;
                        inputSampleR = ((self.dZR[4] + self.dZR[5]) + self.dZR[6]);
                        break 'sw4;
                    }
                    2 => {
                        allpasstemp = (self.alpAR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleR -= (self.aAR[(allpasstemp) as usize] * constallpass);
                        self.aAR[(self.alpAR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpAR = self.alpAR.wrapping_sub(1);
                        if ((self.alpAR < 0) || (self.alpAR > self.delayA)) {
                            self.alpAR = self.delayA;
                        }
                        inputSampleR += (self.aAR[(self.alpAR) as usize]);
                        self.dAR[3] = self.dAR[2];
                        self.dAR[2] = self.dAR[1];
                        self.dAR[1] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dAR[2]) + self.dAR[3]) / 3_f64);
                        allpasstemp = (self.alpBR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleR -= (self.aBR[(allpasstemp) as usize] * constallpass);
                        self.aBR[(self.alpBR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpBR = self.alpBR.wrapping_sub(1);
                        if ((self.alpBR < 0) || (self.alpBR > self.delayB)) {
                            self.alpBR = self.delayB;
                        }
                        inputSampleR += (self.aBR[(self.alpBR) as usize]);
                        self.dBR[3] = self.dBR[2];
                        self.dBR[2] = self.dBR[1];
                        self.dBR[1] = inputSampleR;
                        inputSampleR = (((self.dBR[1] + self.dBR[2]) + self.dBR[3]) / 3_f64);
                        allpasstemp = (self.alpCR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleR -= (self.aCR[(allpasstemp) as usize] * constallpass);
                        self.aCR[(self.alpCR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpCR = self.alpCR.wrapping_sub(1);
                        if ((self.alpCR < 0) || (self.alpCR > self.delayC)) {
                            self.alpCR = self.delayC;
                        }
                        inputSampleR += (self.aCR[(self.alpCR) as usize]);
                        self.dCR[3] = self.dCR[2];
                        self.dCR[2] = self.dCR[1];
                        self.dCR[1] = inputSampleR;
                        inputSampleR = (((self.dCR[1] + self.dCR[2]) + self.dCR[3]) / 3_f64);
                        allpasstemp = (self.alpDR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleR -= (self.aDR[(allpasstemp) as usize] * constallpass);
                        self.aDR[(self.alpDR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpDR = self.alpDR.wrapping_sub(1);
                        if ((self.alpDR < 0) || (self.alpDR > self.delayD)) {
                            self.alpDR = self.delayD;
                        }
                        inputSampleR += (self.aDR[(self.alpDR) as usize]);
                        self.dDR[3] = self.dDR[2];
                        self.dDR[2] = self.dDR[1];
                        self.dDR[1] = inputSampleR;
                        inputSampleR = (((self.dDR[1] + self.dDR[2]) + self.dDR[3]) / 3_f64);
                        allpasstemp = (self.alpER).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleR -= (self.aER[(allpasstemp) as usize] * constallpass);
                        self.aER[(self.alpER) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpER = self.alpER.wrapping_sub(1);
                        if ((self.alpER < 0) || (self.alpER > self.delayE)) {
                            self.alpER = self.delayE;
                        }
                        inputSampleR += (self.aER[(self.alpER) as usize]);
                        self.dER[3] = self.dER[2];
                        self.dER[2] = self.dER[1];
                        self.dER[1] = inputSampleR;
                        inputSampleR = (((self.dER[1] + self.dER[2]) + self.dER[3]) / 3_f64);
                        allpasstemp = (self.alpFR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleR -= (self.aFR[(allpasstemp) as usize] * constallpass);
                        self.aFR[(self.alpFR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpFR = self.alpFR.wrapping_sub(1);
                        if ((self.alpFR < 0) || (self.alpFR > self.delayF)) {
                            self.alpFR = self.delayF;
                        }
                        inputSampleR += (self.aFR[(self.alpFR) as usize]);
                        self.dFR[3] = self.dFR[2];
                        self.dFR[2] = self.dFR[1];
                        self.dFR[1] = inputSampleR;
                        inputSampleR = (((self.dFR[1] + self.dFR[2]) + self.dFR[3]) / 3_f64);
                        allpasstemp = (self.alpGR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleR -= (self.aGR[(allpasstemp) as usize] * constallpass);
                        self.aGR[(self.alpGR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpGR = self.alpGR.wrapping_sub(1);
                        if ((self.alpGR < 0) || (self.alpGR > self.delayG)) {
                            self.alpGR = self.delayG;
                        }
                        inputSampleR += (self.aGR[(self.alpGR) as usize]);
                        self.dGR[3] = self.dGR[2];
                        self.dGR[2] = self.dGR[1];
                        self.dGR[1] = inputSampleR;
                        inputSampleR = (((self.dGR[1] + self.dGR[2]) + self.dGR[3]) / 3_f64);
                        allpasstemp = (self.alpHR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleR -= (self.aHR[(allpasstemp) as usize] * constallpass);
                        self.aHR[(self.alpHR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpHR = self.alpHR.wrapping_sub(1);
                        if ((self.alpHR < 0) || (self.alpHR > self.delayH)) {
                            self.alpHR = self.delayH;
                        }
                        inputSampleR += (self.aHR[(self.alpHR) as usize]);
                        self.dHR[3] = self.dHR[2];
                        self.dHR[2] = self.dHR[1];
                        self.dHR[1] = inputSampleR;
                        inputSampleR = (((self.dHR[1] + self.dHR[2]) + self.dHR[3]) / 3_f64);
                        allpasstemp = (self.alpIR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleR -= (self.aIR[(allpasstemp) as usize] * constallpass);
                        self.aIR[(self.alpIR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpIR = self.alpIR.wrapping_sub(1);
                        if ((self.alpIR < 0) || (self.alpIR > self.delayI)) {
                            self.alpIR = self.delayI;
                        }
                        inputSampleR += (self.aIR[(self.alpIR) as usize]);
                        self.dIR[3] = self.dIR[2];
                        self.dIR[2] = self.dIR[1];
                        self.dIR[1] = inputSampleR;
                        inputSampleR = (((self.dIR[1] + self.dIR[2]) + self.dIR[3]) / 3_f64);
                        allpasstemp = (self.alpJR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleR -= (self.aJR[(allpasstemp) as usize] * constallpass);
                        self.aJR[(self.alpJR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpJR = self.alpJR.wrapping_sub(1);
                        if ((self.alpJR < 0) || (self.alpJR > self.delayJ)) {
                            self.alpJR = self.delayJ;
                        }
                        inputSampleR += (self.aJR[(self.alpJR) as usize]);
                        self.dJR[3] = self.dJR[2];
                        self.dJR[2] = self.dJR[1];
                        self.dJR[1] = inputSampleR;
                        inputSampleR = (((self.dJR[1] + self.dJR[2]) + self.dJR[3]) / 3_f64);
                        allpasstemp = (self.alpKR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleR -= (self.aKR[(allpasstemp) as usize] * constallpass);
                        self.aKR[(self.alpKR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpKR = self.alpKR.wrapping_sub(1);
                        if ((self.alpKR < 0) || (self.alpKR > self.delayK)) {
                            self.alpKR = self.delayK;
                        }
                        inputSampleR += (self.aKR[(self.alpKR) as usize]);
                        self.dKR[3] = self.dKR[2];
                        self.dKR[2] = self.dKR[1];
                        self.dKR[1] = inputSampleR;
                        inputSampleR = (((self.dKR[1] + self.dKR[2]) + self.dKR[3]) / 3_f64);
                        allpasstemp = (self.alpLR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleR -= (self.aLR[(allpasstemp) as usize] * constallpass);
                        self.aLR[(self.alpLR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpLR = self.alpLR.wrapping_sub(1);
                        if ((self.alpLR < 0) || (self.alpLR > self.delayL)) {
                            self.alpLR = self.delayL;
                        }
                        inputSampleR += (self.aLR[(self.alpLR) as usize]);
                        self.dLR[3] = self.dLR[2];
                        self.dLR[2] = self.dLR[1];
                        self.dLR[1] = inputSampleR;
                        inputSampleR = (((self.dLR[1] + self.dLR[2]) + self.dLR[3]) / 3_f64);
                        allpasstemp = (self.alpMR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleR -= (self.aMR[(allpasstemp) as usize] * constallpass);
                        self.aMR[(self.alpMR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpMR = self.alpMR.wrapping_sub(1);
                        if ((self.alpMR < 0) || (self.alpMR > self.delayM)) {
                            self.alpMR = self.delayM;
                        }
                        inputSampleR += (self.aMR[(self.alpMR) as usize]);
                        self.dMR[3] = self.dMR[2];
                        self.dMR[2] = self.dMR[1];
                        self.dMR[1] = inputSampleR;
                        inputSampleR = (((self.dMR[1] + self.dMR[2]) + self.dMR[3]) / 3_f64);
                        allpasstemp = (self.alpNR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleR -= (self.aNR[(allpasstemp) as usize] * constallpass);
                        self.aNR[(self.alpNR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpNR = self.alpNR.wrapping_sub(1);
                        if ((self.alpNR < 0) || (self.alpNR > self.delayN)) {
                            self.alpNR = self.delayN;
                        }
                        inputSampleR += (self.aNR[(self.alpNR) as usize]);
                        self.dNR[3] = self.dNR[2];
                        self.dNR[2] = self.dNR[1];
                        self.dNR[1] = inputSampleR;
                        inputSampleR = (((self.dNR[1] + self.dNR[2]) + self.dNR[3]) / 3_f64);
                        allpasstemp = (self.alpOR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleR -= (self.aOR[(allpasstemp) as usize] * constallpass);
                        self.aOR[(self.alpOR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpOR = self.alpOR.wrapping_sub(1);
                        if ((self.alpOR < 0) || (self.alpOR > self.delayO)) {
                            self.alpOR = self.delayO;
                        }
                        inputSampleR += (self.aOR[(self.alpOR) as usize]);
                        self.dOR[3] = self.dOR[2];
                        self.dOR[2] = self.dOR[1];
                        self.dOR[1] = inputSampleR;
                        inputSampleR = (((self.dOR[1] + self.dOR[2]) + self.dOR[3]) / 3_f64);
                        allpasstemp = (self.alpPR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleR -= (self.aPR[(allpasstemp) as usize] * constallpass);
                        self.aPR[(self.alpPR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpPR = self.alpPR.wrapping_sub(1);
                        if ((self.alpPR < 0) || (self.alpPR > self.delayP)) {
                            self.alpPR = self.delayP;
                        }
                        inputSampleR += (self.aPR[(self.alpPR) as usize]);
                        self.dPR[3] = self.dPR[2];
                        self.dPR[2] = self.dPR[1];
                        self.dPR[1] = inputSampleR;
                        inputSampleR = (((self.dPR[1] + self.dPR[2]) + self.dPR[3]) / 3_f64);
                        allpasstemp = (self.alpQR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleR -= (self.aQR[(allpasstemp) as usize] * constallpass);
                        self.aQR[(self.alpQR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpQR = self.alpQR.wrapping_sub(1);
                        if ((self.alpQR < 0) || (self.alpQR > self.delayQ)) {
                            self.alpQR = self.delayQ;
                        }
                        inputSampleR += (self.aQR[(self.alpQR) as usize]);
                        self.dQR[3] = self.dQR[2];
                        self.dQR[2] = self.dQR[1];
                        self.dQR[1] = inputSampleR;
                        inputSampleR = (((self.dQR[1] + self.dQR[2]) + self.dQR[3]) / 3_f64);
                        allpasstemp = (self.alpRR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleR -= (self.aRR[(allpasstemp) as usize] * constallpass);
                        self.aRR[(self.alpRR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpRR = self.alpRR.wrapping_sub(1);
                        if ((self.alpRR < 0) || (self.alpRR > self.delayR)) {
                            self.alpRR = self.delayR;
                        }
                        inputSampleR += (self.aRR[(self.alpRR) as usize]);
                        self.dRR[3] = self.dRR[2];
                        self.dRR[2] = self.dRR[1];
                        self.dRR[1] = inputSampleR;
                        inputSampleR = (((self.dRR[1] + self.dRR[2]) + self.dRR[3]) / 3_f64);
                        allpasstemp = (self.alpSR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleR -= (self.aSR[(allpasstemp) as usize] * constallpass);
                        self.aSR[(self.alpSR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpSR = self.alpSR.wrapping_sub(1);
                        if ((self.alpSR < 0) || (self.alpSR > self.delayS)) {
                            self.alpSR = self.delayS;
                        }
                        inputSampleR += (self.aSR[(self.alpSR) as usize]);
                        self.dSR[3] = self.dSR[2];
                        self.dSR[2] = self.dSR[1];
                        self.dSR[1] = inputSampleR;
                        inputSampleR = (((self.dSR[1] + self.dSR[2]) + self.dSR[3]) / 3_f64);
                        allpasstemp = (self.alpTR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleR -= (self.aTR[(allpasstemp) as usize] * constallpass);
                        self.aTR[(self.alpTR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpTR = self.alpTR.wrapping_sub(1);
                        if ((self.alpTR < 0) || (self.alpTR > self.delayT)) {
                            self.alpTR = self.delayT;
                        }
                        inputSampleR += (self.aTR[(self.alpTR) as usize]);
                        self.dTR[3] = self.dTR[2];
                        self.dTR[2] = self.dTR[1];
                        self.dTR[1] = inputSampleR;
                        inputSampleR = (((self.dTR[1] + self.dTR[2]) + self.dTR[3]) / 3_f64);
                        allpasstemp = (self.alpUR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleR -= (self.aUR[(allpasstemp) as usize] * constallpass);
                        self.aUR[(self.alpUR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpUR = self.alpUR.wrapping_sub(1);
                        if ((self.alpUR < 0) || (self.alpUR > self.delayU)) {
                            self.alpUR = self.delayU;
                        }
                        inputSampleR += (self.aUR[(self.alpUR) as usize]);
                        self.dUR[3] = self.dUR[2];
                        self.dUR[2] = self.dUR[1];
                        self.dUR[1] = inputSampleR;
                        inputSampleR = (((self.dUR[1] + self.dUR[2]) + self.dUR[3]) / 3_f64);
                        allpasstemp = (self.alpVR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleR -= (self.aVR[(allpasstemp) as usize] * constallpass);
                        self.aVR[(self.alpVR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpVR = self.alpVR.wrapping_sub(1);
                        if ((self.alpVR < 0) || (self.alpVR > self.delayV)) {
                            self.alpVR = self.delayV;
                        }
                        inputSampleR += (self.aVR[(self.alpVR) as usize]);
                        self.dVR[3] = self.dVR[2];
                        self.dVR[2] = self.dVR[1];
                        self.dVR[1] = inputSampleR;
                        inputSampleR = (((self.dVR[1] + self.dVR[2]) + self.dVR[3]) / 3_f64);
                        allpasstemp = (self.alpWR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleR -= (self.aWR[(allpasstemp) as usize] * constallpass);
                        self.aWR[(self.alpWR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpWR = self.alpWR.wrapping_sub(1);
                        if ((self.alpWR < 0) || (self.alpWR > self.delayW)) {
                            self.alpWR = self.delayW;
                        }
                        inputSampleR += (self.aWR[(self.alpWR) as usize]);
                        self.dWR[3] = self.dWR[2];
                        self.dWR[2] = self.dWR[1];
                        self.dWR[1] = inputSampleR;
                        inputSampleR = (((self.dWR[1] + self.dWR[2]) + self.dWR[3]) / 3_f64);
                        allpasstemp = (self.alpXR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleR -= (self.aXR[(allpasstemp) as usize] * constallpass);
                        self.aXR[(self.alpXR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpXR = self.alpXR.wrapping_sub(1);
                        if ((self.alpXR < 0) || (self.alpXR > self.delayX)) {
                            self.alpXR = self.delayX;
                        }
                        inputSampleR += (self.aXR[(self.alpXR) as usize]);
                        self.dXR[3] = self.dXR[2];
                        self.dXR[2] = self.dXR[1];
                        self.dXR[1] = inputSampleR;
                        inputSampleR = (((self.dXR[1] + self.dXR[2]) + self.dXR[3]) / 3_f64);
                        allpasstemp = (self.alpYR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleR -= (self.aYR[(allpasstemp) as usize] * constallpass);
                        self.aYR[(self.alpYR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpYR = self.alpYR.wrapping_sub(1);
                        if ((self.alpYR < 0) || (self.alpYR > self.delayY)) {
                            self.alpYR = self.delayY;
                        }
                        inputSampleR += (self.aYR[(self.alpYR) as usize]);
                        self.dYR[3] = self.dYR[2];
                        self.dYR[2] = self.dYR[1];
                        self.dYR[1] = inputSampleR;
                        inputSampleR = (((self.dYR[1] + self.dYR[2]) + self.dYR[3]) / 3_f64);
                        allpasstemp = (self.alpZR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleR -= (self.aZR[(allpasstemp) as usize] * constallpass);
                        self.aZR[(self.alpZR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpZR = self.alpZR.wrapping_sub(1);
                        if ((self.alpZR < 0) || (self.alpZR > self.delayZ)) {
                            self.alpZR = self.delayZ;
                        }
                        inputSampleR += (self.aZR[(self.alpZR) as usize]);
                        self.dZR[3] = self.dZR[2];
                        self.dZR[2] = self.dZR[1];
                        self.dZR[1] = inputSampleR;
                        inputSampleR = (((self.dZR[1] + self.dZR[2]) + self.dZR[3]) / 3_f64);
                        allpasstemp = (self.outAR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleR -= (self.oAR[(allpasstemp) as usize] * constallpass);
                        self.oAR[(self.outAR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outAR = self.outAR.wrapping_sub(1);
                        if ((self.outAR < 0) || (self.outAR > self.delayA)) {
                            self.outAR = self.delayA;
                        }
                        inputSampleR += (self.oAR[(self.outAR) as usize]);
                        self.dAR[6] = self.dAR[5];
                        self.dAR[5] = self.dAR[4];
                        self.dAR[4] = inputSampleR;
                        inputSampleR = (((self.dYR[1] + self.dAR[5]) + self.dAR[6]) / 3_f64);
                        allpasstemp = (self.outBR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleR -= (self.oBR[(allpasstemp) as usize] * constallpass);
                        self.oBR[(self.outBR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outBR = self.outBR.wrapping_sub(1);
                        if ((self.outBR < 0) || (self.outBR > self.delayB)) {
                            self.outBR = self.delayB;
                        }
                        inputSampleR += (self.oBR[(self.outBR) as usize]);
                        self.dBR[6] = self.dBR[5];
                        self.dBR[5] = self.dBR[4];
                        self.dBR[4] = inputSampleR;
                        inputSampleR = (((self.dXR[1] + self.dBR[5]) + self.dBR[6]) / 3_f64);
                        allpasstemp = (self.outCR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleR -= (self.oCR[(allpasstemp) as usize] * constallpass);
                        self.oCR[(self.outCR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outCR = self.outCR.wrapping_sub(1);
                        if ((self.outCR < 0) || (self.outCR > self.delayC)) {
                            self.outCR = self.delayC;
                        }
                        inputSampleR += (self.oCR[(self.outCR) as usize]);
                        self.dCR[6] = self.dCR[5];
                        self.dCR[5] = self.dCR[4];
                        self.dCR[4] = inputSampleR;
                        inputSampleR = (((self.dWR[1] + self.dCR[5]) + self.dCR[6]) / 3_f64);
                        allpasstemp = (self.outDR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleR -= (self.oDR[(allpasstemp) as usize] * constallpass);
                        self.oDR[(self.outDR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outDR = self.outDR.wrapping_sub(1);
                        if ((self.outDR < 0) || (self.outDR > self.delayD)) {
                            self.outDR = self.delayD;
                        }
                        inputSampleR += (self.oDR[(self.outDR) as usize]);
                        self.dDR[6] = self.dDR[5];
                        self.dDR[5] = self.dDR[4];
                        self.dDR[4] = inputSampleR;
                        inputSampleR = (((self.dVR[1] + self.dDR[5]) + self.dDR[6]) / 3_f64);
                        allpasstemp = (self.outER).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleR -= (self.oER[(allpasstemp) as usize] * constallpass);
                        self.oER[(self.outER) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outER = self.outER.wrapping_sub(1);
                        if ((self.outER < 0) || (self.outER > self.delayE)) {
                            self.outER = self.delayE;
                        }
                        inputSampleR += (self.oER[(self.outER) as usize]);
                        self.dER[6] = self.dER[5];
                        self.dER[5] = self.dER[4];
                        self.dER[4] = inputSampleR;
                        inputSampleR = (((self.dUR[1] + self.dER[5]) + self.dER[6]) / 3_f64);
                        allpasstemp = (self.outFR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleR -= (self.oFR[(allpasstemp) as usize] * constallpass);
                        self.oFR[(self.outFR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outFR = self.outFR.wrapping_sub(1);
                        if ((self.outFR < 0) || (self.outFR > self.delayF)) {
                            self.outFR = self.delayF;
                        }
                        inputSampleR += (self.oFR[(self.outFR) as usize]);
                        self.dFR[6] = self.dFR[5];
                        self.dFR[5] = self.dFR[4];
                        self.dFR[4] = inputSampleR;
                        inputSampleR = (((self.dTR[1] + self.dFR[5]) + self.dFR[6]) / 3_f64);
                        allpasstemp = (self.outGR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleR -= (self.oGR[(allpasstemp) as usize] * constallpass);
                        self.oGR[(self.outGR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outGR = self.outGR.wrapping_sub(1);
                        if ((self.outGR < 0) || (self.outGR > self.delayG)) {
                            self.outGR = self.delayG;
                        }
                        inputSampleR += (self.oGR[(self.outGR) as usize]);
                        self.dGR[6] = self.dGR[5];
                        self.dGR[5] = self.dGR[4];
                        self.dGR[4] = inputSampleR;
                        inputSampleR = (((self.dSR[1] + self.dGR[5]) + self.dGR[6]) / 3_f64);
                        allpasstemp = (self.outHR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleR -= (self.oHR[(allpasstemp) as usize] * constallpass);
                        self.oHR[(self.outHR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outHR = self.outHR.wrapping_sub(1);
                        if ((self.outHR < 0) || (self.outHR > self.delayH)) {
                            self.outHR = self.delayH;
                        }
                        inputSampleR += (self.oHR[(self.outHR) as usize]);
                        self.dHR[6] = self.dHR[5];
                        self.dHR[5] = self.dHR[4];
                        self.dHR[4] = inputSampleR;
                        inputSampleR = (((self.dRR[1] + self.dHR[5]) + self.dHR[6]) / 3_f64);
                        allpasstemp = (self.outIR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleR -= (self.oIR[(allpasstemp) as usize] * constallpass);
                        self.oIR[(self.outIR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outIR = self.outIR.wrapping_sub(1);
                        if ((self.outIR < 0) || (self.outIR > self.delayI)) {
                            self.outIR = self.delayI;
                        }
                        inputSampleR += (self.oIR[(self.outIR) as usize]);
                        self.dIR[6] = self.dIR[5];
                        self.dIR[5] = self.dIR[4];
                        self.dIR[4] = inputSampleR;
                        inputSampleR = (((self.dQR[1] + self.dIR[5]) + self.dIR[6]) / 3_f64);
                        allpasstemp = (self.outJR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleR -= (self.oJR[(allpasstemp) as usize] * constallpass);
                        self.oJR[(self.outJR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outJR = self.outJR.wrapping_sub(1);
                        if ((self.outJR < 0) || (self.outJR > self.delayJ)) {
                            self.outJR = self.delayJ;
                        }
                        inputSampleR += (self.oJR[(self.outJR) as usize]);
                        self.dJR[6] = self.dJR[5];
                        self.dJR[5] = self.dJR[4];
                        self.dJR[4] = inputSampleR;
                        inputSampleR = (((self.dPR[1] + self.dJR[5]) + self.dJR[6]) / 3_f64);
                        allpasstemp = (self.outKR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleR -= (self.oKR[(allpasstemp) as usize] * constallpass);
                        self.oKR[(self.outKR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outKR = self.outKR.wrapping_sub(1);
                        if ((self.outKR < 0) || (self.outKR > self.delayK)) {
                            self.outKR = self.delayK;
                        }
                        inputSampleR += (self.oKR[(self.outKR) as usize]);
                        self.dKR[6] = self.dKR[5];
                        self.dKR[5] = self.dKR[4];
                        self.dKR[4] = inputSampleR;
                        inputSampleR = (((self.dOR[1] + self.dKR[5]) + self.dKR[6]) / 3_f64);
                        allpasstemp = (self.outLR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleR -= (self.oLR[(allpasstemp) as usize] * constallpass);
                        self.oLR[(self.outLR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outLR = self.outLR.wrapping_sub(1);
                        if ((self.outLR < 0) || (self.outLR > self.delayL)) {
                            self.outLR = self.delayL;
                        }
                        inputSampleR += (self.oLR[(self.outLR) as usize]);
                        self.dLR[6] = self.dLR[5];
                        self.dLR[5] = self.dLR[4];
                        self.dLR[4] = inputSampleR;
                        inputSampleR = (((self.dNR[1] + self.dLR[5]) + self.dLR[6]) / 3_f64);
                        allpasstemp = (self.outMR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleR -= (self.oMR[(allpasstemp) as usize] * constallpass);
                        self.oMR[(self.outMR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outMR = self.outMR.wrapping_sub(1);
                        if ((self.outMR < 0) || (self.outMR > self.delayM)) {
                            self.outMR = self.delayM;
                        }
                        inputSampleR += (self.oMR[(self.outMR) as usize]);
                        self.dMR[6] = self.dMR[5];
                        self.dMR[5] = self.dMR[4];
                        self.dMR[4] = inputSampleR;
                        inputSampleR = (((self.dMR[1] + self.dMR[5]) + self.dMR[6]) / 3_f64);
                        allpasstemp = (self.outNR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleR -= (self.oNR[(allpasstemp) as usize] * constallpass);
                        self.oNR[(self.outNR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outNR = self.outNR.wrapping_sub(1);
                        if ((self.outNR < 0) || (self.outNR > self.delayN)) {
                            self.outNR = self.delayN;
                        }
                        inputSampleR += (self.oNR[(self.outNR) as usize]);
                        self.dNR[6] = self.dNR[5];
                        self.dNR[5] = self.dNR[4];
                        self.dNR[4] = inputSampleR;
                        inputSampleR = (((self.dLR[1] + self.dNR[5]) + self.dNR[6]) / 3_f64);
                        allpasstemp = (self.outOR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleR -= (self.oOR[(allpasstemp) as usize] * constallpass);
                        self.oOR[(self.outOR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outOR = self.outOR.wrapping_sub(1);
                        if ((self.outOR < 0) || (self.outOR > self.delayO)) {
                            self.outOR = self.delayO;
                        }
                        inputSampleR += (self.oOR[(self.outOR) as usize]);
                        self.dOR[6] = self.dOR[5];
                        self.dOR[5] = self.dOR[4];
                        self.dOR[4] = inputSampleR;
                        inputSampleR = (((self.dKR[1] + self.dOR[5]) + self.dOR[6]) / 3_f64);
                        allpasstemp = (self.outPR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleR -= (self.oPR[(allpasstemp) as usize] * constallpass);
                        self.oPR[(self.outPR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outPR = self.outPR.wrapping_sub(1);
                        if ((self.outPR < 0) || (self.outPR > self.delayP)) {
                            self.outPR = self.delayP;
                        }
                        inputSampleR += (self.oPR[(self.outPR) as usize]);
                        self.dPR[6] = self.dPR[5];
                        self.dPR[5] = self.dPR[4];
                        self.dPR[4] = inputSampleR;
                        inputSampleR = (((self.dJR[1] + self.dPR[5]) + self.dPR[6]) / 3_f64);
                        allpasstemp = (self.outQR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleR -= (self.oQR[(allpasstemp) as usize] * constallpass);
                        self.oQR[(self.outQR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outQR = self.outQR.wrapping_sub(1);
                        if ((self.outQR < 0) || (self.outQR > self.delayQ)) {
                            self.outQR = self.delayQ;
                        }
                        inputSampleR += (self.oQR[(self.outQR) as usize]);
                        self.dQR[6] = self.dQR[5];
                        self.dQR[5] = self.dQR[4];
                        self.dQR[4] = inputSampleR;
                        inputSampleR = (((self.dIR[1] + self.dQR[5]) + self.dQR[6]) / 3_f64);
                        allpasstemp = (self.outRR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleR -= (self.oRR[(allpasstemp) as usize] * constallpass);
                        self.oRR[(self.outRR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outRR = self.outRR.wrapping_sub(1);
                        if ((self.outRR < 0) || (self.outRR > self.delayR)) {
                            self.outRR = self.delayR;
                        }
                        inputSampleR += (self.oRR[(self.outRR) as usize]);
                        self.dRR[6] = self.dRR[5];
                        self.dRR[5] = self.dRR[4];
                        self.dRR[4] = inputSampleR;
                        inputSampleR = (((self.dHR[1] + self.dRR[5]) + self.dRR[6]) / 3_f64);
                        allpasstemp = (self.outSR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleR -= (self.oSR[(allpasstemp) as usize] * constallpass);
                        self.oSR[(self.outSR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outSR = self.outSR.wrapping_sub(1);
                        if ((self.outSR < 0) || (self.outSR > self.delayS)) {
                            self.outSR = self.delayS;
                        }
                        inputSampleR += (self.oSR[(self.outSR) as usize]);
                        self.dSR[6] = self.dSR[5];
                        self.dSR[5] = self.dSR[4];
                        self.dSR[4] = inputSampleR;
                        inputSampleR = (((self.dGR[1] + self.dSR[5]) + self.dSR[6]) / 3_f64);
                        allpasstemp = (self.outTR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleR -= (self.oTR[(allpasstemp) as usize] * constallpass);
                        self.oTR[(self.outTR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outTR = self.outTR.wrapping_sub(1);
                        if ((self.outTR < 0) || (self.outTR > self.delayT)) {
                            self.outTR = self.delayT;
                        }
                        inputSampleR += (self.oTR[(self.outTR) as usize]);
                        self.dTR[6] = self.dTR[5];
                        self.dTR[5] = self.dTR[4];
                        self.dTR[4] = inputSampleR;
                        inputSampleR = (((self.dFR[1] + self.dTR[5]) + self.dTR[6]) / 3_f64);
                        allpasstemp = (self.outUR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleR -= (self.oUR[(allpasstemp) as usize] * constallpass);
                        self.oUR[(self.outUR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outUR = self.outUR.wrapping_sub(1);
                        if ((self.outUR < 0) || (self.outUR > self.delayU)) {
                            self.outUR = self.delayU;
                        }
                        inputSampleR += (self.oUR[(self.outUR) as usize]);
                        self.dUR[6] = self.dUR[5];
                        self.dUR[5] = self.dUR[4];
                        self.dUR[4] = inputSampleR;
                        inputSampleR = (((self.dER[1] + self.dUR[5]) + self.dUR[6]) / 3_f64);
                        allpasstemp = (self.outVR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleR -= (self.oVR[(allpasstemp) as usize] * constallpass);
                        self.oVR[(self.outVR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outVR = self.outVR.wrapping_sub(1);
                        if ((self.outVR < 0) || (self.outVR > self.delayV)) {
                            self.outVR = self.delayV;
                        }
                        inputSampleR += (self.oVR[(self.outVR) as usize]);
                        self.dVR[6] = self.dVR[5];
                        self.dVR[5] = self.dVR[4];
                        self.dVR[4] = inputSampleR;
                        inputSampleR = (((self.dDR[1] + self.dVR[5]) + self.dVR[6]) / 3_f64);
                        allpasstemp = (self.outWR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleR -= (self.oWR[(allpasstemp) as usize] * constallpass);
                        self.oWR[(self.outWR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outWR = self.outWR.wrapping_sub(1);
                        if ((self.outWR < 0) || (self.outWR > self.delayW)) {
                            self.outWR = self.delayW;
                        }
                        inputSampleR += (self.oWR[(self.outWR) as usize]);
                        self.dWR[6] = self.dWR[5];
                        self.dWR[5] = self.dWR[4];
                        self.dWR[4] = inputSampleR;
                        inputSampleR = (((self.dCR[1] + self.dWR[5]) + self.dWR[6]) / 3_f64);
                        allpasstemp = (self.outXR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleR -= (self.oXR[(allpasstemp) as usize] * constallpass);
                        self.oXR[(self.outXR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outXR = self.outXR.wrapping_sub(1);
                        if ((self.outXR < 0) || (self.outXR > self.delayX)) {
                            self.outXR = self.delayX;
                        }
                        inputSampleR += (self.oXR[(self.outXR) as usize]);
                        self.dXR[6] = self.dXR[5];
                        self.dXR[5] = self.dXR[4];
                        self.dXR[4] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dXR[5]) + self.dXR[6]) / 3_f64);
                        allpasstemp = (self.outYR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleR -= (self.oYR[(allpasstemp) as usize] * constallpass);
                        self.oYR[(self.outYR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outYR = self.outYR.wrapping_sub(1);
                        if ((self.outYR < 0) || (self.outYR > self.delayY)) {
                            self.outYR = self.delayY;
                        }
                        inputSampleR += (self.oYR[(self.outYR) as usize]);
                        self.dYR[6] = self.dYR[5];
                        self.dYR[5] = self.dYR[4];
                        self.dYR[4] = inputSampleR;
                        inputSampleR = (((self.dBR[1] + self.dYR[5]) + self.dYR[6]) / 3_f64);
                        allpasstemp = (self.outZR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleR -= (self.oZR[(allpasstemp) as usize] * constallpass);
                        self.oZR[(self.outZR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outZR = self.outZR.wrapping_sub(1);
                        if ((self.outZR < 0) || (self.outZR > self.delayZ)) {
                            self.outZR = self.delayZ;
                        }
                        inputSampleR += (self.oZR[(self.outZR) as usize]);
                        self.dZR[6] = self.dZR[5];
                        self.dZR[5] = self.dZR[4];
                        self.dZR[4] = inputSampleR;
                        inputSampleR = (self.dZR[5] + self.dZR[6]);
                        break 'sw4;
                    }
                    3 => {
                        allpasstemp = (self.alpAR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleR -= (self.aAR[(allpasstemp) as usize] * constallpass);
                        self.aAR[(self.alpAR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpAR = self.alpAR.wrapping_sub(1);
                        if ((self.alpAR < 0) || (self.alpAR > self.delayA)) {
                            self.alpAR = self.delayA;
                        }
                        inputSampleR += (self.aAR[(self.alpAR) as usize]);
                        self.dAR[2] = self.dAR[1];
                        self.dAR[1] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dAR[2]) / 2_f64);
                        allpasstemp = (self.alpBR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleR -= (self.aBR[(allpasstemp) as usize] * constallpass);
                        self.aBR[(self.alpBR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpBR = self.alpBR.wrapping_sub(1);
                        if ((self.alpBR < 0) || (self.alpBR > self.delayB)) {
                            self.alpBR = self.delayB;
                        }
                        inputSampleR += (self.aBR[(self.alpBR) as usize]);
                        self.dBR[2] = self.dBR[1];
                        self.dBR[1] = inputSampleR;
                        inputSampleR = ((self.dBR[1] + self.dBR[2]) / 2_f64);
                        allpasstemp = (self.alpCR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleR -= (self.aCR[(allpasstemp) as usize] * constallpass);
                        self.aCR[(self.alpCR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpCR = self.alpCR.wrapping_sub(1);
                        if ((self.alpCR < 0) || (self.alpCR > self.delayC)) {
                            self.alpCR = self.delayC;
                        }
                        inputSampleR += (self.aCR[(self.alpCR) as usize]);
                        self.dCR[2] = self.dCR[1];
                        self.dCR[1] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dCR[2]) / 2_f64);
                        allpasstemp = (self.alpDR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleR -= (self.aDR[(allpasstemp) as usize] * constallpass);
                        self.aDR[(self.alpDR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpDR = self.alpDR.wrapping_sub(1);
                        if ((self.alpDR < 0) || (self.alpDR > self.delayD)) {
                            self.alpDR = self.delayD;
                        }
                        inputSampleR += (self.aDR[(self.alpDR) as usize]);
                        self.dDR[2] = self.dDR[1];
                        self.dDR[1] = inputSampleR;
                        inputSampleR = ((self.dDR[1] + self.dDR[2]) / 2_f64);
                        allpasstemp = (self.alpER).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleR -= (self.aER[(allpasstemp) as usize] * constallpass);
                        self.aER[(self.alpER) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpER = self.alpER.wrapping_sub(1);
                        if ((self.alpER < 0) || (self.alpER > self.delayE)) {
                            self.alpER = self.delayE;
                        }
                        inputSampleR += (self.aER[(self.alpER) as usize]);
                        self.dER[2] = self.dER[1];
                        self.dER[1] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dER[2]) / 2_f64);
                        allpasstemp = (self.alpFR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleR -= (self.aFR[(allpasstemp) as usize] * constallpass);
                        self.aFR[(self.alpFR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpFR = self.alpFR.wrapping_sub(1);
                        if ((self.alpFR < 0) || (self.alpFR > self.delayF)) {
                            self.alpFR = self.delayF;
                        }
                        inputSampleR += (self.aFR[(self.alpFR) as usize]);
                        self.dFR[2] = self.dFR[1];
                        self.dFR[1] = inputSampleR;
                        inputSampleR = ((self.dFR[1] + self.dFR[2]) / 2_f64);
                        allpasstemp = (self.alpGR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleR -= (self.aGR[(allpasstemp) as usize] * constallpass);
                        self.aGR[(self.alpGR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpGR = self.alpGR.wrapping_sub(1);
                        if ((self.alpGR < 0) || (self.alpGR > self.delayG)) {
                            self.alpGR = self.delayG;
                        }
                        inputSampleR += (self.aGR[(self.alpGR) as usize]);
                        self.dGR[2] = self.dGR[1];
                        self.dGR[1] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dGR[2]) / 2_f64);
                        allpasstemp = (self.alpHR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleR -= (self.aHR[(allpasstemp) as usize] * constallpass);
                        self.aHR[(self.alpHR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpHR = self.alpHR.wrapping_sub(1);
                        if ((self.alpHR < 0) || (self.alpHR > self.delayH)) {
                            self.alpHR = self.delayH;
                        }
                        inputSampleR += (self.aHR[(self.alpHR) as usize]);
                        self.dHR[2] = self.dHR[1];
                        self.dHR[1] = inputSampleR;
                        inputSampleR = ((self.dHR[1] + self.dHR[2]) / 2_f64);
                        allpasstemp = (self.alpIR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleR -= (self.aIR[(allpasstemp) as usize] * constallpass);
                        self.aIR[(self.alpIR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpIR = self.alpIR.wrapping_sub(1);
                        if ((self.alpIR < 0) || (self.alpIR > self.delayI)) {
                            self.alpIR = self.delayI;
                        }
                        inputSampleR += (self.aIR[(self.alpIR) as usize]);
                        self.dIR[2] = self.dIR[1];
                        self.dIR[1] = inputSampleR;
                        inputSampleR = ((self.dIR[1] + self.dIR[2]) / 2_f64);
                        allpasstemp = (self.alpJR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleR -= (self.aJR[(allpasstemp) as usize] * constallpass);
                        self.aJR[(self.alpJR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpJR = self.alpJR.wrapping_sub(1);
                        if ((self.alpJR < 0) || (self.alpJR > self.delayJ)) {
                            self.alpJR = self.delayJ;
                        }
                        inputSampleR += (self.aJR[(self.alpJR) as usize]);
                        self.dJR[2] = self.dJR[1];
                        self.dJR[1] = inputSampleR;
                        inputSampleR = ((self.dJR[1] + self.dJR[2]) / 2_f64);
                        allpasstemp = (self.alpKR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleR -= (self.aKR[(allpasstemp) as usize] * constallpass);
                        self.aKR[(self.alpKR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpKR = self.alpKR.wrapping_sub(1);
                        if ((self.alpKR < 0) || (self.alpKR > self.delayK)) {
                            self.alpKR = self.delayK;
                        }
                        inputSampleR += (self.aKR[(self.alpKR) as usize]);
                        self.dKR[2] = self.dKR[1];
                        self.dKR[1] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dKR[2]) / 2_f64);
                        allpasstemp = (self.alpLR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleR -= (self.aLR[(allpasstemp) as usize] * constallpass);
                        self.aLR[(self.alpLR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpLR = self.alpLR.wrapping_sub(1);
                        if ((self.alpLR < 0) || (self.alpLR > self.delayL)) {
                            self.alpLR = self.delayL;
                        }
                        inputSampleR += (self.aLR[(self.alpLR) as usize]);
                        self.dLR[2] = self.dLR[1];
                        self.dLR[1] = inputSampleR;
                        inputSampleR = ((self.dLR[1] + self.dLR[2]) / 2_f64);
                        allpasstemp = (self.alpMR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleR -= (self.aMR[(allpasstemp) as usize] * constallpass);
                        self.aMR[(self.alpMR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpMR = self.alpMR.wrapping_sub(1);
                        if ((self.alpMR < 0) || (self.alpMR > self.delayM)) {
                            self.alpMR = self.delayM;
                        }
                        inputSampleR += (self.aMR[(self.alpMR) as usize]);
                        self.dMR[2] = self.dMR[1];
                        self.dMR[1] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dMR[2]) / 2_f64);
                        allpasstemp = (self.alpNR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleR -= (self.aNR[(allpasstemp) as usize] * constallpass);
                        self.aNR[(self.alpNR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpNR = self.alpNR.wrapping_sub(1);
                        if ((self.alpNR < 0) || (self.alpNR > self.delayN)) {
                            self.alpNR = self.delayN;
                        }
                        inputSampleR += (self.aNR[(self.alpNR) as usize]);
                        self.dNR[2] = self.dNR[1];
                        self.dNR[1] = inputSampleR;
                        inputSampleR = ((self.dNR[1] + self.dNR[2]) / 2_f64);
                        allpasstemp = (self.alpOR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleR -= (self.aOR[(allpasstemp) as usize] * constallpass);
                        self.aOR[(self.alpOR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpOR = self.alpOR.wrapping_sub(1);
                        if ((self.alpOR < 0) || (self.alpOR > self.delayO)) {
                            self.alpOR = self.delayO;
                        }
                        inputSampleR += (self.aOR[(self.alpOR) as usize]);
                        self.dOR[2] = self.dOR[1];
                        self.dOR[1] = inputSampleR;
                        inputSampleR = ((self.dOR[1] + self.dOR[2]) / 2_f64);
                        allpasstemp = (self.alpPR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleR -= (self.aPR[(allpasstemp) as usize] * constallpass);
                        self.aPR[(self.alpPR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpPR = self.alpPR.wrapping_sub(1);
                        if ((self.alpPR < 0) || (self.alpPR > self.delayP)) {
                            self.alpPR = self.delayP;
                        }
                        inputSampleR += (self.aPR[(self.alpPR) as usize]);
                        self.dPR[2] = self.dPR[1];
                        self.dPR[1] = inputSampleR;
                        inputSampleR = ((self.dPR[1] + self.dPR[2]) / 2_f64);
                        allpasstemp = (self.alpQR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleR -= (self.aQR[(allpasstemp) as usize] * constallpass);
                        self.aQR[(self.alpQR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpQR = self.alpQR.wrapping_sub(1);
                        if ((self.alpQR < 0) || (self.alpQR > self.delayQ)) {
                            self.alpQR = self.delayQ;
                        }
                        inputSampleR += (self.aQR[(self.alpQR) as usize]);
                        self.dQR[2] = self.dQR[1];
                        self.dQR[1] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dQR[2]) / 2_f64);
                        allpasstemp = (self.alpRR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleR -= (self.aRR[(allpasstemp) as usize] * constallpass);
                        self.aRR[(self.alpRR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpRR = self.alpRR.wrapping_sub(1);
                        if ((self.alpRR < 0) || (self.alpRR > self.delayR)) {
                            self.alpRR = self.delayR;
                        }
                        inputSampleR += (self.aRR[(self.alpRR) as usize]);
                        self.dRR[2] = self.dRR[1];
                        self.dRR[1] = inputSampleR;
                        inputSampleR = ((self.dRR[1] + self.dRR[2]) / 2_f64);
                        allpasstemp = (self.alpSR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleR -= (self.aSR[(allpasstemp) as usize] * constallpass);
                        self.aSR[(self.alpSR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpSR = self.alpSR.wrapping_sub(1);
                        if ((self.alpSR < 0) || (self.alpSR > self.delayS)) {
                            self.alpSR = self.delayS;
                        }
                        inputSampleR += (self.aSR[(self.alpSR) as usize]);
                        self.dSR[2] = self.dSR[1];
                        self.dSR[1] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dSR[2]) / 2_f64);
                        allpasstemp = (self.alpTR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleR -= (self.aTR[(allpasstemp) as usize] * constallpass);
                        self.aTR[(self.alpTR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpTR = self.alpTR.wrapping_sub(1);
                        if ((self.alpTR < 0) || (self.alpTR > self.delayT)) {
                            self.alpTR = self.delayT;
                        }
                        inputSampleR += (self.aTR[(self.alpTR) as usize]);
                        self.dTR[2] = self.dTR[1];
                        self.dTR[1] = inputSampleR;
                        inputSampleR = ((self.dTR[1] + self.dTR[2]) / 2_f64);
                        allpasstemp = (self.alpUR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleR -= (self.aUR[(allpasstemp) as usize] * constallpass);
                        self.aUR[(self.alpUR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpUR = self.alpUR.wrapping_sub(1);
                        if ((self.alpUR < 0) || (self.alpUR > self.delayU)) {
                            self.alpUR = self.delayU;
                        }
                        inputSampleR += (self.aUR[(self.alpUR) as usize]);
                        self.dUR[2] = self.dUR[1];
                        self.dUR[1] = inputSampleR;
                        inputSampleR = ((self.dUR[1] + self.dUR[2]) / 2_f64);
                        allpasstemp = (self.alpVR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleR -= (self.aVR[(allpasstemp) as usize] * constallpass);
                        self.aVR[(self.alpVR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpVR = self.alpVR.wrapping_sub(1);
                        if ((self.alpVR < 0) || (self.alpVR > self.delayV)) {
                            self.alpVR = self.delayV;
                        }
                        inputSampleR += (self.aVR[(self.alpVR) as usize]);
                        self.dVR[2] = self.dVR[1];
                        self.dVR[1] = inputSampleR;
                        inputSampleR = ((self.dVR[1] + self.dVR[2]) / 2_f64);
                        allpasstemp = (self.alpWR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleR -= (self.aWR[(allpasstemp) as usize] * constallpass);
                        self.aWR[(self.alpWR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpWR = self.alpWR.wrapping_sub(1);
                        if ((self.alpWR < 0) || (self.alpWR > self.delayW)) {
                            self.alpWR = self.delayW;
                        }
                        inputSampleR += (self.aWR[(self.alpWR) as usize]);
                        self.dWR[2] = self.dWR[1];
                        self.dWR[1] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dWR[2]) / 2_f64);
                        allpasstemp = (self.alpXR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleR -= (self.aXR[(allpasstemp) as usize] * constallpass);
                        self.aXR[(self.alpXR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpXR = self.alpXR.wrapping_sub(1);
                        if ((self.alpXR < 0) || (self.alpXR > self.delayX)) {
                            self.alpXR = self.delayX;
                        }
                        inputSampleR += (self.aXR[(self.alpXR) as usize]);
                        self.dXR[2] = self.dXR[1];
                        self.dXR[1] = inputSampleR;
                        inputSampleR = ((self.dXR[1] + self.dXR[2]) / 2_f64);
                        allpasstemp = (self.alpYR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleR -= (self.aYR[(allpasstemp) as usize] * constallpass);
                        self.aYR[(self.alpYR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpYR = self.alpYR.wrapping_sub(1);
                        if ((self.alpYR < 0) || (self.alpYR > self.delayY)) {
                            self.alpYR = self.delayY;
                        }
                        inputSampleR += (self.aYR[(self.alpYR) as usize]);
                        self.dYR[2] = self.dYR[1];
                        self.dYR[1] = inputSampleR;
                        inputSampleR = ((self.dYR[1] + self.dYR[2]) / 2_f64);
                        allpasstemp = (self.alpZR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleR -= (self.aZR[(allpasstemp) as usize] * constallpass);
                        self.aZR[(self.alpZR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpZR = self.alpZR.wrapping_sub(1);
                        if ((self.alpZR < 0) || (self.alpZR > self.delayZ)) {
                            self.alpZR = self.delayZ;
                        }
                        inputSampleR += (self.aZR[(self.alpZR) as usize]);
                        self.dZR[2] = self.dZR[1];
                        self.dZR[1] = inputSampleR;
                        inputSampleR = ((self.dZR[1] + self.dZR[2]) / 2_f64);
                        allpasstemp = (self.outAR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleR -= (self.oAR[(allpasstemp) as usize] * constallpass);
                        self.oAR[(self.outAR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outAR = self.outAR.wrapping_sub(1);
                        if ((self.outAR < 0) || (self.outAR > self.delayA)) {
                            self.outAR = self.delayA;
                        }
                        inputSampleR += (self.oAR[(self.outAR) as usize]);
                        self.dAR[5] = self.dAR[4];
                        self.dAR[4] = inputSampleR;
                        inputSampleR = ((self.dAR[4] + self.dAR[5]) / 2_f64);
                        allpasstemp = (self.outBR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleR -= (self.oBR[(allpasstemp) as usize] * constallpass);
                        self.oBR[(self.outBR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outBR = self.outBR.wrapping_sub(1);
                        if ((self.outBR < 0) || (self.outBR > self.delayB)) {
                            self.outBR = self.delayB;
                        }
                        inputSampleR += (self.oBR[(self.outBR) as usize]);
                        self.dBR[5] = self.dBR[4];
                        self.dBR[4] = inputSampleR;
                        inputSampleR = ((self.dBR[4] + self.dBR[5]) / 2_f64);
                        allpasstemp = (self.outCR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleR -= (self.oCR[(allpasstemp) as usize] * constallpass);
                        self.oCR[(self.outCR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outCR = self.outCR.wrapping_sub(1);
                        if ((self.outCR < 0) || (self.outCR > self.delayC)) {
                            self.outCR = self.delayC;
                        }
                        inputSampleR += (self.oCR[(self.outCR) as usize]);
                        self.dCR[5] = self.dCR[4];
                        self.dCR[4] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dCR[5]) / 2_f64);
                        allpasstemp = (self.outDR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleR -= (self.oDR[(allpasstemp) as usize] * constallpass);
                        self.oDR[(self.outDR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outDR = self.outDR.wrapping_sub(1);
                        if ((self.outDR < 0) || (self.outDR > self.delayD)) {
                            self.outDR = self.delayD;
                        }
                        inputSampleR += (self.oDR[(self.outDR) as usize]);
                        self.dDR[5] = self.dDR[4];
                        self.dDR[4] = inputSampleR;
                        inputSampleR = ((self.dDR[4] + self.dDR[5]) / 2_f64);
                        allpasstemp = (self.outER).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleR -= (self.oER[(allpasstemp) as usize] * constallpass);
                        self.oER[(self.outER) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outER = self.outER.wrapping_sub(1);
                        if ((self.outER < 0) || (self.outER > self.delayE)) {
                            self.outER = self.delayE;
                        }
                        inputSampleR += (self.oER[(self.outER) as usize]);
                        self.dER[5] = self.dER[4];
                        self.dER[4] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dER[5]) / 2_f64);
                        allpasstemp = (self.outFR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleR -= (self.oFR[(allpasstemp) as usize] * constallpass);
                        self.oFR[(self.outFR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outFR = self.outFR.wrapping_sub(1);
                        if ((self.outFR < 0) || (self.outFR > self.delayF)) {
                            self.outFR = self.delayF;
                        }
                        inputSampleR += (self.oFR[(self.outFR) as usize]);
                        self.dFR[5] = self.dFR[4];
                        self.dFR[4] = inputSampleR;
                        inputSampleR = ((self.dFR[4] + self.dFR[5]) / 2_f64);
                        allpasstemp = (self.outGR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleR -= (self.oGR[(allpasstemp) as usize] * constallpass);
                        self.oGR[(self.outGR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outGR = self.outGR.wrapping_sub(1);
                        if ((self.outGR < 0) || (self.outGR > self.delayG)) {
                            self.outGR = self.delayG;
                        }
                        inputSampleR += (self.oGR[(self.outGR) as usize]);
                        self.dGR[5] = self.dGR[4];
                        self.dGR[4] = inputSampleR;
                        inputSampleR = ((self.dGR[4] + self.dGR[5]) / 2_f64);
                        allpasstemp = (self.outHR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleR -= (self.oHR[(allpasstemp) as usize] * constallpass);
                        self.oHR[(self.outHR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outHR = self.outHR.wrapping_sub(1);
                        if ((self.outHR < 0) || (self.outHR > self.delayH)) {
                            self.outHR = self.delayH;
                        }
                        inputSampleR += (self.oHR[(self.outHR) as usize]);
                        self.dHR[5] = self.dHR[4];
                        self.dHR[4] = inputSampleR;
                        inputSampleR = ((self.dHR[4] + self.dHR[5]) / 2_f64);
                        allpasstemp = (self.outIR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleR -= (self.oIR[(allpasstemp) as usize] * constallpass);
                        self.oIR[(self.outIR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outIR = self.outIR.wrapping_sub(1);
                        if ((self.outIR < 0) || (self.outIR > self.delayI)) {
                            self.outIR = self.delayI;
                        }
                        inputSampleR += (self.oIR[(self.outIR) as usize]);
                        self.dIR[5] = self.dIR[4];
                        self.dIR[4] = inputSampleR;
                        inputSampleR = ((self.dIR[4] + self.dIR[5]) / 2_f64);
                        allpasstemp = (self.outJR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleR -= (self.oJR[(allpasstemp) as usize] * constallpass);
                        self.oJR[(self.outJR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outJR = self.outJR.wrapping_sub(1);
                        if ((self.outJR < 0) || (self.outJR > self.delayJ)) {
                            self.outJR = self.delayJ;
                        }
                        inputSampleR += (self.oJR[(self.outJR) as usize]);
                        self.dJR[5] = self.dJR[4];
                        self.dJR[4] = inputSampleR;
                        inputSampleR = ((self.dJR[4] + self.dJR[5]) / 2_f64);
                        allpasstemp = (self.outKR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleR -= (self.oKR[(allpasstemp) as usize] * constallpass);
                        self.oKR[(self.outKR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outKR = self.outKR.wrapping_sub(1);
                        if ((self.outKR < 0) || (self.outKR > self.delayK)) {
                            self.outKR = self.delayK;
                        }
                        inputSampleR += (self.oKR[(self.outKR) as usize]);
                        self.dKR[5] = self.dKR[4];
                        self.dKR[4] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dKR[5]) / 2_f64);
                        allpasstemp = (self.outLR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleR -= (self.oLR[(allpasstemp) as usize] * constallpass);
                        self.oLR[(self.outLR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outLR = self.outLR.wrapping_sub(1);
                        if ((self.outLR < 0) || (self.outLR > self.delayL)) {
                            self.outLR = self.delayL;
                        }
                        inputSampleR += (self.oLR[(self.outLR) as usize]);
                        self.dLR[5] = self.dLR[4];
                        self.dLR[4] = inputSampleR;
                        inputSampleR = ((self.dLR[4] + self.dLR[5]) / 2_f64);
                        allpasstemp = (self.outMR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleR -= (self.oMR[(allpasstemp) as usize] * constallpass);
                        self.oMR[(self.outMR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outMR = self.outMR.wrapping_sub(1);
                        if ((self.outMR < 0) || (self.outMR > self.delayM)) {
                            self.outMR = self.delayM;
                        }
                        inputSampleR += (self.oMR[(self.outMR) as usize]);
                        self.dMR[5] = self.dMR[4];
                        self.dMR[4] = inputSampleR;
                        inputSampleR = ((self.dMR[4] + self.dMR[5]) / 2_f64);
                        allpasstemp = (self.outNR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleR -= (self.oNR[(allpasstemp) as usize] * constallpass);
                        self.oNR[(self.outNR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outNR = self.outNR.wrapping_sub(1);
                        if ((self.outNR < 0) || (self.outNR > self.delayN)) {
                            self.outNR = self.delayN;
                        }
                        inputSampleR += (self.oNR[(self.outNR) as usize]);
                        self.dNR[5] = self.dNR[4];
                        self.dNR[4] = inputSampleR;
                        inputSampleR = ((self.dNR[4] + self.dNR[5]) / 2_f64);
                        allpasstemp = (self.outOR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleR -= (self.oOR[(allpasstemp) as usize] * constallpass);
                        self.oOR[(self.outOR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outOR = self.outOR.wrapping_sub(1);
                        if ((self.outOR < 0) || (self.outOR > self.delayO)) {
                            self.outOR = self.delayO;
                        }
                        inputSampleR += (self.oOR[(self.outOR) as usize]);
                        self.dOR[5] = self.dOR[4];
                        self.dOR[4] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dOR[5]) / 2_f64);
                        allpasstemp = (self.outPR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleR -= (self.oPR[(allpasstemp) as usize] * constallpass);
                        self.oPR[(self.outPR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outPR = self.outPR.wrapping_sub(1);
                        if ((self.outPR < 0) || (self.outPR > self.delayP)) {
                            self.outPR = self.delayP;
                        }
                        inputSampleR += (self.oPR[(self.outPR) as usize]);
                        self.dPR[5] = self.dPR[4];
                        self.dPR[4] = inputSampleR;
                        inputSampleR = ((self.dPR[4] + self.dPR[5]) / 2_f64);
                        allpasstemp = (self.outQR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleR -= (self.oQR[(allpasstemp) as usize] * constallpass);
                        self.oQR[(self.outQR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outQR = self.outQR.wrapping_sub(1);
                        if ((self.outQR < 0) || (self.outQR > self.delayQ)) {
                            self.outQR = self.delayQ;
                        }
                        inputSampleR += (self.oQR[(self.outQR) as usize]);
                        self.dQR[5] = self.dQR[4];
                        self.dQR[4] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dQR[5]) / 2_f64);
                        allpasstemp = (self.outRR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleR -= (self.oRR[(allpasstemp) as usize] * constallpass);
                        self.oRR[(self.outRR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outRR = self.outRR.wrapping_sub(1);
                        if ((self.outRR < 0) || (self.outRR > self.delayR)) {
                            self.outRR = self.delayR;
                        }
                        inputSampleR += (self.oRR[(self.outRR) as usize]);
                        self.dRR[5] = self.dRR[4];
                        self.dRR[4] = inputSampleR;
                        inputSampleR = ((self.dRR[4] + self.dRR[5]) / 2_f64);
                        allpasstemp = (self.outSR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleR -= (self.oSR[(allpasstemp) as usize] * constallpass);
                        self.oSR[(self.outSR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outSR = self.outSR.wrapping_sub(1);
                        if ((self.outSR < 0) || (self.outSR > self.delayS)) {
                            self.outSR = self.delayS;
                        }
                        inputSampleR += (self.oSR[(self.outSR) as usize]);
                        self.dSR[5] = self.dSR[4];
                        self.dSR[4] = inputSampleR;
                        inputSampleR = ((self.dSR[4] + self.dSR[5]) / 2_f64);
                        allpasstemp = (self.outTR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleR -= (self.oTR[(allpasstemp) as usize] * constallpass);
                        self.oTR[(self.outTR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outTR = self.outTR.wrapping_sub(1);
                        if ((self.outTR < 0) || (self.outTR > self.delayT)) {
                            self.outTR = self.delayT;
                        }
                        inputSampleR += (self.oTR[(self.outTR) as usize]);
                        self.dTR[5] = self.dTR[4];
                        self.dTR[4] = inputSampleR;
                        inputSampleR = ((self.dTR[4] + self.dTR[5]) / 2_f64);
                        allpasstemp = (self.outUR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleR -= (self.oUR[(allpasstemp) as usize] * constallpass);
                        self.oUR[(self.outUR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outUR = self.outUR.wrapping_sub(1);
                        if ((self.outUR < 0) || (self.outUR > self.delayU)) {
                            self.outUR = self.delayU;
                        }
                        inputSampleR += (self.oUR[(self.outUR) as usize]);
                        self.dUR[5] = self.dUR[4];
                        self.dUR[4] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dUR[5]) / 2_f64);
                        allpasstemp = (self.outVR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleR -= (self.oVR[(allpasstemp) as usize] * constallpass);
                        self.oVR[(self.outVR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outVR = self.outVR.wrapping_sub(1);
                        if ((self.outVR < 0) || (self.outVR > self.delayV)) {
                            self.outVR = self.delayV;
                        }
                        inputSampleR += (self.oVR[(self.outVR) as usize]);
                        self.dVR[5] = self.dVR[4];
                        self.dVR[4] = inputSampleR;
                        inputSampleR = ((self.dVR[4] + self.dVR[5]) / 2_f64);
                        allpasstemp = (self.outWR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleR -= (self.oWR[(allpasstemp) as usize] * constallpass);
                        self.oWR[(self.outWR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outWR = self.outWR.wrapping_sub(1);
                        if ((self.outWR < 0) || (self.outWR > self.delayW)) {
                            self.outWR = self.delayW;
                        }
                        inputSampleR += (self.oWR[(self.outWR) as usize]);
                        self.dWR[5] = self.dWR[4];
                        self.dWR[4] = inputSampleR;
                        inputSampleR = ((self.dWR[4] + self.dWR[5]) / 2_f64);
                        allpasstemp = (self.outXR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleR -= (self.oXR[(allpasstemp) as usize] * constallpass);
                        self.oXR[(self.outXR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outXR = self.outXR.wrapping_sub(1);
                        if ((self.outXR < 0) || (self.outXR > self.delayX)) {
                            self.outXR = self.delayX;
                        }
                        inputSampleR += (self.oXR[(self.outXR) as usize]);
                        self.dXR[5] = self.dXR[4];
                        self.dXR[4] = inputSampleR;
                        inputSampleR = ((self.dXR[4] + self.dXR[5]) / 2_f64);
                        allpasstemp = (self.outYR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleR -= (self.oYR[(allpasstemp) as usize] * constallpass);
                        self.oYR[(self.outYR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outYR = self.outYR.wrapping_sub(1);
                        if ((self.outYR < 0) || (self.outYR > self.delayY)) {
                            self.outYR = self.delayY;
                        }
                        inputSampleR += (self.oYR[(self.outYR) as usize]);
                        self.dYR[5] = self.dYR[4];
                        self.dYR[4] = inputSampleR;
                        inputSampleR = ((self.dYR[4] + self.dYR[5]) / 2_f64);
                        allpasstemp = (self.outZR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleR -= (self.oZR[(allpasstemp) as usize] * constallpass);
                        self.oZR[(self.outZR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outZR = self.outZR.wrapping_sub(1);
                        if ((self.outZR < 0) || (self.outZR > self.delayZ)) {
                            self.outZR = self.delayZ;
                        }
                        inputSampleR += (self.oZR[(self.outZR) as usize]);
                        self.dZR[5] = self.dZR[4];
                        self.dZR[4] = inputSampleR;
                        inputSampleR = (self.dZR[4] + self.dZR[5]);
                        break 'sw4;
                    }
                    4 => {
                        allpasstemp = (self.alpAR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleR -= (self.aAR[(allpasstemp) as usize] * constallpass);
                        self.aAR[(self.alpAR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpAR = self.alpAR.wrapping_sub(1);
                        if ((self.alpAR < 0) || (self.alpAR > self.delayA)) {
                            self.alpAR = self.delayA;
                        }
                        inputSampleR += (self.aAR[(self.alpAR) as usize]);
                        self.dAR[2] = self.dAR[1];
                        self.dAR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpBR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleR -= (self.aBR[(allpasstemp) as usize] * constallpass);
                        self.aBR[(self.alpBR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpBR = self.alpBR.wrapping_sub(1);
                        if ((self.alpBR < 0) || (self.alpBR > self.delayB)) {
                            self.alpBR = self.delayB;
                        }
                        inputSampleR += (self.aBR[(self.alpBR) as usize]);
                        self.dBR[2] = self.dBR[1];
                        self.dBR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpCR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleR -= (self.aCR[(allpasstemp) as usize] * constallpass);
                        self.aCR[(self.alpCR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpCR = self.alpCR.wrapping_sub(1);
                        if ((self.alpCR < 0) || (self.alpCR > self.delayC)) {
                            self.alpCR = self.delayC;
                        }
                        inputSampleR += (self.aCR[(self.alpCR) as usize]);
                        self.dCR[2] = self.dCR[1];
                        self.dCR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpDR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleR -= (self.aDR[(allpasstemp) as usize] * constallpass);
                        self.aDR[(self.alpDR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpDR = self.alpDR.wrapping_sub(1);
                        if ((self.alpDR < 0) || (self.alpDR > self.delayD)) {
                            self.alpDR = self.delayD;
                        }
                        inputSampleR += (self.aDR[(self.alpDR) as usize]);
                        self.dDR[2] = self.dDR[1];
                        self.dDR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpER).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleR -= (self.aER[(allpasstemp) as usize] * constallpass);
                        self.aER[(self.alpER) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpER = self.alpER.wrapping_sub(1);
                        if ((self.alpER < 0) || (self.alpER > self.delayE)) {
                            self.alpER = self.delayE;
                        }
                        inputSampleR += (self.aER[(self.alpER) as usize]);
                        self.dER[2] = self.dER[1];
                        self.dER[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpFR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleR -= (self.aFR[(allpasstemp) as usize] * constallpass);
                        self.aFR[(self.alpFR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpFR = self.alpFR.wrapping_sub(1);
                        if ((self.alpFR < 0) || (self.alpFR > self.delayF)) {
                            self.alpFR = self.delayF;
                        }
                        inputSampleR += (self.aFR[(self.alpFR) as usize]);
                        self.dFR[2] = self.dFR[1];
                        self.dFR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpGR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleR -= (self.aGR[(allpasstemp) as usize] * constallpass);
                        self.aGR[(self.alpGR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpGR = self.alpGR.wrapping_sub(1);
                        if ((self.alpGR < 0) || (self.alpGR > self.delayG)) {
                            self.alpGR = self.delayG;
                        }
                        inputSampleR += (self.aGR[(self.alpGR) as usize]);
                        self.dGR[2] = self.dGR[1];
                        self.dGR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpHR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleR -= (self.aHR[(allpasstemp) as usize] * constallpass);
                        self.aHR[(self.alpHR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpHR = self.alpHR.wrapping_sub(1);
                        if ((self.alpHR < 0) || (self.alpHR > self.delayH)) {
                            self.alpHR = self.delayH;
                        }
                        inputSampleR += (self.aHR[(self.alpHR) as usize]);
                        self.dHR[2] = self.dHR[1];
                        self.dHR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpIR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleR -= (self.aIR[(allpasstemp) as usize] * constallpass);
                        self.aIR[(self.alpIR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpIR = self.alpIR.wrapping_sub(1);
                        if ((self.alpIR < 0) || (self.alpIR > self.delayI)) {
                            self.alpIR = self.delayI;
                        }
                        inputSampleR += (self.aIR[(self.alpIR) as usize]);
                        self.dIR[2] = self.dIR[1];
                        self.dIR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpJR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleR -= (self.aJR[(allpasstemp) as usize] * constallpass);
                        self.aJR[(self.alpJR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpJR = self.alpJR.wrapping_sub(1);
                        if ((self.alpJR < 0) || (self.alpJR > self.delayJ)) {
                            self.alpJR = self.delayJ;
                        }
                        inputSampleR += (self.aJR[(self.alpJR) as usize]);
                        self.dJR[2] = self.dJR[1];
                        self.dJR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpKR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleR -= (self.aKR[(allpasstemp) as usize] * constallpass);
                        self.aKR[(self.alpKR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpKR = self.alpKR.wrapping_sub(1);
                        if ((self.alpKR < 0) || (self.alpKR > self.delayK)) {
                            self.alpKR = self.delayK;
                        }
                        inputSampleR += (self.aKR[(self.alpKR) as usize]);
                        self.dKR[2] = self.dKR[1];
                        self.dKR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpLR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleR -= (self.aLR[(allpasstemp) as usize] * constallpass);
                        self.aLR[(self.alpLR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpLR = self.alpLR.wrapping_sub(1);
                        if ((self.alpLR < 0) || (self.alpLR > self.delayL)) {
                            self.alpLR = self.delayL;
                        }
                        inputSampleR += (self.aLR[(self.alpLR) as usize]);
                        self.dLR[2] = self.dLR[1];
                        self.dLR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpMR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleR -= (self.aMR[(allpasstemp) as usize] * constallpass);
                        self.aMR[(self.alpMR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpMR = self.alpMR.wrapping_sub(1);
                        if ((self.alpMR < 0) || (self.alpMR > self.delayM)) {
                            self.alpMR = self.delayM;
                        }
                        inputSampleR += (self.aMR[(self.alpMR) as usize]);
                        self.dMR[2] = self.dMR[1];
                        self.dMR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpNR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleR -= (self.aNR[(allpasstemp) as usize] * constallpass);
                        self.aNR[(self.alpNR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpNR = self.alpNR.wrapping_sub(1);
                        if ((self.alpNR < 0) || (self.alpNR > self.delayN)) {
                            self.alpNR = self.delayN;
                        }
                        inputSampleR += (self.aNR[(self.alpNR) as usize]);
                        self.dNR[2] = self.dNR[1];
                        self.dNR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpOR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleR -= (self.aOR[(allpasstemp) as usize] * constallpass);
                        self.aOR[(self.alpOR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpOR = self.alpOR.wrapping_sub(1);
                        if ((self.alpOR < 0) || (self.alpOR > self.delayO)) {
                            self.alpOR = self.delayO;
                        }
                        inputSampleR += (self.aOR[(self.alpOR) as usize]);
                        self.dOR[2] = self.dOR[1];
                        self.dOR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpPR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleR -= (self.aPR[(allpasstemp) as usize] * constallpass);
                        self.aPR[(self.alpPR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpPR = self.alpPR.wrapping_sub(1);
                        if ((self.alpPR < 0) || (self.alpPR > self.delayP)) {
                            self.alpPR = self.delayP;
                        }
                        inputSampleR += (self.aPR[(self.alpPR) as usize]);
                        self.dPR[2] = self.dPR[1];
                        self.dPR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpQR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleR -= (self.aQR[(allpasstemp) as usize] * constallpass);
                        self.aQR[(self.alpQR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpQR = self.alpQR.wrapping_sub(1);
                        if ((self.alpQR < 0) || (self.alpQR > self.delayQ)) {
                            self.alpQR = self.delayQ;
                        }
                        inputSampleR += (self.aQR[(self.alpQR) as usize]);
                        self.dQR[2] = self.dQR[1];
                        self.dQR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpRR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleR -= (self.aRR[(allpasstemp) as usize] * constallpass);
                        self.aRR[(self.alpRR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpRR = self.alpRR.wrapping_sub(1);
                        if ((self.alpRR < 0) || (self.alpRR > self.delayR)) {
                            self.alpRR = self.delayR;
                        }
                        inputSampleR += (self.aRR[(self.alpRR) as usize]);
                        self.dRR[2] = self.dRR[1];
                        self.dRR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpSR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleR -= (self.aSR[(allpasstemp) as usize] * constallpass);
                        self.aSR[(self.alpSR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpSR = self.alpSR.wrapping_sub(1);
                        if ((self.alpSR < 0) || (self.alpSR > self.delayS)) {
                            self.alpSR = self.delayS;
                        }
                        inputSampleR += (self.aSR[(self.alpSR) as usize]);
                        self.dSR[2] = self.dSR[1];
                        self.dSR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpTR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleR -= (self.aTR[(allpasstemp) as usize] * constallpass);
                        self.aTR[(self.alpTR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpTR = self.alpTR.wrapping_sub(1);
                        if ((self.alpTR < 0) || (self.alpTR > self.delayT)) {
                            self.alpTR = self.delayT;
                        }
                        inputSampleR += (self.aTR[(self.alpTR) as usize]);
                        self.dTR[2] = self.dTR[1];
                        self.dTR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpUR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleR -= (self.aUR[(allpasstemp) as usize] * constallpass);
                        self.aUR[(self.alpUR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpUR = self.alpUR.wrapping_sub(1);
                        if ((self.alpUR < 0) || (self.alpUR > self.delayU)) {
                            self.alpUR = self.delayU;
                        }
                        inputSampleR += (self.aUR[(self.alpUR) as usize]);
                        self.dUR[2] = self.dUR[1];
                        self.dUR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpVR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleR -= (self.aVR[(allpasstemp) as usize] * constallpass);
                        self.aVR[(self.alpVR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpVR = self.alpVR.wrapping_sub(1);
                        if ((self.alpVR < 0) || (self.alpVR > self.delayV)) {
                            self.alpVR = self.delayV;
                        }
                        inputSampleR += (self.aVR[(self.alpVR) as usize]);
                        self.dVR[2] = self.dVR[1];
                        self.dVR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpWR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleR -= (self.aWR[(allpasstemp) as usize] * constallpass);
                        self.aWR[(self.alpWR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpWR = self.alpWR.wrapping_sub(1);
                        if ((self.alpWR < 0) || (self.alpWR > self.delayW)) {
                            self.alpWR = self.delayW;
                        }
                        inputSampleR += (self.aWR[(self.alpWR) as usize]);
                        self.dWR[2] = self.dWR[1];
                        self.dWR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpXR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleR -= (self.aXR[(allpasstemp) as usize] * constallpass);
                        self.aXR[(self.alpXR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpXR = self.alpXR.wrapping_sub(1);
                        if ((self.alpXR < 0) || (self.alpXR > self.delayX)) {
                            self.alpXR = self.delayX;
                        }
                        inputSampleR += (self.aXR[(self.alpXR) as usize]);
                        self.dXR[2] = self.dXR[1];
                        self.dXR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpYR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleR -= (self.aYR[(allpasstemp) as usize] * constallpass);
                        self.aYR[(self.alpYR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpYR = self.alpYR.wrapping_sub(1);
                        if ((self.alpYR < 0) || (self.alpYR > self.delayY)) {
                            self.alpYR = self.delayY;
                        }
                        inputSampleR += (self.aYR[(self.alpYR) as usize]);
                        self.dYR[2] = self.dYR[1];
                        self.dYR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.alpZR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleR -= (self.aZR[(allpasstemp) as usize] * constallpass);
                        self.aZR[(self.alpZR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpZR = self.alpZR.wrapping_sub(1);
                        if ((self.alpZR < 0) || (self.alpZR > self.delayZ)) {
                            self.alpZR = self.delayZ;
                        }
                        inputSampleR += (self.aZR[(self.alpZR) as usize]);
                        self.dZR[2] = self.dZR[1];
                        self.dZR[1] = inputSampleR;
                        inputSampleR = drySampleR;
                        allpasstemp = (self.outAR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleR -= (self.oAR[(allpasstemp) as usize] * constallpass);
                        self.oAR[(self.outAR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outAR = self.outAR.wrapping_sub(1);
                        if ((self.outAR < 0) || (self.outAR > self.delayA)) {
                            self.outAR = self.delayA;
                        }
                        inputSampleR += (self.oAR[(self.outAR) as usize]);
                        self.dAR[5] = self.dAR[4];
                        self.dAR[4] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dAR[2]) / 2_f64);
                        allpasstemp = (self.outBR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleR -= (self.oBR[(allpasstemp) as usize] * constallpass);
                        self.oBR[(self.outBR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outBR = self.outBR.wrapping_sub(1);
                        if ((self.outBR < 0) || (self.outBR > self.delayB)) {
                            self.outBR = self.delayB;
                        }
                        inputSampleR += (self.oBR[(self.outBR) as usize]);
                        self.dBR[5] = self.dBR[4];
                        self.dBR[4] = inputSampleR;
                        inputSampleR = ((self.dBR[1] + self.dBR[2]) / 2_f64);
                        allpasstemp = (self.outCR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleR -= (self.oCR[(allpasstemp) as usize] * constallpass);
                        self.oCR[(self.outCR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outCR = self.outCR.wrapping_sub(1);
                        if ((self.outCR < 0) || (self.outCR > self.delayC)) {
                            self.outCR = self.delayC;
                        }
                        inputSampleR += (self.oCR[(self.outCR) as usize]);
                        self.dCR[5] = self.dCR[4];
                        self.dCR[4] = inputSampleR;
                        inputSampleR = ((self.dCR[1] + self.dCR[2]) / 2_f64);
                        allpasstemp = (self.outDR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleR -= (self.oDR[(allpasstemp) as usize] * constallpass);
                        self.oDR[(self.outDR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outDR = self.outDR.wrapping_sub(1);
                        if ((self.outDR < 0) || (self.outDR > self.delayD)) {
                            self.outDR = self.delayD;
                        }
                        inputSampleR += (self.oDR[(self.outDR) as usize]);
                        self.dDR[5] = self.dDR[4];
                        self.dDR[4] = inputSampleR;
                        inputSampleR = ((self.dDR[1] + self.dDR[2]) / 2_f64);
                        allpasstemp = (self.outER).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleR -= (self.oER[(allpasstemp) as usize] * constallpass);
                        self.oER[(self.outER) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outER = self.outER.wrapping_sub(1);
                        if ((self.outER < 0) || (self.outER > self.delayE)) {
                            self.outER = self.delayE;
                        }
                        inputSampleR += (self.oER[(self.outER) as usize]);
                        self.dER[5] = self.dER[4];
                        self.dER[4] = inputSampleR;
                        inputSampleR = ((self.dER[1] + self.dER[2]) / 2_f64);
                        allpasstemp = (self.outFR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleR -= (self.oFR[(allpasstemp) as usize] * constallpass);
                        self.oFR[(self.outFR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outFR = self.outFR.wrapping_sub(1);
                        if ((self.outFR < 0) || (self.outFR > self.delayF)) {
                            self.outFR = self.delayF;
                        }
                        inputSampleR += (self.oFR[(self.outFR) as usize]);
                        self.dFR[5] = self.dFR[4];
                        self.dFR[4] = inputSampleR;
                        inputSampleR = ((self.dFR[1] + self.dFR[2]) / 2_f64);
                        allpasstemp = (self.outGR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleR -= (self.oGR[(allpasstemp) as usize] * constallpass);
                        self.oGR[(self.outGR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outGR = self.outGR.wrapping_sub(1);
                        if ((self.outGR < 0) || (self.outGR > self.delayG)) {
                            self.outGR = self.delayG;
                        }
                        inputSampleR += (self.oGR[(self.outGR) as usize]);
                        self.dGR[5] = self.dGR[4];
                        self.dGR[4] = inputSampleR;
                        inputSampleR = ((self.dGR[1] + self.dGR[2]) / 2_f64);
                        allpasstemp = (self.outHR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleR -= (self.oHR[(allpasstemp) as usize] * constallpass);
                        self.oHR[(self.outHR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outHR = self.outHR.wrapping_sub(1);
                        if ((self.outHR < 0) || (self.outHR > self.delayH)) {
                            self.outHR = self.delayH;
                        }
                        inputSampleR += (self.oHR[(self.outHR) as usize]);
                        self.dHR[5] = self.dHR[4];
                        self.dHR[4] = inputSampleR;
                        inputSampleR = ((self.dHR[1] + self.dHR[2]) / 2_f64);
                        allpasstemp = (self.outIR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleR -= (self.oIR[(allpasstemp) as usize] * constallpass);
                        self.oIR[(self.outIR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outIR = self.outIR.wrapping_sub(1);
                        if ((self.outIR < 0) || (self.outIR > self.delayI)) {
                            self.outIR = self.delayI;
                        }
                        inputSampleR += (self.oIR[(self.outIR) as usize]);
                        self.dIR[5] = self.dIR[4];
                        self.dIR[4] = inputSampleR;
                        inputSampleR = ((self.dIR[1] + self.dIR[2]) / 2_f64);
                        allpasstemp = (self.outJR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleR -= (self.oJR[(allpasstemp) as usize] * constallpass);
                        self.oJR[(self.outJR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outJR = self.outJR.wrapping_sub(1);
                        if ((self.outJR < 0) || (self.outJR > self.delayJ)) {
                            self.outJR = self.delayJ;
                        }
                        inputSampleR += (self.oJR[(self.outJR) as usize]);
                        self.dJR[5] = self.dJR[4];
                        self.dJR[4] = inputSampleR;
                        inputSampleR = ((self.dJR[1] + self.dJR[2]) / 2_f64);
                        allpasstemp = (self.outKR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleR -= (self.oKR[(allpasstemp) as usize] * constallpass);
                        self.oKR[(self.outKR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outKR = self.outKR.wrapping_sub(1);
                        if ((self.outKR < 0) || (self.outKR > self.delayK)) {
                            self.outKR = self.delayK;
                        }
                        inputSampleR += (self.oKR[(self.outKR) as usize]);
                        self.dKR[5] = self.dKR[4];
                        self.dKR[4] = inputSampleR;
                        inputSampleR = ((self.dKR[1] + self.dKR[2]) / 2_f64);
                        allpasstemp = (self.outLR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleR -= (self.oLR[(allpasstemp) as usize] * constallpass);
                        self.oLR[(self.outLR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outLR = self.outLR.wrapping_sub(1);
                        if ((self.outLR < 0) || (self.outLR > self.delayL)) {
                            self.outLR = self.delayL;
                        }
                        inputSampleR += (self.oLR[(self.outLR) as usize]);
                        self.dLR[5] = self.dLR[4];
                        self.dLR[4] = inputSampleR;
                        inputSampleR = ((self.dLR[1] + self.dLR[2]) / 2_f64);
                        allpasstemp = (self.outMR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleR -= (self.oMR[(allpasstemp) as usize] * constallpass);
                        self.oMR[(self.outMR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outMR = self.outMR.wrapping_sub(1);
                        if ((self.outMR < 0) || (self.outMR > self.delayM)) {
                            self.outMR = self.delayM;
                        }
                        inputSampleR += (self.oMR[(self.outMR) as usize]);
                        self.dMR[5] = self.dMR[4];
                        self.dMR[4] = inputSampleR;
                        inputSampleR = ((self.dMR[1] + self.dMR[2]) / 2_f64);
                        allpasstemp = (self.outNR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleR -= (self.oNR[(allpasstemp) as usize] * constallpass);
                        self.oNR[(self.outNR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outNR = self.outNR.wrapping_sub(1);
                        if ((self.outNR < 0) || (self.outNR > self.delayN)) {
                            self.outNR = self.delayN;
                        }
                        inputSampleR += (self.oNR[(self.outNR) as usize]);
                        self.dNR[5] = self.dNR[4];
                        self.dNR[4] = inputSampleR;
                        inputSampleR = ((self.dNR[1] + self.dNR[2]) / 2_f64);
                        allpasstemp = (self.outOR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleR -= (self.oOR[(allpasstemp) as usize] * constallpass);
                        self.oOR[(self.outOR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outOR = self.outOR.wrapping_sub(1);
                        if ((self.outOR < 0) || (self.outOR > self.delayO)) {
                            self.outOR = self.delayO;
                        }
                        inputSampleR += (self.oOR[(self.outOR) as usize]);
                        self.dOR[5] = self.dOR[4];
                        self.dOR[4] = inputSampleR;
                        inputSampleR = ((self.dOR[1] + self.dOR[2]) / 2_f64);
                        allpasstemp = (self.outPR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleR -= (self.oPR[(allpasstemp) as usize] * constallpass);
                        self.oPR[(self.outPR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outPR = self.outPR.wrapping_sub(1);
                        if ((self.outPR < 0) || (self.outPR > self.delayP)) {
                            self.outPR = self.delayP;
                        }
                        inputSampleR += (self.oPR[(self.outPR) as usize]);
                        self.dPR[5] = self.dPR[4];
                        self.dPR[4] = inputSampleR;
                        inputSampleR = ((self.dPR[1] + self.dPR[2]) / 2_f64);
                        allpasstemp = (self.outQR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleR -= (self.oQR[(allpasstemp) as usize] * constallpass);
                        self.oQR[(self.outQR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outQR = self.outQR.wrapping_sub(1);
                        if ((self.outQR < 0) || (self.outQR > self.delayQ)) {
                            self.outQR = self.delayQ;
                        }
                        inputSampleR += (self.oQR[(self.outQR) as usize]);
                        self.dQR[5] = self.dQR[4];
                        self.dQR[4] = inputSampleR;
                        inputSampleR = ((self.dQR[1] + self.dQR[2]) / 2_f64);
                        allpasstemp = (self.outRR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleR -= (self.oRR[(allpasstemp) as usize] * constallpass);
                        self.oRR[(self.outRR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outRR = self.outRR.wrapping_sub(1);
                        if ((self.outRR < 0) || (self.outRR > self.delayR)) {
                            self.outRR = self.delayR;
                        }
                        inputSampleR += (self.oRR[(self.outRR) as usize]);
                        self.dRR[5] = self.dRR[4];
                        self.dRR[4] = inputSampleR;
                        inputSampleR = ((self.dRR[1] + self.dRR[2]) / 2_f64);
                        allpasstemp = (self.outSR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleR -= (self.oSR[(allpasstemp) as usize] * constallpass);
                        self.oSR[(self.outSR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outSR = self.outSR.wrapping_sub(1);
                        if ((self.outSR < 0) || (self.outSR > self.delayS)) {
                            self.outSR = self.delayS;
                        }
                        inputSampleR += (self.oSR[(self.outSR) as usize]);
                        self.dSR[5] = self.dSR[4];
                        self.dSR[4] = inputSampleR;
                        inputSampleR = ((self.dSR[1] + self.dSR[2]) / 2_f64);
                        allpasstemp = (self.outTR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleR -= (self.oTR[(allpasstemp) as usize] * constallpass);
                        self.oTR[(self.outTR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outTR = self.outTR.wrapping_sub(1);
                        if ((self.outTR < 0) || (self.outTR > self.delayT)) {
                            self.outTR = self.delayT;
                        }
                        inputSampleR += (self.oTR[(self.outTR) as usize]);
                        self.dTR[5] = self.dTR[4];
                        self.dTR[4] = inputSampleR;
                        inputSampleR = ((self.dTR[1] + self.dTR[2]) / 2_f64);
                        allpasstemp = (self.outUR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleR -= (self.oUR[(allpasstemp) as usize] * constallpass);
                        self.oUR[(self.outUR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outUR = self.outUR.wrapping_sub(1);
                        if ((self.outUR < 0) || (self.outUR > self.delayU)) {
                            self.outUR = self.delayU;
                        }
                        inputSampleR += (self.oUR[(self.outUR) as usize]);
                        self.dUR[5] = self.dUR[4];
                        self.dUR[4] = inputSampleR;
                        inputSampleR = ((self.dUR[1] + self.dUR[2]) / 2_f64);
                        allpasstemp = (self.outVR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleR -= (self.oVR[(allpasstemp) as usize] * constallpass);
                        self.oVR[(self.outVR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outVR = self.outVR.wrapping_sub(1);
                        if ((self.outVR < 0) || (self.outVR > self.delayV)) {
                            self.outVR = self.delayV;
                        }
                        inputSampleR += (self.oVR[(self.outVR) as usize]);
                        self.dVR[5] = self.dVR[4];
                        self.dVR[4] = inputSampleR;
                        inputSampleR = ((self.dVR[1] + self.dVR[2]) / 2_f64);
                        allpasstemp = (self.outWR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleR -= (self.oWR[(allpasstemp) as usize] * constallpass);
                        self.oWR[(self.outWR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outWR = self.outWR.wrapping_sub(1);
                        if ((self.outWR < 0) || (self.outWR > self.delayW)) {
                            self.outWR = self.delayW;
                        }
                        inputSampleR += (self.oWR[(self.outWR) as usize]);
                        self.dWR[5] = self.dWR[4];
                        self.dWR[4] = inputSampleR;
                        inputSampleR = ((self.dWR[1] + self.dWR[2]) / 2_f64);
                        allpasstemp = (self.outXR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleR -= (self.oXR[(allpasstemp) as usize] * constallpass);
                        self.oXR[(self.outXR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outXR = self.outXR.wrapping_sub(1);
                        if ((self.outXR < 0) || (self.outXR > self.delayX)) {
                            self.outXR = self.delayX;
                        }
                        inputSampleR += (self.oXR[(self.outXR) as usize]);
                        self.dXR[5] = self.dXR[4];
                        self.dXR[4] = inputSampleR;
                        inputSampleR = ((self.dXR[1] + self.dXR[2]) / 2_f64);
                        allpasstemp = (self.outYR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleR -= (self.oYR[(allpasstemp) as usize] * constallpass);
                        self.oYR[(self.outYR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outYR = self.outYR.wrapping_sub(1);
                        if ((self.outYR < 0) || (self.outYR > self.delayY)) {
                            self.outYR = self.delayY;
                        }
                        inputSampleR += (self.oYR[(self.outYR) as usize]);
                        self.dYR[5] = self.dYR[4];
                        self.dYR[4] = inputSampleR;
                        inputSampleR = ((self.dYR[1] + self.dYR[2]) / 2_f64);
                        allpasstemp = (self.outZR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleR -= (self.oZR[(allpasstemp) as usize] * constallpass);
                        self.oZR[(self.outZR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outZR = self.outZR.wrapping_sub(1);
                        if ((self.outZR < 0) || (self.outZR > self.delayZ)) {
                            self.outZR = self.delayZ;
                        }
                        inputSampleR += (self.oZR[(self.outZR) as usize]);
                        self.dZR[5] = self.dZR[4];
                        self.dZR[4] = inputSampleR;
                        inputSampleR = (self.dBR[4] * dryness);
                        inputSampleR += (self.dCR[4] * dryness);
                        inputSampleR += self.dDR[4];
                        inputSampleR += self.dER[4];
                        inputSampleR += self.dFR[4];
                        inputSampleR += self.dGR[4];
                        inputSampleR += self.dHR[4];
                        inputSampleR += self.dIR[4];
                        inputSampleR += self.dJR[4];
                        inputSampleR += self.dKR[4];
                        inputSampleR += self.dLR[4];
                        inputSampleR += self.dMR[4];
                        inputSampleR += self.dNR[4];
                        inputSampleR += self.dOR[4];
                        inputSampleR += self.dPR[4];
                        inputSampleR += self.dQR[4];
                        inputSampleR += self.dRR[4];
                        inputSampleR += self.dSR[4];
                        inputSampleR += self.dTR[4];
                        inputSampleR += self.dUR[4];
                        inputSampleR += self.dVR[4];
                        inputSampleR += self.dWR[4];
                        inputSampleR += self.dXR[4];
                        inputSampleR += self.dYR[4];
                        inputSampleR += (self.dZR[4] * wetness);
                        inputSampleR += (self.dBR[5] * dryness);
                        inputSampleR += (self.dCR[5] * dryness);
                        inputSampleR += self.dDR[5];
                        inputSampleR += self.dER[5];
                        inputSampleR += self.dFR[5];
                        inputSampleR += self.dGR[5];
                        inputSampleR += self.dHR[5];
                        inputSampleR += self.dIR[5];
                        inputSampleR += self.dJR[5];
                        inputSampleR += self.dKR[5];
                        inputSampleR += self.dLR[5];
                        inputSampleR += self.dMR[5];
                        inputSampleR += self.dNR[5];
                        inputSampleR += self.dOR[5];
                        inputSampleR += self.dPR[5];
                        inputSampleR += self.dQR[5];
                        inputSampleR += self.dRR[5];
                        inputSampleR += self.dSR[5];
                        inputSampleR += self.dTR[5];
                        inputSampleR += self.dUR[5];
                        inputSampleR += self.dVR[5];
                        inputSampleR += self.dWR[5];
                        inputSampleR += self.dXR[5];
                        inputSampleR += self.dYR[5];
                        inputSampleR += (self.dZR[5] * wetness);
                        inputSampleR /= (26_f64 + (wetness * 4_f64));
                        break 'sw4;
                    }
                    5 => {
                        allpasstemp = (self.alpAR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleR -= (self.aAR[(allpasstemp) as usize] * constallpass);
                        self.aAR[(self.alpAR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpAR = self.alpAR.wrapping_sub(1);
                        if ((self.alpAR < 0) || (self.alpAR > self.delayA)) {
                            self.alpAR = self.delayA;
                        }
                        inputSampleR += (self.aAR[(self.alpAR) as usize]);
                        self.dAR[2] = self.dAR[1];
                        self.dAR[1] = inputSampleR;
                        inputSampleR = ((self.dAR[1] + self.dAR[2]) / 2_f64);
                        allpasstemp = (self.alpBR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleR -= (self.aBR[(allpasstemp) as usize] * constallpass);
                        self.aBR[(self.alpBR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpBR = self.alpBR.wrapping_sub(1);
                        if ((self.alpBR < 0) || (self.alpBR > self.delayB)) {
                            self.alpBR = self.delayB;
                        }
                        inputSampleR += (self.aBR[(self.alpBR) as usize]);
                        self.dBR[2] = self.dBR[1];
                        self.dBR[1] = inputSampleR;
                        inputSampleR = ((self.dBR[1] + self.dBR[2]) / 2_f64);
                        allpasstemp = (self.alpCR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleR -= (self.aCR[(allpasstemp) as usize] * constallpass);
                        self.aCR[(self.alpCR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpCR = self.alpCR.wrapping_sub(1);
                        if ((self.alpCR < 0) || (self.alpCR > self.delayC)) {
                            self.alpCR = self.delayC;
                        }
                        inputSampleR += (self.aCR[(self.alpCR) as usize]);
                        self.dCR[2] = self.dCR[1];
                        self.dCR[1] = inputSampleR;
                        inputSampleR = ((self.dCR[1] + self.dCR[2]) / 2_f64);
                        allpasstemp = (self.alpDR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleR -= (self.aDR[(allpasstemp) as usize] * constallpass);
                        self.aDR[(self.alpDR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpDR = self.alpDR.wrapping_sub(1);
                        if ((self.alpDR < 0) || (self.alpDR > self.delayD)) {
                            self.alpDR = self.delayD;
                        }
                        inputSampleR += (self.aDR[(self.alpDR) as usize]);
                        self.dDR[2] = self.dDR[1];
                        self.dDR[1] = inputSampleR;
                        inputSampleR = ((self.dDR[1] + self.dDR[2]) / 2_f64);
                        allpasstemp = (self.alpER).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleR -= (self.aER[(allpasstemp) as usize] * constallpass);
                        self.aER[(self.alpER) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpER = self.alpER.wrapping_sub(1);
                        if ((self.alpER < 0) || (self.alpER > self.delayE)) {
                            self.alpER = self.delayE;
                        }
                        inputSampleR += (self.aER[(self.alpER) as usize]);
                        self.dER[2] = self.dER[1];
                        self.dER[1] = inputSampleR;
                        inputSampleR = ((self.dER[1] + self.dER[2]) / 2_f64);
                        allpasstemp = (self.alpFR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleR -= (self.aFR[(allpasstemp) as usize] * constallpass);
                        self.aFR[(self.alpFR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpFR = self.alpFR.wrapping_sub(1);
                        if ((self.alpFR < 0) || (self.alpFR > self.delayF)) {
                            self.alpFR = self.delayF;
                        }
                        inputSampleR += (self.aFR[(self.alpFR) as usize]);
                        self.dFR[2] = self.dFR[1];
                        self.dFR[1] = inputSampleR;
                        inputSampleR = ((self.dFR[1] + self.dFR[2]) / 2_f64);
                        allpasstemp = (self.alpGR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleR -= (self.aGR[(allpasstemp) as usize] * constallpass);
                        self.aGR[(self.alpGR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpGR = self.alpGR.wrapping_sub(1);
                        if ((self.alpGR < 0) || (self.alpGR > self.delayG)) {
                            self.alpGR = self.delayG;
                        }
                        inputSampleR += (self.aGR[(self.alpGR) as usize]);
                        self.dGR[2] = self.dGR[1];
                        self.dGR[1] = inputSampleR;
                        inputSampleR = ((self.dGR[1] + self.dGR[2]) / 2_f64);
                        allpasstemp = (self.alpHR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleR -= (self.aHR[(allpasstemp) as usize] * constallpass);
                        self.aHR[(self.alpHR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpHR = self.alpHR.wrapping_sub(1);
                        if ((self.alpHR < 0) || (self.alpHR > self.delayH)) {
                            self.alpHR = self.delayH;
                        }
                        inputSampleR += (self.aHR[(self.alpHR) as usize]);
                        self.dHR[2] = self.dHR[1];
                        self.dHR[1] = inputSampleR;
                        inputSampleR = ((self.dHR[1] + self.dHR[2]) / 2_f64);
                        allpasstemp = (self.alpIR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleR -= (self.aIR[(allpasstemp) as usize] * constallpass);
                        self.aIR[(self.alpIR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpIR = self.alpIR.wrapping_sub(1);
                        if ((self.alpIR < 0) || (self.alpIR > self.delayI)) {
                            self.alpIR = self.delayI;
                        }
                        inputSampleR += (self.aIR[(self.alpIR) as usize]);
                        self.dIR[2] = self.dIR[1];
                        self.dIR[1] = inputSampleR;
                        inputSampleR = ((self.dIR[1] + self.dIR[2]) / 2_f64);
                        allpasstemp = (self.alpJR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleR -= (self.aJR[(allpasstemp) as usize] * constallpass);
                        self.aJR[(self.alpJR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpJR = self.alpJR.wrapping_sub(1);
                        if ((self.alpJR < 0) || (self.alpJR > self.delayJ)) {
                            self.alpJR = self.delayJ;
                        }
                        inputSampleR += (self.aJR[(self.alpJR) as usize]);
                        self.dJR[2] = self.dJR[1];
                        self.dJR[1] = inputSampleR;
                        inputSampleR = ((self.dJR[1] + self.dJR[2]) / 2_f64);
                        allpasstemp = (self.alpKR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleR -= (self.aKR[(allpasstemp) as usize] * constallpass);
                        self.aKR[(self.alpKR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpKR = self.alpKR.wrapping_sub(1);
                        if ((self.alpKR < 0) || (self.alpKR > self.delayK)) {
                            self.alpKR = self.delayK;
                        }
                        inputSampleR += (self.aKR[(self.alpKR) as usize]);
                        self.dKR[2] = self.dKR[1];
                        self.dKR[1] = inputSampleR;
                        inputSampleR = ((self.dKR[1] + self.dKR[2]) / 2_f64);
                        allpasstemp = (self.alpLR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleR -= (self.aLR[(allpasstemp) as usize] * constallpass);
                        self.aLR[(self.alpLR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpLR = self.alpLR.wrapping_sub(1);
                        if ((self.alpLR < 0) || (self.alpLR > self.delayL)) {
                            self.alpLR = self.delayL;
                        }
                        inputSampleR += (self.aLR[(self.alpLR) as usize]);
                        self.dLR[2] = self.dLR[1];
                        self.dLR[1] = inputSampleR;
                        inputSampleR = ((self.dLR[1] + self.dLR[2]) / 2_f64);
                        allpasstemp = (self.alpMR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleR -= (self.aMR[(allpasstemp) as usize] * constallpass);
                        self.aMR[(self.alpMR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpMR = self.alpMR.wrapping_sub(1);
                        if ((self.alpMR < 0) || (self.alpMR > self.delayM)) {
                            self.alpMR = self.delayM;
                        }
                        inputSampleR += (self.aMR[(self.alpMR) as usize]);
                        self.dMR[2] = self.dMR[1];
                        self.dMR[1] = inputSampleR;
                        inputSampleR = ((self.dMR[1] + self.dMR[2]) / 2_f64);
                        allpasstemp = (self.alpNR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleR -= (self.aNR[(allpasstemp) as usize] * constallpass);
                        self.aNR[(self.alpNR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpNR = self.alpNR.wrapping_sub(1);
                        if ((self.alpNR < 0) || (self.alpNR > self.delayN)) {
                            self.alpNR = self.delayN;
                        }
                        inputSampleR += (self.aNR[(self.alpNR) as usize]);
                        self.dNR[2] = self.dNR[1];
                        self.dNR[1] = inputSampleR;
                        inputSampleR = ((self.dNR[1] + self.dNR[2]) / 2_f64);
                        allpasstemp = (self.alpOR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleR -= (self.aOR[(allpasstemp) as usize] * constallpass);
                        self.aOR[(self.alpOR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpOR = self.alpOR.wrapping_sub(1);
                        if ((self.alpOR < 0) || (self.alpOR > self.delayO)) {
                            self.alpOR = self.delayO;
                        }
                        inputSampleR += (self.aOR[(self.alpOR) as usize]);
                        self.dOR[2] = self.dOR[1];
                        self.dOR[1] = inputSampleR;
                        inputSampleR = ((self.dOR[1] + self.dOR[2]) / 2_f64);
                        allpasstemp = (self.alpPR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleR -= (self.aPR[(allpasstemp) as usize] * constallpass);
                        self.aPR[(self.alpPR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpPR = self.alpPR.wrapping_sub(1);
                        if ((self.alpPR < 0) || (self.alpPR > self.delayP)) {
                            self.alpPR = self.delayP;
                        }
                        inputSampleR += (self.aPR[(self.alpPR) as usize]);
                        self.dPR[2] = self.dPR[1];
                        self.dPR[1] = inputSampleR;
                        inputSampleR = ((self.dPR[1] + self.dPR[2]) / 2_f64);
                        allpasstemp = (self.alpQR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleR -= (self.aQR[(allpasstemp) as usize] * constallpass);
                        self.aQR[(self.alpQR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpQR = self.alpQR.wrapping_sub(1);
                        if ((self.alpQR < 0) || (self.alpQR > self.delayQ)) {
                            self.alpQR = self.delayQ;
                        }
                        inputSampleR += (self.aQR[(self.alpQR) as usize]);
                        self.dQR[2] = self.dQR[1];
                        self.dQR[1] = inputSampleR;
                        inputSampleR = ((self.dQR[1] + self.dQR[2]) / 2_f64);
                        allpasstemp = (self.alpRR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleR -= (self.aRR[(allpasstemp) as usize] * constallpass);
                        self.aRR[(self.alpRR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpRR = self.alpRR.wrapping_sub(1);
                        if ((self.alpRR < 0) || (self.alpRR > self.delayR)) {
                            self.alpRR = self.delayR;
                        }
                        inputSampleR += (self.aRR[(self.alpRR) as usize]);
                        self.dRR[2] = self.dRR[1];
                        self.dRR[1] = inputSampleR;
                        inputSampleR = ((self.dRR[1] + self.dRR[2]) / 2_f64);
                        allpasstemp = (self.alpSR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleR -= (self.aSR[(allpasstemp) as usize] * constallpass);
                        self.aSR[(self.alpSR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpSR = self.alpSR.wrapping_sub(1);
                        if ((self.alpSR < 0) || (self.alpSR > self.delayS)) {
                            self.alpSR = self.delayS;
                        }
                        inputSampleR += (self.aSR[(self.alpSR) as usize]);
                        self.dSR[2] = self.dSR[1];
                        self.dSR[1] = inputSampleR;
                        inputSampleR = ((self.dSR[1] + self.dSR[2]) / 2_f64);
                        allpasstemp = (self.alpTR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleR -= (self.aTR[(allpasstemp) as usize] * constallpass);
                        self.aTR[(self.alpTR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpTR = self.alpTR.wrapping_sub(1);
                        if ((self.alpTR < 0) || (self.alpTR > self.delayT)) {
                            self.alpTR = self.delayT;
                        }
                        inputSampleR += (self.aTR[(self.alpTR) as usize]);
                        self.dTR[2] = self.dTR[1];
                        self.dTR[1] = inputSampleR;
                        inputSampleR = ((self.dTR[1] + self.dTR[2]) / 2_f64);
                        allpasstemp = (self.alpUR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleR -= (self.aUR[(allpasstemp) as usize] * constallpass);
                        self.aUR[(self.alpUR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpUR = self.alpUR.wrapping_sub(1);
                        if ((self.alpUR < 0) || (self.alpUR > self.delayU)) {
                            self.alpUR = self.delayU;
                        }
                        inputSampleR += (self.aUR[(self.alpUR) as usize]);
                        self.dUR[2] = self.dUR[1];
                        self.dUR[1] = inputSampleR;
                        inputSampleR = ((self.dUR[1] + self.dUR[2]) / 2_f64);
                        allpasstemp = (self.alpVR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleR -= (self.aVR[(allpasstemp) as usize] * constallpass);
                        self.aVR[(self.alpVR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpVR = self.alpVR.wrapping_sub(1);
                        if ((self.alpVR < 0) || (self.alpVR > self.delayV)) {
                            self.alpVR = self.delayV;
                        }
                        inputSampleR += (self.aVR[(self.alpVR) as usize]);
                        self.dVR[2] = self.dVR[1];
                        self.dVR[1] = inputSampleR;
                        inputSampleR = ((self.dVR[1] + self.dVR[2]) / 2_f64);
                        allpasstemp = (self.alpWR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleR -= (self.aWR[(allpasstemp) as usize] * constallpass);
                        self.aWR[(self.alpWR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpWR = self.alpWR.wrapping_sub(1);
                        if ((self.alpWR < 0) || (self.alpWR > self.delayW)) {
                            self.alpWR = self.delayW;
                        }
                        inputSampleR += (self.aWR[(self.alpWR) as usize]);
                        self.dWR[2] = self.dWR[1];
                        self.dWR[1] = inputSampleR;
                        inputSampleR = ((self.dWR[1] + self.dWR[2]) / 2_f64);
                        allpasstemp = (self.alpXR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleR -= (self.aXR[(allpasstemp) as usize] * constallpass);
                        self.aXR[(self.alpXR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpXR = self.alpXR.wrapping_sub(1);
                        if ((self.alpXR < 0) || (self.alpXR > self.delayX)) {
                            self.alpXR = self.delayX;
                        }
                        inputSampleR += (self.aXR[(self.alpXR) as usize]);
                        self.dXR[2] = self.dXR[1];
                        self.dXR[1] = inputSampleR;
                        inputSampleR = ((self.dXR[1] + self.dXR[2]) / 2_f64);
                        allpasstemp = (self.alpYR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleR -= (self.aYR[(allpasstemp) as usize] * constallpass);
                        self.aYR[(self.alpYR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpYR = self.alpYR.wrapping_sub(1);
                        if ((self.alpYR < 0) || (self.alpYR > self.delayY)) {
                            self.alpYR = self.delayY;
                        }
                        inputSampleR += (self.aYR[(self.alpYR) as usize]);
                        self.dYR[2] = self.dYR[1];
                        self.dYR[1] = inputSampleR;
                        inputSampleR = ((self.dYR[1] + self.dYR[2]) / 2_f64);
                        allpasstemp = (self.alpZR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleR -= (self.aZR[(allpasstemp) as usize] * constallpass);
                        self.aZR[(self.alpZR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpZR = self.alpZR.wrapping_sub(1);
                        if ((self.alpZR < 0) || (self.alpZR > self.delayZ)) {
                            self.alpZR = self.delayZ;
                        }
                        inputSampleR += (self.aZR[(self.alpZR) as usize]);
                        self.dZR[2] = self.dZR[1];
                        self.dZR[1] = inputSampleR;
                        inputSampleR = ((self.dZR[1] + self.dZR[2]) / 2_f64);
                        allpasstemp = (self.outAR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleR -= (self.oAR[(allpasstemp) as usize] * constallpass);
                        self.oAR[(self.outAR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outAR = self.outAR.wrapping_sub(1);
                        if ((self.outAR < 0) || (self.outAR > self.delayA)) {
                            self.outAR = self.delayA;
                        }
                        inputSampleR += (self.oAR[(self.outAR) as usize]);
                        self.dAR[5] = self.dAR[4];
                        self.dAR[4] = inputSampleR;
                        inputSampleR = ((self.dAR[4] + self.dAR[5]) / 2_f64);
                        allpasstemp = (self.outBR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleR -= (self.oBR[(allpasstemp) as usize] * constallpass);
                        self.oBR[(self.outBR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outBR = self.outBR.wrapping_sub(1);
                        if ((self.outBR < 0) || (self.outBR > self.delayB)) {
                            self.outBR = self.delayB;
                        }
                        inputSampleR += (self.oBR[(self.outBR) as usize]);
                        self.dBR[5] = self.dBR[4];
                        self.dBR[4] = inputSampleR;
                        inputSampleR = ((self.dBR[4] + self.dBR[5]) / 2_f64);
                        allpasstemp = (self.outCR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleR -= (self.oCR[(allpasstemp) as usize] * constallpass);
                        self.oCR[(self.outCR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outCR = self.outCR.wrapping_sub(1);
                        if ((self.outCR < 0) || (self.outCR > self.delayC)) {
                            self.outCR = self.delayC;
                        }
                        inputSampleR += (self.oCR[(self.outCR) as usize]);
                        self.dCR[5] = self.dCR[4];
                        self.dCR[4] = inputSampleR;
                        inputSampleR = ((self.dCR[4] + self.dCR[5]) / 2_f64);
                        allpasstemp = (self.outDR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleR -= (self.oDR[(allpasstemp) as usize] * constallpass);
                        self.oDR[(self.outDR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outDR = self.outDR.wrapping_sub(1);
                        if ((self.outDR < 0) || (self.outDR > self.delayD)) {
                            self.outDR = self.delayD;
                        }
                        inputSampleR += (self.oDR[(self.outDR) as usize]);
                        self.dDR[5] = self.dDR[4];
                        self.dDR[4] = inputSampleR;
                        inputSampleR = ((self.dDR[4] + self.dDR[5]) / 2_f64);
                        allpasstemp = (self.outER).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleR -= (self.oER[(allpasstemp) as usize] * constallpass);
                        self.oER[(self.outER) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outER = self.outER.wrapping_sub(1);
                        if ((self.outER < 0) || (self.outER > self.delayE)) {
                            self.outER = self.delayE;
                        }
                        inputSampleR += (self.oER[(self.outER) as usize]);
                        self.dER[5] = self.dER[4];
                        self.dER[4] = inputSampleR;
                        inputSampleR = ((self.dER[4] + self.dER[5]) / 2_f64);
                        allpasstemp = (self.outFR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleR -= (self.oFR[(allpasstemp) as usize] * constallpass);
                        self.oFR[(self.outFR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outFR = self.outFR.wrapping_sub(1);
                        if ((self.outFR < 0) || (self.outFR > self.delayF)) {
                            self.outFR = self.delayF;
                        }
                        inputSampleR += (self.oFR[(self.outFR) as usize]);
                        self.dFR[5] = self.dFR[4];
                        self.dFR[4] = inputSampleR;
                        inputSampleR = ((self.dFR[4] + self.dFR[5]) / 2_f64);
                        allpasstemp = (self.outGR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleR -= (self.oGR[(allpasstemp) as usize] * constallpass);
                        self.oGR[(self.outGR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outGR = self.outGR.wrapping_sub(1);
                        if ((self.outGR < 0) || (self.outGR > self.delayG)) {
                            self.outGR = self.delayG;
                        }
                        inputSampleR += (self.oGR[(self.outGR) as usize]);
                        self.dGR[5] = self.dGR[4];
                        self.dGR[4] = inputSampleR;
                        inputSampleR = ((self.dGR[4] + self.dGR[5]) / 2_f64);
                        allpasstemp = (self.outHR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleR -= (self.oHR[(allpasstemp) as usize] * constallpass);
                        self.oHR[(self.outHR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outHR = self.outHR.wrapping_sub(1);
                        if ((self.outHR < 0) || (self.outHR > self.delayH)) {
                            self.outHR = self.delayH;
                        }
                        inputSampleR += (self.oHR[(self.outHR) as usize]);
                        self.dHR[5] = self.dHR[4];
                        self.dHR[4] = inputSampleR;
                        inputSampleR = ((self.dHR[4] + self.dHR[5]) / 2_f64);
                        allpasstemp = (self.outIR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleR -= (self.oIR[(allpasstemp) as usize] * constallpass);
                        self.oIR[(self.outIR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outIR = self.outIR.wrapping_sub(1);
                        if ((self.outIR < 0) || (self.outIR > self.delayI)) {
                            self.outIR = self.delayI;
                        }
                        inputSampleR += (self.oIR[(self.outIR) as usize]);
                        self.dIR[5] = self.dIR[4];
                        self.dIR[4] = inputSampleR;
                        inputSampleR = ((self.dIR[4] + self.dIR[5]) / 2_f64);
                        allpasstemp = (self.outJR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleR -= (self.oJR[(allpasstemp) as usize] * constallpass);
                        self.oJR[(self.outJR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outJR = self.outJR.wrapping_sub(1);
                        if ((self.outJR < 0) || (self.outJR > self.delayJ)) {
                            self.outJR = self.delayJ;
                        }
                        inputSampleR += (self.oJR[(self.outJR) as usize]);
                        self.dJR[5] = self.dJR[4];
                        self.dJR[4] = inputSampleR;
                        inputSampleR = ((self.dJR[4] + self.dJR[5]) / 2_f64);
                        allpasstemp = (self.outKR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleR -= (self.oKR[(allpasstemp) as usize] * constallpass);
                        self.oKR[(self.outKR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outKR = self.outKR.wrapping_sub(1);
                        if ((self.outKR < 0) || (self.outKR > self.delayK)) {
                            self.outKR = self.delayK;
                        }
                        inputSampleR += (self.oKR[(self.outKR) as usize]);
                        self.dKR[5] = self.dKR[4];
                        self.dKR[4] = inputSampleR;
                        inputSampleR = ((self.dKR[4] + self.dKR[5]) / 2_f64);
                        allpasstemp = (self.outLR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleR -= (self.oLR[(allpasstemp) as usize] * constallpass);
                        self.oLR[(self.outLR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outLR = self.outLR.wrapping_sub(1);
                        if ((self.outLR < 0) || (self.outLR > self.delayL)) {
                            self.outLR = self.delayL;
                        }
                        inputSampleR += (self.oLR[(self.outLR) as usize]);
                        self.dLR[5] = self.dLR[4];
                        self.dLR[4] = inputSampleR;
                        inputSampleR = ((self.dLR[4] + self.dLR[5]) / 2_f64);
                        allpasstemp = (self.outMR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleR -= (self.oMR[(allpasstemp) as usize] * constallpass);
                        self.oMR[(self.outMR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outMR = self.outMR.wrapping_sub(1);
                        if ((self.outMR < 0) || (self.outMR > self.delayM)) {
                            self.outMR = self.delayM;
                        }
                        inputSampleR += (self.oMR[(self.outMR) as usize]);
                        self.dMR[5] = self.dMR[4];
                        self.dMR[4] = inputSampleR;
                        inputSampleR = ((self.dMR[4] + self.dMR[5]) / 2_f64);
                        allpasstemp = (self.outNR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleR -= (self.oNR[(allpasstemp) as usize] * constallpass);
                        self.oNR[(self.outNR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outNR = self.outNR.wrapping_sub(1);
                        if ((self.outNR < 0) || (self.outNR > self.delayN)) {
                            self.outNR = self.delayN;
                        }
                        inputSampleR += (self.oNR[(self.outNR) as usize]);
                        self.dNR[5] = self.dNR[4];
                        self.dNR[4] = inputSampleR;
                        inputSampleR = ((self.dNR[4] + self.dNR[5]) / 2_f64);
                        allpasstemp = (self.outOR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleR -= (self.oOR[(allpasstemp) as usize] * constallpass);
                        self.oOR[(self.outOR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outOR = self.outOR.wrapping_sub(1);
                        if ((self.outOR < 0) || (self.outOR > self.delayO)) {
                            self.outOR = self.delayO;
                        }
                        inputSampleR += (self.oOR[(self.outOR) as usize]);
                        self.dOR[5] = self.dOR[4];
                        self.dOR[4] = inputSampleR;
                        inputSampleR = ((self.dOR[4] + self.dOR[5]) / 2_f64);
                        allpasstemp = (self.outPR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleR -= (self.oPR[(allpasstemp) as usize] * constallpass);
                        self.oPR[(self.outPR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outPR = self.outPR.wrapping_sub(1);
                        if ((self.outPR < 0) || (self.outPR > self.delayP)) {
                            self.outPR = self.delayP;
                        }
                        inputSampleR += (self.oPR[(self.outPR) as usize]);
                        self.dPR[5] = self.dPR[4];
                        self.dPR[4] = inputSampleR;
                        inputSampleR = ((self.dPR[4] + self.dPR[5]) / 2_f64);
                        allpasstemp = (self.outQR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleR -= (self.oQR[(allpasstemp) as usize] * constallpass);
                        self.oQR[(self.outQR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outQR = self.outQR.wrapping_sub(1);
                        if ((self.outQR < 0) || (self.outQR > self.delayQ)) {
                            self.outQR = self.delayQ;
                        }
                        inputSampleR += (self.oQR[(self.outQR) as usize]);
                        self.dQR[5] = self.dQR[4];
                        self.dQR[4] = inputSampleR;
                        inputSampleR = ((self.dQR[4] + self.dQR[5]) / 2_f64);
                        allpasstemp = (self.outRR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleR -= (self.oRR[(allpasstemp) as usize] * constallpass);
                        self.oRR[(self.outRR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outRR = self.outRR.wrapping_sub(1);
                        if ((self.outRR < 0) || (self.outRR > self.delayR)) {
                            self.outRR = self.delayR;
                        }
                        inputSampleR += (self.oRR[(self.outRR) as usize]);
                        self.dRR[5] = self.dRR[4];
                        self.dRR[4] = inputSampleR;
                        inputSampleR = ((self.dRR[4] + self.dRR[5]) / 2_f64);
                        allpasstemp = (self.outSR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleR -= (self.oSR[(allpasstemp) as usize] * constallpass);
                        self.oSR[(self.outSR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outSR = self.outSR.wrapping_sub(1);
                        if ((self.outSR < 0) || (self.outSR > self.delayS)) {
                            self.outSR = self.delayS;
                        }
                        inputSampleR += (self.oSR[(self.outSR) as usize]);
                        self.dSR[5] = self.dSR[4];
                        self.dSR[4] = inputSampleR;
                        inputSampleR = ((self.dSR[4] + self.dSR[5]) / 2_f64);
                        allpasstemp = (self.outTR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleR -= (self.oTR[(allpasstemp) as usize] * constallpass);
                        self.oTR[(self.outTR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outTR = self.outTR.wrapping_sub(1);
                        if ((self.outTR < 0) || (self.outTR > self.delayT)) {
                            self.outTR = self.delayT;
                        }
                        inputSampleR += (self.oTR[(self.outTR) as usize]);
                        self.dTR[5] = self.dTR[4];
                        self.dTR[4] = inputSampleR;
                        inputSampleR = ((self.dTR[4] + self.dTR[5]) / 2_f64);
                        allpasstemp = (self.outUR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleR -= (self.oUR[(allpasstemp) as usize] * constallpass);
                        self.oUR[(self.outUR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outUR = self.outUR.wrapping_sub(1);
                        if ((self.outUR < 0) || (self.outUR > self.delayU)) {
                            self.outUR = self.delayU;
                        }
                        inputSampleR += (self.oUR[(self.outUR) as usize]);
                        self.dUR[5] = self.dUR[4];
                        self.dUR[4] = inputSampleR;
                        inputSampleR = ((self.dUR[4] + self.dUR[5]) / 2_f64);
                        allpasstemp = (self.outVR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleR -= (self.oVR[(allpasstemp) as usize] * constallpass);
                        self.oVR[(self.outVR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outVR = self.outVR.wrapping_sub(1);
                        if ((self.outVR < 0) || (self.outVR > self.delayV)) {
                            self.outVR = self.delayV;
                        }
                        inputSampleR += (self.oVR[(self.outVR) as usize]);
                        self.dVR[5] = self.dVR[4];
                        self.dVR[4] = inputSampleR;
                        inputSampleR = ((self.dVR[4] + self.dVR[5]) / 2_f64);
                        allpasstemp = (self.outWR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleR -= (self.oWR[(allpasstemp) as usize] * constallpass);
                        self.oWR[(self.outWR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outWR = self.outWR.wrapping_sub(1);
                        if ((self.outWR < 0) || (self.outWR > self.delayW)) {
                            self.outWR = self.delayW;
                        }
                        inputSampleR += (self.oWR[(self.outWR) as usize]);
                        self.dWR[5] = self.dWR[4];
                        self.dWR[4] = inputSampleR;
                        inputSampleR = ((self.dWR[4] + self.dWR[5]) / 2_f64);
                        allpasstemp = (self.outXR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleR -= (self.oXR[(allpasstemp) as usize] * constallpass);
                        self.oXR[(self.outXR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outXR = self.outXR.wrapping_sub(1);
                        if ((self.outXR < 0) || (self.outXR > self.delayX)) {
                            self.outXR = self.delayX;
                        }
                        inputSampleR += (self.oXR[(self.outXR) as usize]);
                        self.dXR[5] = self.dXR[4];
                        self.dXR[4] = inputSampleR;
                        inputSampleR = ((self.dXR[4] + self.dXR[5]) / 2_f64);
                        allpasstemp = (self.outYR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleR -= (self.oYR[(allpasstemp) as usize] * constallpass);
                        self.oYR[(self.outYR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outYR = self.outYR.wrapping_sub(1);
                        if ((self.outYR < 0) || (self.outYR > self.delayY)) {
                            self.outYR = self.delayY;
                        }
                        inputSampleR += (self.oYR[(self.outYR) as usize]);
                        self.dYR[5] = self.dYR[4];
                        self.dYR[4] = inputSampleR;
                        inputSampleR = ((self.dYR[4] + self.dYR[5]) / 2_f64);
                        allpasstemp = (self.outZR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleR -= (self.oZR[(allpasstemp) as usize] * constallpass);
                        self.oZR[(self.outZR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outZR = self.outZR.wrapping_sub(1);
                        if ((self.outZR < 0) || (self.outZR > self.delayZ)) {
                            self.outZR = self.delayZ;
                        }
                        inputSampleR += (self.oZR[(self.outZR) as usize]);
                        self.dZR[5] = self.dZR[4];
                        self.dZR[4] = inputSampleR;
                        inputSampleR = ((self.dZR[4] + self.dZR[5]) / 2_f64);
                        break 'sw4;
                    }
                    6 => {
                        allpasstemp = (self.alpAR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleR -= (self.aAR[(allpasstemp) as usize] * constallpass);
                        self.aAR[(self.alpAR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpAR = self.alpAR.wrapping_sub(1);
                        if ((self.alpAR < 0) || (self.alpAR > self.delayA)) {
                            self.alpAR = self.delayA;
                        }
                        inputSampleR += (self.aAR[(self.alpAR) as usize]);
                        self.dAR[3] = self.dAR[2];
                        self.dAR[2] = self.dAR[1];
                        self.dAR[1] = inputSampleR;
                        inputSampleR = (((self.dAR[1] + self.dAR[2]) + self.dZR[3]) / 3_f64);
                        allpasstemp = (self.alpBR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleR -= (self.aBR[(allpasstemp) as usize] * constallpass);
                        self.aBR[(self.alpBR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpBR = self.alpBR.wrapping_sub(1);
                        if ((self.alpBR < 0) || (self.alpBR > self.delayB)) {
                            self.alpBR = self.delayB;
                        }
                        inputSampleR += (self.aBR[(self.alpBR) as usize]);
                        self.dBR[3] = self.dBR[2];
                        self.dBR[2] = self.dBR[1];
                        self.dBR[1] = inputSampleR;
                        inputSampleR = (((self.dBR[1] + self.dBR[2]) + self.dBR[3]) / 3_f64);
                        allpasstemp = (self.alpCR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleR -= (self.aCR[(allpasstemp) as usize] * constallpass);
                        self.aCR[(self.alpCR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpCR = self.alpCR.wrapping_sub(1);
                        if ((self.alpCR < 0) || (self.alpCR > self.delayC)) {
                            self.alpCR = self.delayC;
                        }
                        inputSampleR += (self.aCR[(self.alpCR) as usize]);
                        self.dCR[3] = self.dCR[2];
                        self.dCR[2] = self.dCR[1];
                        self.dCR[1] = inputSampleR;
                        inputSampleR = (((self.dCR[1] + self.dCR[2]) + self.dCR[3]) / 3_f64);
                        allpasstemp = (self.alpDR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleR -= (self.aDR[(allpasstemp) as usize] * constallpass);
                        self.aDR[(self.alpDR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpDR = self.alpDR.wrapping_sub(1);
                        if ((self.alpDR < 0) || (self.alpDR > self.delayD)) {
                            self.alpDR = self.delayD;
                        }
                        inputSampleR += (self.aDR[(self.alpDR) as usize]);
                        self.dDR[3] = self.dDR[2];
                        self.dDR[2] = self.dDR[1];
                        self.dDR[1] = inputSampleR;
                        inputSampleR = (((self.dDR[1] + self.dDR[2]) + self.dDR[3]) / 3_f64);
                        allpasstemp = (self.alpER).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleR -= (self.aER[(allpasstemp) as usize] * constallpass);
                        self.aER[(self.alpER) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpER = self.alpER.wrapping_sub(1);
                        if ((self.alpER < 0) || (self.alpER > self.delayE)) {
                            self.alpER = self.delayE;
                        }
                        inputSampleR += (self.aER[(self.alpER) as usize]);
                        self.dER[3] = self.dER[2];
                        self.dER[2] = self.dER[1];
                        self.dER[1] = inputSampleR;
                        inputSampleR = (((self.dER[1] + self.dER[2]) + self.dER[3]) / 3_f64);
                        allpasstemp = (self.alpFR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleR -= (self.aFR[(allpasstemp) as usize] * constallpass);
                        self.aFR[(self.alpFR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpFR = self.alpFR.wrapping_sub(1);
                        if ((self.alpFR < 0) || (self.alpFR > self.delayF)) {
                            self.alpFR = self.delayF;
                        }
                        inputSampleR += (self.aFR[(self.alpFR) as usize]);
                        self.dFR[3] = self.dFR[2];
                        self.dFR[2] = self.dFR[1];
                        self.dFR[1] = inputSampleR;
                        inputSampleR = (((self.dFR[1] + self.dFR[2]) + self.dFR[3]) / 3_f64);
                        allpasstemp = (self.alpGR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleR -= (self.aGR[(allpasstemp) as usize] * constallpass);
                        self.aGR[(self.alpGR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpGR = self.alpGR.wrapping_sub(1);
                        if ((self.alpGR < 0) || (self.alpGR > self.delayG)) {
                            self.alpGR = self.delayG;
                        }
                        inputSampleR += (self.aGR[(self.alpGR) as usize]);
                        self.dGR[3] = self.dGR[2];
                        self.dGR[2] = self.dGR[1];
                        self.dGR[1] = inputSampleR;
                        inputSampleR = (((self.dGR[1] + self.dGR[2]) + self.dGR[3]) / 3_f64);
                        allpasstemp = (self.alpHR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleR -= (self.aHR[(allpasstemp) as usize] * constallpass);
                        self.aHR[(self.alpHR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpHR = self.alpHR.wrapping_sub(1);
                        if ((self.alpHR < 0) || (self.alpHR > self.delayH)) {
                            self.alpHR = self.delayH;
                        }
                        inputSampleR += (self.aHR[(self.alpHR) as usize]);
                        self.dHR[3] = self.dHR[2];
                        self.dHR[2] = self.dHR[1];
                        self.dHR[1] = inputSampleR;
                        inputSampleR = (((self.dHR[1] + self.dHR[2]) + self.dHR[3]) / 3_f64);
                        allpasstemp = (self.alpIR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleR -= (self.aIR[(allpasstemp) as usize] * constallpass);
                        self.aIR[(self.alpIR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpIR = self.alpIR.wrapping_sub(1);
                        if ((self.alpIR < 0) || (self.alpIR > self.delayI)) {
                            self.alpIR = self.delayI;
                        }
                        inputSampleR += (self.aIR[(self.alpIR) as usize]);
                        self.dIR[3] = self.dIR[2];
                        self.dIR[2] = self.dIR[1];
                        self.dIR[1] = inputSampleR;
                        inputSampleR = (((self.dIR[1] + self.dIR[2]) + self.dIR[3]) / 3_f64);
                        allpasstemp = (self.alpJR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleR -= (self.aJR[(allpasstemp) as usize] * constallpass);
                        self.aJR[(self.alpJR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpJR = self.alpJR.wrapping_sub(1);
                        if ((self.alpJR < 0) || (self.alpJR > self.delayJ)) {
                            self.alpJR = self.delayJ;
                        }
                        inputSampleR += (self.aJR[(self.alpJR) as usize]);
                        self.dJR[3] = self.dJR[2];
                        self.dJR[2] = self.dJR[1];
                        self.dJR[1] = inputSampleR;
                        inputSampleR = (((self.dJR[1] + self.dJR[2]) + self.dJR[3]) / 3_f64);
                        allpasstemp = (self.alpKR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleR -= (self.aKR[(allpasstemp) as usize] * constallpass);
                        self.aKR[(self.alpKR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpKR = self.alpKR.wrapping_sub(1);
                        if ((self.alpKR < 0) || (self.alpKR > self.delayK)) {
                            self.alpKR = self.delayK;
                        }
                        inputSampleR += (self.aKR[(self.alpKR) as usize]);
                        self.dKR[3] = self.dKR[2];
                        self.dKR[2] = self.dKR[1];
                        self.dKR[1] = inputSampleR;
                        inputSampleR = (((self.dKR[1] + self.dKR[2]) + self.dKR[3]) / 3_f64);
                        allpasstemp = (self.alpLR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleR -= (self.aLR[(allpasstemp) as usize] * constallpass);
                        self.aLR[(self.alpLR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpLR = self.alpLR.wrapping_sub(1);
                        if ((self.alpLR < 0) || (self.alpLR > self.delayL)) {
                            self.alpLR = self.delayL;
                        }
                        inputSampleR += (self.aLR[(self.alpLR) as usize]);
                        self.dLR[3] = self.dLR[2];
                        self.dLR[2] = self.dLR[1];
                        self.dLR[1] = inputSampleR;
                        inputSampleR = (((self.dLR[1] + self.dLR[2]) + self.dLR[3]) / 3_f64);
                        allpasstemp = (self.alpMR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleR -= (self.aMR[(allpasstemp) as usize] * constallpass);
                        self.aMR[(self.alpMR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpMR = self.alpMR.wrapping_sub(1);
                        if ((self.alpMR < 0) || (self.alpMR > self.delayM)) {
                            self.alpMR = self.delayM;
                        }
                        inputSampleR += (self.aMR[(self.alpMR) as usize]);
                        self.dMR[3] = self.dMR[2];
                        self.dMR[2] = self.dMR[1];
                        self.dMR[1] = inputSampleR;
                        inputSampleR = (((self.dMR[1] + self.dMR[2]) + self.dMR[3]) / 3_f64);
                        allpasstemp = (self.alpNR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleR -= (self.aNR[(allpasstemp) as usize] * constallpass);
                        self.aNR[(self.alpNR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpNR = self.alpNR.wrapping_sub(1);
                        if ((self.alpNR < 0) || (self.alpNR > self.delayN)) {
                            self.alpNR = self.delayN;
                        }
                        inputSampleR += (self.aNR[(self.alpNR) as usize]);
                        self.dNR[3] = self.dNR[2];
                        self.dNR[2] = self.dNR[1];
                        self.dNR[1] = inputSampleR;
                        inputSampleR = (((self.dNR[1] + self.dNR[2]) + self.dNR[3]) / 3_f64);
                        allpasstemp = (self.alpOR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleR -= (self.aOR[(allpasstemp) as usize] * constallpass);
                        self.aOR[(self.alpOR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpOR = self.alpOR.wrapping_sub(1);
                        if ((self.alpOR < 0) || (self.alpOR > self.delayO)) {
                            self.alpOR = self.delayO;
                        }
                        inputSampleR += (self.aOR[(self.alpOR) as usize]);
                        self.dOR[3] = self.dOR[2];
                        self.dOR[2] = self.dOR[1];
                        self.dOR[1] = inputSampleR;
                        inputSampleR = (((self.dOR[1] + self.dOR[2]) + self.dOR[3]) / 3_f64);
                        allpasstemp = (self.alpPR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleR -= (self.aPR[(allpasstemp) as usize] * constallpass);
                        self.aPR[(self.alpPR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpPR = self.alpPR.wrapping_sub(1);
                        if ((self.alpPR < 0) || (self.alpPR > self.delayP)) {
                            self.alpPR = self.delayP;
                        }
                        inputSampleR += (self.aPR[(self.alpPR) as usize]);
                        self.dPR[3] = self.dPR[2];
                        self.dPR[2] = self.dPR[1];
                        self.dPR[1] = inputSampleR;
                        inputSampleR = (((self.dPR[1] + self.dPR[2]) + self.dPR[3]) / 3_f64);
                        allpasstemp = (self.alpQR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleR -= (self.aQR[(allpasstemp) as usize] * constallpass);
                        self.aQR[(self.alpQR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpQR = self.alpQR.wrapping_sub(1);
                        if ((self.alpQR < 0) || (self.alpQR > self.delayQ)) {
                            self.alpQR = self.delayQ;
                        }
                        inputSampleR += (self.aQR[(self.alpQR) as usize]);
                        self.dQR[3] = self.dQR[2];
                        self.dQR[2] = self.dQR[1];
                        self.dQR[1] = inputSampleR;
                        inputSampleR = (((self.dQR[1] + self.dQR[2]) + self.dQR[3]) / 3_f64);
                        allpasstemp = (self.alpRR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleR -= (self.aRR[(allpasstemp) as usize] * constallpass);
                        self.aRR[(self.alpRR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpRR = self.alpRR.wrapping_sub(1);
                        if ((self.alpRR < 0) || (self.alpRR > self.delayR)) {
                            self.alpRR = self.delayR;
                        }
                        inputSampleR += (self.aRR[(self.alpRR) as usize]);
                        self.dRR[3] = self.dRR[2];
                        self.dRR[2] = self.dRR[1];
                        self.dRR[1] = inputSampleR;
                        inputSampleR = (((self.dRR[1] + self.dRR[2]) + self.dRR[3]) / 3_f64);
                        allpasstemp = (self.alpSR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleR -= (self.aSR[(allpasstemp) as usize] * constallpass);
                        self.aSR[(self.alpSR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpSR = self.alpSR.wrapping_sub(1);
                        if ((self.alpSR < 0) || (self.alpSR > self.delayS)) {
                            self.alpSR = self.delayS;
                        }
                        inputSampleR += (self.aSR[(self.alpSR) as usize]);
                        self.dSR[3] = self.dSR[2];
                        self.dSR[2] = self.dSR[1];
                        self.dSR[1] = inputSampleR;
                        inputSampleR = (((self.dSR[1] + self.dSR[2]) + self.dSR[3]) / 3_f64);
                        allpasstemp = (self.alpTR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleR -= (self.aTR[(allpasstemp) as usize] * constallpass);
                        self.aTR[(self.alpTR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpTR = self.alpTR.wrapping_sub(1);
                        if ((self.alpTR < 0) || (self.alpTR > self.delayT)) {
                            self.alpTR = self.delayT;
                        }
                        inputSampleR += (self.aTR[(self.alpTR) as usize]);
                        self.dTR[3] = self.dTR[2];
                        self.dTR[2] = self.dTR[1];
                        self.dTR[1] = inputSampleR;
                        inputSampleR = (((self.dTR[1] + self.dTR[2]) + self.dTR[3]) / 3_f64);
                        allpasstemp = (self.alpUR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleR -= (self.aUR[(allpasstemp) as usize] * constallpass);
                        self.aUR[(self.alpUR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpUR = self.alpUR.wrapping_sub(1);
                        if ((self.alpUR < 0) || (self.alpUR > self.delayU)) {
                            self.alpUR = self.delayU;
                        }
                        inputSampleR += (self.aUR[(self.alpUR) as usize]);
                        self.dUR[3] = self.dUR[2];
                        self.dUR[2] = self.dUR[1];
                        self.dUR[1] = inputSampleR;
                        inputSampleR = (((self.dUR[1] + self.dUR[2]) + self.dUR[3]) / 3_f64);
                        allpasstemp = (self.alpVR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleR -= (self.aVR[(allpasstemp) as usize] * constallpass);
                        self.aVR[(self.alpVR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpVR = self.alpVR.wrapping_sub(1);
                        if ((self.alpVR < 0) || (self.alpVR > self.delayV)) {
                            self.alpVR = self.delayV;
                        }
                        inputSampleR += (self.aVR[(self.alpVR) as usize]);
                        self.dVR[3] = self.dVR[2];
                        self.dVR[2] = self.dVR[1];
                        self.dVR[1] = inputSampleR;
                        inputSampleR = (((self.dVR[1] + self.dVR[2]) + self.dVR[3]) / 3_f64);
                        allpasstemp = (self.alpWR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleR -= (self.aWR[(allpasstemp) as usize] * constallpass);
                        self.aWR[(self.alpWR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpWR = self.alpWR.wrapping_sub(1);
                        if ((self.alpWR < 0) || (self.alpWR > self.delayW)) {
                            self.alpWR = self.delayW;
                        }
                        inputSampleR += (self.aWR[(self.alpWR) as usize]);
                        self.dWR[3] = self.dWR[2];
                        self.dWR[2] = self.dWR[1];
                        self.dWR[1] = inputSampleR;
                        inputSampleR = (((self.dWR[1] + self.dWR[2]) + self.dWR[3]) / 3_f64);
                        allpasstemp = (self.alpXR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleR -= (self.aXR[(allpasstemp) as usize] * constallpass);
                        self.aXR[(self.alpXR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpXR = self.alpXR.wrapping_sub(1);
                        if ((self.alpXR < 0) || (self.alpXR > self.delayX)) {
                            self.alpXR = self.delayX;
                        }
                        inputSampleR += (self.aXR[(self.alpXR) as usize]);
                        self.dXR[3] = self.dXR[2];
                        self.dXR[2] = self.dXR[1];
                        self.dXR[1] = inputSampleR;
                        inputSampleR = (((self.dXR[1] + self.dXR[2]) + self.dXR[3]) / 3_f64);
                        allpasstemp = (self.alpYR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleR -= (self.aYR[(allpasstemp) as usize] * constallpass);
                        self.aYR[(self.alpYR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpYR = self.alpYR.wrapping_sub(1);
                        if ((self.alpYR < 0) || (self.alpYR > self.delayY)) {
                            self.alpYR = self.delayY;
                        }
                        inputSampleR += (self.aYR[(self.alpYR) as usize]);
                        self.dYR[3] = self.dYR[2];
                        self.dYR[2] = self.dYR[1];
                        self.dYR[1] = inputSampleR;
                        inputSampleR = (((self.dYR[1] + self.dYR[2]) + self.dYR[3]) / 3_f64);
                        allpasstemp = (self.alpZR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleR -= (self.aZR[(allpasstemp) as usize] * constallpass);
                        self.aZR[(self.alpZR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.alpZR = self.alpZR.wrapping_sub(1);
                        if ((self.alpZR < 0) || (self.alpZR > self.delayZ)) {
                            self.alpZR = self.delayZ;
                        }
                        inputSampleR += (self.aZR[(self.alpZR) as usize]);
                        self.dZR[3] = self.dZR[2];
                        self.dZR[2] = self.dZR[1];
                        self.dZR[1] = inputSampleR;
                        inputSampleR = (((self.dZR[1] + self.dZR[2]) + self.dZR[3]) / 3_f64);
                        allpasstemp = (self.outAR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayA)) {
                            allpasstemp = self.delayA;
                        }
                        inputSampleR -= (self.oAR[(allpasstemp) as usize] * constallpass);
                        self.oAR[(self.outAR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outAR = self.outAR.wrapping_sub(1);
                        if ((self.outAR < 0) || (self.outAR > self.delayA)) {
                            self.outAR = self.delayA;
                        }
                        inputSampleR += (self.oAR[(self.outAR) as usize]);
                        self.dAR[6] = self.dAR[5];
                        self.dAR[5] = self.dAR[4];
                        self.dAR[4] = inputSampleR;
                        inputSampleR = (((self.dCR[1] + self.dAR[5]) + self.dAR[6]) / 3_f64);
                        allpasstemp = (self.outBR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayB)) {
                            allpasstemp = self.delayB;
                        }
                        inputSampleR -= (self.oBR[(allpasstemp) as usize] * constallpass);
                        self.oBR[(self.outBR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outBR = self.outBR.wrapping_sub(1);
                        if ((self.outBR < 0) || (self.outBR > self.delayB)) {
                            self.outBR = self.delayB;
                        }
                        inputSampleR += (self.oBR[(self.outBR) as usize]);
                        self.dBR[6] = self.dBR[5];
                        self.dBR[5] = self.dBR[4];
                        self.dBR[4] = inputSampleR;
                        inputSampleR = (((self.dBR[4] + self.dBR[5]) + self.dBR[6]) / 3_f64);
                        allpasstemp = (self.outCR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayC)) {
                            allpasstemp = self.delayC;
                        }
                        inputSampleR -= (self.oCR[(allpasstemp) as usize] * constallpass);
                        self.oCR[(self.outCR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outCR = self.outCR.wrapping_sub(1);
                        if ((self.outCR < 0) || (self.outCR > self.delayC)) {
                            self.outCR = self.delayC;
                        }
                        inputSampleR += (self.oCR[(self.outCR) as usize]);
                        self.dCR[6] = self.dCR[5];
                        self.dCR[5] = self.dCR[4];
                        self.dCR[4] = inputSampleR;
                        inputSampleR = (((self.dCR[4] + self.dCR[5]) + self.dCR[6]) / 3_f64);
                        allpasstemp = (self.outDR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayD)) {
                            allpasstemp = self.delayD;
                        }
                        inputSampleR -= (self.oDR[(allpasstemp) as usize] * constallpass);
                        self.oDR[(self.outDR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outDR = self.outDR.wrapping_sub(1);
                        if ((self.outDR < 0) || (self.outDR > self.delayD)) {
                            self.outDR = self.delayD;
                        }
                        inputSampleR += (self.oDR[(self.outDR) as usize]);
                        self.dDR[6] = self.dDR[5];
                        self.dDR[5] = self.dDR[4];
                        self.dDR[4] = inputSampleR;
                        inputSampleR = (((self.dDR[4] + self.dDR[5]) + self.dDR[6]) / 3_f64);
                        allpasstemp = (self.outER).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayE)) {
                            allpasstemp = self.delayE;
                        }
                        inputSampleR -= (self.oER[(allpasstemp) as usize] * constallpass);
                        self.oER[(self.outER) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outER = self.outER.wrapping_sub(1);
                        if ((self.outER < 0) || (self.outER > self.delayE)) {
                            self.outER = self.delayE;
                        }
                        inputSampleR += (self.oER[(self.outER) as usize]);
                        self.dER[6] = self.dER[5];
                        self.dER[5] = self.dER[4];
                        self.dER[4] = inputSampleR;
                        inputSampleR = (((self.dER[4] + self.dER[5]) + self.dER[6]) / 3_f64);
                        allpasstemp = (self.outFR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayF)) {
                            allpasstemp = self.delayF;
                        }
                        inputSampleR -= (self.oFR[(allpasstemp) as usize] * constallpass);
                        self.oFR[(self.outFR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outFR = self.outFR.wrapping_sub(1);
                        if ((self.outFR < 0) || (self.outFR > self.delayF)) {
                            self.outFR = self.delayF;
                        }
                        inputSampleR += (self.oFR[(self.outFR) as usize]);
                        self.dFR[6] = self.dFR[5];
                        self.dFR[5] = self.dFR[4];
                        self.dFR[4] = inputSampleR;
                        inputSampleR = (((self.dFR[4] + self.dFR[5]) + self.dFR[6]) / 3_f64);
                        allpasstemp = (self.outGR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayG)) {
                            allpasstemp = self.delayG;
                        }
                        inputSampleR -= (self.oGR[(allpasstemp) as usize] * constallpass);
                        self.oGR[(self.outGR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outGR = self.outGR.wrapping_sub(1);
                        if ((self.outGR < 0) || (self.outGR > self.delayG)) {
                            self.outGR = self.delayG;
                        }
                        inputSampleR += (self.oGR[(self.outGR) as usize]);
                        self.dGR[6] = self.dGR[5];
                        self.dGR[5] = self.dGR[4];
                        self.dGR[4] = inputSampleR;
                        inputSampleR = (((self.dGR[4] + self.dGR[5]) + self.dGR[6]) / 3_f64);
                        allpasstemp = (self.outHR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayH)) {
                            allpasstemp = self.delayH;
                        }
                        inputSampleR -= (self.oHR[(allpasstemp) as usize] * constallpass);
                        self.oHR[(self.outHR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outHR = self.outHR.wrapping_sub(1);
                        if ((self.outHR < 0) || (self.outHR > self.delayH)) {
                            self.outHR = self.delayH;
                        }
                        inputSampleR += (self.oHR[(self.outHR) as usize]);
                        self.dHR[6] = self.dHR[5];
                        self.dHR[5] = self.dHR[4];
                        self.dHR[4] = inputSampleR;
                        inputSampleR = (((self.dHR[4] + self.dHR[5]) + self.dHR[6]) / 3_f64);
                        allpasstemp = (self.outIR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayI)) {
                            allpasstemp = self.delayI;
                        }
                        inputSampleR -= (self.oIR[(allpasstemp) as usize] * constallpass);
                        self.oIR[(self.outIR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outIR = self.outIR.wrapping_sub(1);
                        if ((self.outIR < 0) || (self.outIR > self.delayI)) {
                            self.outIR = self.delayI;
                        }
                        inputSampleR += (self.oIR[(self.outIR) as usize]);
                        self.dIR[6] = self.dIR[5];
                        self.dIR[5] = self.dIR[4];
                        self.dIR[4] = inputSampleR;
                        inputSampleR = (((self.dIR[4] + self.dIR[5]) + self.dIR[6]) / 3_f64);
                        allpasstemp = (self.outJR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayJ)) {
                            allpasstemp = self.delayJ;
                        }
                        inputSampleR -= (self.oJR[(allpasstemp) as usize] * constallpass);
                        self.oJR[(self.outJR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outJR = self.outJR.wrapping_sub(1);
                        if ((self.outJR < 0) || (self.outJR > self.delayJ)) {
                            self.outJR = self.delayJ;
                        }
                        inputSampleR += (self.oJR[(self.outJR) as usize]);
                        self.dJR[6] = self.dJR[5];
                        self.dJR[5] = self.dJR[4];
                        self.dJR[4] = inputSampleR;
                        inputSampleR = (((self.dJR[4] + self.dJR[5]) + self.dJR[6]) / 3_f64);
                        allpasstemp = (self.outKR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayK)) {
                            allpasstemp = self.delayK;
                        }
                        inputSampleR -= (self.oKR[(allpasstemp) as usize] * constallpass);
                        self.oKR[(self.outKR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outKR = self.outKR.wrapping_sub(1);
                        if ((self.outKR < 0) || (self.outKR > self.delayK)) {
                            self.outKR = self.delayK;
                        }
                        inputSampleR += (self.oKR[(self.outKR) as usize]);
                        self.dKR[6] = self.dKR[5];
                        self.dKR[5] = self.dKR[4];
                        self.dKR[4] = inputSampleR;
                        inputSampleR = (((self.dKR[4] + self.dKR[5]) + self.dKR[6]) / 3_f64);
                        allpasstemp = (self.outLR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayL)) {
                            allpasstemp = self.delayL;
                        }
                        inputSampleR -= (self.oLR[(allpasstemp) as usize] * constallpass);
                        self.oLR[(self.outLR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outLR = self.outLR.wrapping_sub(1);
                        if ((self.outLR < 0) || (self.outLR > self.delayL)) {
                            self.outLR = self.delayL;
                        }
                        inputSampleR += (self.oLR[(self.outLR) as usize]);
                        self.dLR[6] = self.dLR[5];
                        self.dLR[5] = self.dLR[4];
                        self.dLR[4] = inputSampleR;
                        inputSampleR = (((self.dLR[4] + self.dLR[5]) + self.dLR[6]) / 3_f64);
                        allpasstemp = (self.outMR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayM)) {
                            allpasstemp = self.delayM;
                        }
                        inputSampleR -= (self.oMR[(allpasstemp) as usize] * constallpass);
                        self.oMR[(self.outMR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outMR = self.outMR.wrapping_sub(1);
                        if ((self.outMR < 0) || (self.outMR > self.delayM)) {
                            self.outMR = self.delayM;
                        }
                        inputSampleR += (self.oMR[(self.outMR) as usize]);
                        self.dMR[6] = self.dMR[5];
                        self.dMR[5] = self.dMR[4];
                        self.dMR[4] = inputSampleR;
                        inputSampleR = (((self.dMR[4] + self.dMR[5]) + self.dMR[6]) / 3_f64);
                        allpasstemp = (self.outNR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayN)) {
                            allpasstemp = self.delayN;
                        }
                        inputSampleR -= (self.oNR[(allpasstemp) as usize] * constallpass);
                        self.oNR[(self.outNR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outNR = self.outNR.wrapping_sub(1);
                        if ((self.outNR < 0) || (self.outNR > self.delayN)) {
                            self.outNR = self.delayN;
                        }
                        inputSampleR += (self.oNR[(self.outNR) as usize]);
                        self.dNR[6] = self.dNR[5];
                        self.dNR[5] = self.dNR[4];
                        self.dNR[4] = inputSampleR;
                        inputSampleR = (((self.dNR[4] + self.dNR[5]) + self.dNR[6]) / 3_f64);
                        allpasstemp = (self.outOR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayO)) {
                            allpasstemp = self.delayO;
                        }
                        inputSampleR -= (self.oOR[(allpasstemp) as usize] * constallpass);
                        self.oOR[(self.outOR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outOR = self.outOR.wrapping_sub(1);
                        if ((self.outOR < 0) || (self.outOR > self.delayO)) {
                            self.outOR = self.delayO;
                        }
                        inputSampleR += (self.oOR[(self.outOR) as usize]);
                        self.dOR[6] = self.dOR[5];
                        self.dOR[5] = self.dOR[4];
                        self.dOR[4] = inputSampleR;
                        inputSampleR = (((self.dOR[4] + self.dOR[5]) + self.dOR[6]) / 3_f64);
                        allpasstemp = (self.outPR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayP)) {
                            allpasstemp = self.delayP;
                        }
                        inputSampleR -= (self.oPR[(allpasstemp) as usize] * constallpass);
                        self.oPR[(self.outPR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outPR = self.outPR.wrapping_sub(1);
                        if ((self.outPR < 0) || (self.outPR > self.delayP)) {
                            self.outPR = self.delayP;
                        }
                        inputSampleR += (self.oPR[(self.outPR) as usize]);
                        self.dPR[6] = self.dPR[5];
                        self.dPR[5] = self.dPR[4];
                        self.dPR[4] = inputSampleR;
                        inputSampleR = (((self.dPR[4] + self.dPR[5]) + self.dPR[6]) / 3_f64);
                        allpasstemp = (self.outQR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayQ)) {
                            allpasstemp = self.delayQ;
                        }
                        inputSampleR -= (self.oQR[(allpasstemp) as usize] * constallpass);
                        self.oQR[(self.outQR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outQR = self.outQR.wrapping_sub(1);
                        if ((self.outQR < 0) || (self.outQR > self.delayQ)) {
                            self.outQR = self.delayQ;
                        }
                        inputSampleR += (self.oQR[(self.outQR) as usize]);
                        self.dQR[6] = self.dQR[5];
                        self.dQR[5] = self.dQR[4];
                        self.dQR[4] = inputSampleR;
                        inputSampleR = (((self.dQR[4] + self.dQR[5]) + self.dQR[6]) / 3_f64);
                        allpasstemp = (self.outRR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayR)) {
                            allpasstemp = self.delayR;
                        }
                        inputSampleR -= (self.oRR[(allpasstemp) as usize] * constallpass);
                        self.oRR[(self.outRR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outRR = self.outRR.wrapping_sub(1);
                        if ((self.outRR < 0) || (self.outRR > self.delayR)) {
                            self.outRR = self.delayR;
                        }
                        inputSampleR += (self.oRR[(self.outRR) as usize]);
                        self.dRR[6] = self.dRR[5];
                        self.dRR[5] = self.dRR[4];
                        self.dRR[4] = inputSampleR;
                        inputSampleR = (((self.dRR[4] + self.dRR[5]) + self.dRR[6]) / 3_f64);
                        allpasstemp = (self.outSR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayS)) {
                            allpasstemp = self.delayS;
                        }
                        inputSampleR -= (self.oSR[(allpasstemp) as usize] * constallpass);
                        self.oSR[(self.outSR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outSR = self.outSR.wrapping_sub(1);
                        if ((self.outSR < 0) || (self.outSR > self.delayS)) {
                            self.outSR = self.delayS;
                        }
                        inputSampleR += (self.oSR[(self.outSR) as usize]);
                        self.dSR[6] = self.dSR[5];
                        self.dSR[5] = self.dSR[4];
                        self.dSR[4] = inputSampleR;
                        inputSampleR = (((self.dSR[4] + self.dSR[5]) + self.dSR[6]) / 3_f64);
                        allpasstemp = (self.outTR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayT)) {
                            allpasstemp = self.delayT;
                        }
                        inputSampleR -= (self.oTR[(allpasstemp) as usize] * constallpass);
                        self.oTR[(self.outTR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outTR = self.outTR.wrapping_sub(1);
                        if ((self.outTR < 0) || (self.outTR > self.delayT)) {
                            self.outTR = self.delayT;
                        }
                        inputSampleR += (self.oTR[(self.outTR) as usize]);
                        self.dTR[6] = self.dTR[5];
                        self.dTR[5] = self.dTR[4];
                        self.dTR[4] = inputSampleR;
                        inputSampleR = (((self.dTR[4] + self.dTR[5]) + self.dTR[6]) / 3_f64);
                        allpasstemp = (self.outUR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayU)) {
                            allpasstemp = self.delayU;
                        }
                        inputSampleR -= (self.oUR[(allpasstemp) as usize] * constallpass);
                        self.oUR[(self.outUR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outUR = self.outUR.wrapping_sub(1);
                        if ((self.outUR < 0) || (self.outUR > self.delayU)) {
                            self.outUR = self.delayU;
                        }
                        inputSampleR += (self.oUR[(self.outUR) as usize]);
                        self.dUR[6] = self.dUR[5];
                        self.dUR[5] = self.dUR[4];
                        self.dUR[4] = inputSampleR;
                        inputSampleR = (((self.dUR[4] + self.dUR[5]) + self.dUR[6]) / 3_f64);
                        allpasstemp = (self.outVR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayV)) {
                            allpasstemp = self.delayV;
                        }
                        inputSampleR -= (self.oVR[(allpasstemp) as usize] * constallpass);
                        self.oVR[(self.outVR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outVR = self.outVR.wrapping_sub(1);
                        if ((self.outVR < 0) || (self.outVR > self.delayV)) {
                            self.outVR = self.delayV;
                        }
                        inputSampleR += (self.oVR[(self.outVR) as usize]);
                        self.dVR[6] = self.dVR[5];
                        self.dVR[5] = self.dVR[4];
                        self.dVR[4] = inputSampleR;
                        inputSampleR = (((self.dVR[4] + self.dVR[5]) + self.dVR[6]) / 3_f64);
                        allpasstemp = (self.outWR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayW)) {
                            allpasstemp = self.delayW;
                        }
                        inputSampleR -= (self.oWR[(allpasstemp) as usize] * constallpass);
                        self.oWR[(self.outWR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outWR = self.outWR.wrapping_sub(1);
                        if ((self.outWR < 0) || (self.outWR > self.delayW)) {
                            self.outWR = self.delayW;
                        }
                        inputSampleR += (self.oWR[(self.outWR) as usize]);
                        self.dWR[6] = self.dWR[5];
                        self.dWR[5] = self.dWR[4];
                        self.dWR[4] = inputSampleR;
                        inputSampleR = (((self.dWR[4] + self.dWR[5]) + self.dWR[6]) / 3_f64);
                        allpasstemp = (self.outXR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayX)) {
                            allpasstemp = self.delayX;
                        }
                        inputSampleR -= (self.oXR[(allpasstemp) as usize] * constallpass);
                        self.oXR[(self.outXR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outXR = self.outXR.wrapping_sub(1);
                        if ((self.outXR < 0) || (self.outXR > self.delayX)) {
                            self.outXR = self.delayX;
                        }
                        inputSampleR += (self.oXR[(self.outXR) as usize]);
                        self.dXR[6] = self.dXR[5];
                        self.dXR[5] = self.dXR[4];
                        self.dXR[4] = inputSampleR;
                        inputSampleR = (((self.dXR[4] + self.dXR[5]) + self.dXR[6]) / 3_f64);
                        allpasstemp = (self.outYR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayY)) {
                            allpasstemp = self.delayY;
                        }
                        inputSampleR -= (self.oYR[(allpasstemp) as usize] * constallpass);
                        self.oYR[(self.outYR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outYR = self.outYR.wrapping_sub(1);
                        if ((self.outYR < 0) || (self.outYR > self.delayY)) {
                            self.outYR = self.delayY;
                        }
                        inputSampleR += (self.oYR[(self.outYR) as usize]);
                        self.dYR[6] = self.dYR[5];
                        self.dYR[5] = self.dYR[4];
                        self.dYR[4] = inputSampleR;
                        inputSampleR = (((self.dYR[4] + self.dYR[5]) + self.dYR[6]) / 3_f64);
                        allpasstemp = (self.outZR).wrapping_sub(1);
                        if ((allpasstemp < 0) || (allpasstemp > self.delayZ)) {
                            allpasstemp = self.delayZ;
                        }
                        inputSampleR -= (self.oZR[(allpasstemp) as usize] * constallpass);
                        self.oZR[(self.outZR) as usize] = inputSampleR;
                        inputSampleR *= constallpass;
                        self.outZR = self.outZR.wrapping_sub(1);
                        if ((self.outZR < 0) || (self.outZR > self.delayZ)) {
                            self.outZR = self.delayZ;
                        }
                        inputSampleR += (self.oZR[(self.outZR) as usize]);
                        self.dZR[6] = self.dZR[5];
                        self.dZR[5] = self.dZR[4];
                        self.dZR[4] = inputSampleR;
                        inputSampleR = ((self.dZR[4] + self.dZR[5]) + self.dZR[6]);
                        break 'sw4;
                    }
                    _ => {}
                }
            }
            bridgerectifier = fabs(inputSampleL);
            bridgerectifier = (1_f64 - cos(bridgerectifier));
            if (inputSampleL > ((0) as f64)) {
                inputSampleL -= bridgerectifier;
            } else {
                inputSampleL += bridgerectifier;
            }
            inputSampleL /= gain;
            bridgerectifier = fabs(inputSampleR);
            bridgerectifier = (1_f64 - cos(bridgerectifier));
            if (inputSampleR > ((0) as f64)) {
                inputSampleR -= bridgerectifier;
            } else {
                inputSampleR += bridgerectifier;
            }
            inputSampleR /= gain;
            wetness = wetnesstarget;
            wetness *= self.peakL;
            drySampleL *= (1_f64 - wetness);
            inputSampleL *= wetness;
            inputSampleL += drySampleL;
            wetness = wetnesstarget;
            wetness *= self.peakR;
            drySampleR *= (1_f64 - wetness);
            inputSampleR *= wetness;
            inputSampleR += drySampleR;
            outputs0[out1] = ((inputSampleL) as f32);
            outputs1[out2] = ((inputSampleR) as f32);
            in1 += 1;
            in2 += 1;
            out1 += 1;
            out2 += 1;
        }
    }
}
