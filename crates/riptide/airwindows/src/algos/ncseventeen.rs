// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows NCSeventeen: port of `libs/airwindows/src/{NCSeventeen.h, NCSeventeen.cpp, NCSeventeenProc.cpp}` as shipped in Surge XT.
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

pub struct NCSeventeen {
    pub base: AwBase,
    lastSampleL: f64,
    iirSampleAL: f64,
    iirSampleBL: f64,
    basslevL: f64,
    treblevL: f64,
    cheblevL: f64,
    lastSampleR: f64,
    iirSampleAR: f64,
    iirSampleBR: f64,
    basslevR: f64,
    treblevR: f64,
    cheblevR: f64,
    flip: bool,
    fpNShapeL: f64,
    fpNShapeR: f64,
    A: f32,
    B: f32,
}

impl NCSeventeen {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(NCSeventeen {
            base: AwBase::new(2),
            lastSampleL: 0.0,
            iirSampleAL: 0.0,
            iirSampleBL: 0.0,
            basslevL: 0.0,
            treblevL: 0.0,
            cheblevL: 0.0,
            lastSampleR: 0.0,
            iirSampleAR: 0.0,
            iirSampleBR: 0.0,
            basslevR: 0.0,
            treblevR: 0.0,
            cheblevR: 0.0,
            flip: false,
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            A: 0.0,
            B: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((0_f64) as f32);
        self.B = ((1_f64) as f32);
        self.lastSampleL = 0_f64;
        self.iirSampleAL = 0_f64;
        self.iirSampleBL = 0_f64;
        self.basslevL = 0_f64;
        self.treblevL = 0_f64;
        self.cheblevL = 0_f64;
        self.lastSampleR = 0_f64;
        self.iirSampleAR = 0_f64;
        self.iirSampleBR = 0_f64;
        self.basslevR = 0_f64;
        self.treblevR = 0_f64;
        self.cheblevR = 0_f64;
        self.flip = false;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for NCSeventeen {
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
                    vst_strncpy(text, "Louder");
                    break 'sw1;
                }
                1 => {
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
        'sw1: {
            let __sw = index;
            match __sw {
                0 => {
                    self.base.float2string(
                        ((((if isExternal { extVal } else { self.A }) as f64) * 24_f64) as f32),
                        text,
                    );
                    break 'sw1;
                }
                1 => {
                    self.base
                        .db2string((if isExternal { extVal } else { self.B }), text);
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
        if (index == 0) {
            (*f) = ((v / 24_f64) as f32);
        } else {
            (*f) = string2db(str, ((v) as f32));
        }
        return true;
    }

    fn get_parameter_label(&mut self, mut index: i32, text: &mut String) {
        vst_strncpy(text, "dB");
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
        let mut inP2: f64 = 0.0;
        let mut chebyshev: f64 = 0.0;
        let mut overallscale: f64 = 1_f64;
        overallscale /= 44100_f64;
        overallscale *= self.base.sr;
        let mut IIRscaleback: f64 = 4.7160000000000002E-4_f64;
        let mut bassScaleback: f64 = 2.364E-4_f64;
        let mut trebleScaleback: f64 = 5.4839999999999999E-4_f64;
        let mut addBassBuss: f64 = 2.43E-4_f64;
        let mut addTrebBuss: f64 = 4.0700000000000003E-4_f64;
        let mut addShortBuss: f64 = 3.2600000000000001E-4_f64;
        IIRscaleback /= overallscale;
        bassScaleback /= overallscale;
        trebleScaleback /= overallscale;
        addBassBuss /= overallscale;
        addTrebBuss /= overallscale;
        addShortBuss /= overallscale;
        let mut limitingBass: f64 = 0.39000000000000001_f64;
        let mut limitingTreb: f64 = 0.59999999999999998_f64;
        let mut limiting: f64 = 0.35999999999999999_f64;
        let mut maxfeedBass: f64 = 0.97199999999999997_f64;
        let mut maxfeedTreb: f64 = 0.97199999999999997_f64;
        let mut maxfeed: f64 = 0.97499999999999997_f64;
        let mut bridgerectifier: f64 = 0.0;
        let mut inputSampleL: f64 = 0.0;
        let mut lowSampleL: f64 = 0_f64;
        let mut highSampleL: f64 = 0.0;
        let mut distSampleL: f64 = 0.0;
        let mut minusSampleL: f64 = 0.0;
        let mut plusSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut lowSampleR: f64 = 0_f64;
        let mut highSampleR: f64 = 0.0;
        let mut distSampleR: f64 = 0.0;
        let mut minusSampleR: f64 = 0.0;
        let mut plusSampleR: f64 = 0.0;
        let mut gain: f64 = pow(10_f64, ((((self.A) as f64) * 24_f64) / ((20) as f64)));
        let mut outlevel: f64 = ((self.B) as f64);
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            inputSampleL *= gain;
            inputSampleR *= gain;
            if self.flip {
                self.iirSampleAL = ((self.iirSampleAL * 0.90000000000000002_f64)
                    + (inputSampleL * 0.10000000000000001_f64));
                lowSampleL = self.iirSampleAL;
                self.iirSampleAR = ((self.iirSampleAR * 0.90000000000000002_f64)
                    + (inputSampleR * 0.10000000000000001_f64));
                lowSampleR = self.iirSampleAR;
            } else {
                self.iirSampleBL = ((self.iirSampleBL * 0.90000000000000002_f64)
                    + (inputSampleL * 0.10000000000000001_f64));
                lowSampleL = self.iirSampleBL;
                self.iirSampleBR = ((self.iirSampleBR * 0.90000000000000002_f64)
                    + (inputSampleR * 0.10000000000000001_f64));
                lowSampleR = self.iirSampleBR;
            }
            highSampleL = (inputSampleL - lowSampleL);
            highSampleR = (inputSampleR - lowSampleR);
            self.flip = (!self.flip);
            inP2 = (lowSampleL * lowSampleL);
            if (inP2 > 1_f64) {
                inP2 = 1_f64;
            }
            if (inP2 < (-1_f64)) {
                inP2 = (-1_f64);
            }
            chebyshev = (((2) as f64) * inP2);
            chebyshev *= self.basslevL;
            if (self.basslevL > ((0) as f64)) {
                self.basslevL -= bassScaleback;
            }
            if (self.basslevL < ((0) as f64)) {
                self.basslevL += bassScaleback;
            }
            bridgerectifier = fabs(lowSampleL);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (lowSampleL > 0_f64) {
                distSampleL = bridgerectifier;
            } else {
                distSampleL = (-bridgerectifier);
            }
            minusSampleL = (lowSampleL - distSampleL);
            plusSampleL = (lowSampleL + distSampleL);
            if (minusSampleL > maxfeedBass) {
                minusSampleL = maxfeedBass;
            }
            if (plusSampleL > maxfeedBass) {
                plusSampleL = maxfeedBass;
            }
            if (plusSampleL < (-maxfeedBass)) {
                plusSampleL = (-maxfeedBass);
            }
            if (minusSampleL < (-maxfeedBass)) {
                minusSampleL = (-maxfeedBass);
            }
            if (lowSampleL > distSampleL) {
                self.basslevL += (minusSampleL * addBassBuss);
            }
            if (lowSampleL < (-distSampleL)) {
                self.basslevL -= (plusSampleL * addBassBuss);
            }
            if (self.basslevL > 1_f64) {
                self.basslevL = 1_f64;
            }
            if (self.basslevL < (-1_f64)) {
                self.basslevL = (-1_f64);
            }
            bridgerectifier = fabs(lowSampleL);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (lowSampleL > 0_f64) {
                lowSampleL = bridgerectifier;
            } else {
                lowSampleL = (-bridgerectifier);
            }
            lowSampleL /= (1_f64 + fabs((self.basslevL * limitingBass)));
            lowSampleL += chebyshev;
            inP2 = (lowSampleR * lowSampleR);
            if (inP2 > 1_f64) {
                inP2 = 1_f64;
            }
            if (inP2 < (-1_f64)) {
                inP2 = (-1_f64);
            }
            chebyshev = (((2) as f64) * inP2);
            chebyshev *= self.basslevR;
            if (self.basslevR > ((0) as f64)) {
                self.basslevR -= bassScaleback;
            }
            if (self.basslevR < ((0) as f64)) {
                self.basslevR += bassScaleback;
            }
            bridgerectifier = fabs(lowSampleR);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (lowSampleR > 0_f64) {
                distSampleR = bridgerectifier;
            } else {
                distSampleR = (-bridgerectifier);
            }
            minusSampleR = (lowSampleR - distSampleR);
            plusSampleR = (lowSampleR + distSampleR);
            if (minusSampleR > maxfeedBass) {
                minusSampleR = maxfeedBass;
            }
            if (plusSampleR > maxfeedBass) {
                plusSampleR = maxfeedBass;
            }
            if (plusSampleR < (-maxfeedBass)) {
                plusSampleR = (-maxfeedBass);
            }
            if (minusSampleR < (-maxfeedBass)) {
                minusSampleR = (-maxfeedBass);
            }
            if (lowSampleR > distSampleR) {
                self.basslevR += (minusSampleR * addBassBuss);
            }
            if (lowSampleR < (-distSampleR)) {
                self.basslevR -= (plusSampleR * addBassBuss);
            }
            if (self.basslevR > 1_f64) {
                self.basslevR = 1_f64;
            }
            if (self.basslevR < (-1_f64)) {
                self.basslevR = (-1_f64);
            }
            bridgerectifier = fabs(lowSampleR);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (lowSampleR > 0_f64) {
                lowSampleR = bridgerectifier;
            } else {
                lowSampleR = (-bridgerectifier);
            }
            lowSampleR /= (1_f64 + fabs((self.basslevR * limitingBass)));
            lowSampleR += chebyshev;
            inP2 = (highSampleL * highSampleL);
            if (inP2 > 1_f64) {
                inP2 = 1_f64;
            }
            if (inP2 < (-1_f64)) {
                inP2 = (-1_f64);
            }
            chebyshev = (((2) as f64) * inP2);
            chebyshev *= self.treblevL;
            if (self.treblevL > ((0) as f64)) {
                self.treblevL -= trebleScaleback;
            }
            if (self.treblevL < ((0) as f64)) {
                self.treblevL += trebleScaleback;
            }
            bridgerectifier = fabs(highSampleL);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (highSampleL > 0_f64) {
                distSampleL = bridgerectifier;
            } else {
                distSampleL = (-bridgerectifier);
            }
            minusSampleL = (highSampleL - distSampleL);
            plusSampleL = (highSampleL + distSampleL);
            if (minusSampleL > maxfeedTreb) {
                minusSampleL = maxfeedTreb;
            }
            if (plusSampleL > maxfeedTreb) {
                plusSampleL = maxfeedTreb;
            }
            if (plusSampleL < (-maxfeedTreb)) {
                plusSampleL = (-maxfeedTreb);
            }
            if (minusSampleL < (-maxfeedTreb)) {
                minusSampleL = (-maxfeedTreb);
            }
            if (highSampleL > distSampleL) {
                self.treblevL += (minusSampleL * addTrebBuss);
            }
            if (highSampleL < (-distSampleL)) {
                self.treblevL -= (plusSampleL * addTrebBuss);
            }
            if (self.treblevL > 1_f64) {
                self.treblevL = 1_f64;
            }
            if (self.treblevL < (-1_f64)) {
                self.treblevL = (-1_f64);
            }
            bridgerectifier = fabs(highSampleL);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (highSampleL > 0_f64) {
                highSampleL = bridgerectifier;
            } else {
                highSampleL = (-bridgerectifier);
            }
            highSampleL /= (1_f64 + fabs((self.treblevL * limitingTreb)));
            highSampleL += chebyshev;
            inP2 = (highSampleR * highSampleR);
            if (inP2 > 1_f64) {
                inP2 = 1_f64;
            }
            if (inP2 < (-1_f64)) {
                inP2 = (-1_f64);
            }
            chebyshev = (((2) as f64) * inP2);
            chebyshev *= self.treblevR;
            if (self.treblevR > ((0) as f64)) {
                self.treblevR -= trebleScaleback;
            }
            if (self.treblevR < ((0) as f64)) {
                self.treblevR += trebleScaleback;
            }
            bridgerectifier = fabs(highSampleR);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (highSampleR > 0_f64) {
                distSampleR = bridgerectifier;
            } else {
                distSampleR = (-bridgerectifier);
            }
            minusSampleR = (highSampleR - distSampleR);
            plusSampleR = (highSampleR + distSampleR);
            if (minusSampleR > maxfeedTreb) {
                minusSampleR = maxfeedTreb;
            }
            if (plusSampleR > maxfeedTreb) {
                plusSampleR = maxfeedTreb;
            }
            if (plusSampleR < (-maxfeedTreb)) {
                plusSampleR = (-maxfeedTreb);
            }
            if (minusSampleR < (-maxfeedTreb)) {
                minusSampleR = (-maxfeedTreb);
            }
            if (highSampleR > distSampleR) {
                self.treblevR += (minusSampleR * addTrebBuss);
            }
            if (highSampleR < (-distSampleR)) {
                self.treblevR -= (plusSampleR * addTrebBuss);
            }
            if (self.treblevR > 1_f64) {
                self.treblevR = 1_f64;
            }
            if (self.treblevR < (-1_f64)) {
                self.treblevR = (-1_f64);
            }
            bridgerectifier = fabs(highSampleR);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (highSampleR > 0_f64) {
                highSampleR = bridgerectifier;
            } else {
                highSampleR = (-bridgerectifier);
            }
            highSampleR /= (1_f64 + fabs((self.treblevR * limitingTreb)));
            highSampleR += chebyshev;
            inputSampleL = (lowSampleL + highSampleL);
            inputSampleR = (lowSampleR + highSampleR);
            inP2 = (inputSampleL * inputSampleL);
            if (inP2 > 1_f64) {
                inP2 = 1_f64;
            }
            if (inP2 < (-1_f64)) {
                inP2 = (-1_f64);
            }
            chebyshev = (((2) as f64) * inP2);
            chebyshev *= self.cheblevL;
            if (self.cheblevL > ((0) as f64)) {
                self.cheblevL -= (IIRscaleback);
            }
            if (self.cheblevL < ((0) as f64)) {
                self.cheblevL += (IIRscaleback);
            }
            bridgerectifier = fabs(inputSampleL);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleL > 0_f64) {
                distSampleL = bridgerectifier;
            } else {
                distSampleL = (-bridgerectifier);
            }
            minusSampleL = (inputSampleL - distSampleL);
            plusSampleL = (inputSampleL + distSampleL);
            if (minusSampleL > maxfeed) {
                minusSampleL = maxfeed;
            }
            if (plusSampleL > maxfeed) {
                plusSampleL = maxfeed;
            }
            if (plusSampleL < (-maxfeed)) {
                plusSampleL = (-maxfeed);
            }
            if (minusSampleL < (-maxfeed)) {
                minusSampleL = (-maxfeed);
            }
            if (inputSampleL > distSampleL) {
                self.cheblevL += (minusSampleL * addShortBuss);
            }
            if (inputSampleL < (-distSampleL)) {
                self.cheblevL -= (plusSampleL * addShortBuss);
            }
            if (self.cheblevL > 1_f64) {
                self.cheblevL = 1_f64;
            }
            if (self.cheblevL < (-1_f64)) {
                self.cheblevL = (-1_f64);
            }
            bridgerectifier = fabs(inputSampleL);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleL > 0_f64) {
                inputSampleL = bridgerectifier;
            } else {
                inputSampleL = (-bridgerectifier);
            }
            inputSampleL /= (1_f64 + fabs((self.cheblevL * limiting)));
            inputSampleL += chebyshev;
            inP2 = (inputSampleR * inputSampleR);
            if (inP2 > 1_f64) {
                inP2 = 1_f64;
            }
            if (inP2 < (-1_f64)) {
                inP2 = (-1_f64);
            }
            chebyshev = (((2) as f64) * inP2);
            chebyshev *= self.cheblevR;
            if (self.cheblevR > ((0) as f64)) {
                self.cheblevR -= IIRscaleback;
            }
            if (self.cheblevR < ((0) as f64)) {
                self.cheblevR += IIRscaleback;
            }
            bridgerectifier = fabs(inputSampleR);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleR > 0_f64) {
                distSampleR = bridgerectifier;
            } else {
                distSampleR = (-bridgerectifier);
            }
            minusSampleR = (inputSampleR - distSampleR);
            plusSampleR = (inputSampleR + distSampleR);
            if (minusSampleR > maxfeed) {
                minusSampleR = maxfeed;
            }
            if (plusSampleR > maxfeed) {
                plusSampleR = maxfeed;
            }
            if (plusSampleR < (-maxfeed)) {
                plusSampleR = (-maxfeed);
            }
            if (minusSampleR < (-maxfeed)) {
                minusSampleR = (-maxfeed);
            }
            if (inputSampleR > distSampleR) {
                self.cheblevR += (minusSampleR * addShortBuss);
            }
            if (inputSampleR < (-distSampleR)) {
                self.cheblevR -= (plusSampleR * addShortBuss);
            }
            if (self.cheblevR > 1_f64) {
                self.cheblevR = 1_f64;
            }
            if (self.cheblevR < (-1_f64)) {
                self.cheblevR = (-1_f64);
            }
            bridgerectifier = fabs(inputSampleR);
            if (bridgerectifier > 1.5707963300000001_f64) {
                bridgerectifier = 1.5707963300000001_f64;
            }
            bridgerectifier = sin(bridgerectifier);
            if (inputSampleR > 0_f64) {
                inputSampleR = bridgerectifier;
            } else {
                inputSampleR = (-bridgerectifier);
            }
            inputSampleR /= (1_f64 + fabs((self.cheblevR * limiting)));
            inputSampleR += chebyshev;
            if (outlevel < 1_f64) {
                inputSampleL *= outlevel;
                inputSampleR *= outlevel;
            }
            if (inputSampleL > 0.94999999999999996_f64) {
                inputSampleL = 0.94999999999999996_f64;
            }
            if (inputSampleL < (-0.94999999999999996_f64)) {
                inputSampleL = (-0.94999999999999996_f64);
            }
            if (inputSampleR > 0.94999999999999996_f64) {
                inputSampleR = 0.94999999999999996_f64;
            }
            if (inputSampleR < (-0.94999999999999996_f64)) {
                inputSampleR = (-0.94999999999999996_f64);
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
