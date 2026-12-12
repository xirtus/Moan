// SPDX-License-Identifier: GPL-3.0-or-later
//! Airwindows StarChild: port of `libs/airwindows/src/{StarChild.h, StarChild.cpp, StarChildProc.cpp}` as shipped in Surge XT.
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

pub struct StarChild {
    pub base: AwBase,
    fpNShapeL: f64,
    fpNShapeR: f64,
    d: Vec<f64>,
    dCount: i32,
    p: [i32; 171],
    t: [i32; 171],
    outL: [f64; 171],
    outR: [f64; 171],
    pitchCounter: i32,
    increment: i32,
    dutyCycle: i32,
    wearL: [f64; 11],
    wearR: [f64; 11],
    factor: [f64; 11],
    wearLPrev: f64,
    wearRPrev: f64,
    A: f32,
    B: f32,
    C: f32,
}

impl StarChild {
    pub fn new() -> Box<Self> {
        let mut s = Box::new(StarChild {
            base: AwBase::new(3),
            fpNShapeL: 0.0,
            fpNShapeR: 0.0,
            d: vec![0.0; 45102],
            dCount: 0,
            p: [0; 171],
            t: [0; 171],
            outL: [0.0; 171],
            outR: [0.0; 171],
            pitchCounter: 0,
            increment: 0,
            dutyCycle: 0,
            wearL: [0.0; 11],
            wearR: [0.0; 11],
            factor: [0.0; 11],
            wearLPrev: 0.0,
            wearRPrev: 0.0,
            A: 0.0,
            B: 0.0,
            C: 0.0,
        });
        s.construct(0);
        s
    }

    fn construct(&mut self, mut audioMaster: i32) {
        self.A = ((1_f64) as f32);
        self.B = ((0.69999999999999996_f64) as f32);
        self.C = ((0.20000000000000001_f64) as f32);
        let mut count: i32 = 0;
        {
            count = 0;
            while (count < 44101) {
                self.d[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        {
            count = 0;
            while (count < 11) {
                self.wearL[(count) as usize] = 0_f64;
                self.wearR[(count) as usize] = 0_f64;
                self.factor[(count) as usize] = 0_f64;
                count = count.wrapping_add(1);
            }
        }
        self.wearLPrev = 0_f64;
        self.wearRPrev = 0_f64;
        self.p[0] = 1;
        self.p[1] = 11;
        self.p[2] = 13;
        self.p[3] = 17;
        self.p[4] = 19;
        self.p[5] = 23;
        self.p[6] = 29;
        self.p[7] = 31;
        self.p[8] = 37;
        self.p[9] = 41;
        self.p[10] = 43;
        self.p[11] = 47;
        self.p[12] = 53;
        self.p[13] = 59;
        self.p[14] = 61;
        self.p[15] = 67;
        self.p[16] = 71;
        self.p[17] = 73;
        self.p[18] = 79;
        self.p[19] = 83;
        self.p[20] = 89;
        self.p[21] = 97;
        self.p[22] = 101;
        self.p[23] = 103;
        self.p[24] = 107;
        self.p[25] = 109;
        self.p[26] = 113;
        self.p[27] = 127;
        self.p[28] = 131;
        self.p[29] = 137;
        self.p[30] = 139;
        self.p[31] = 149;
        self.p[32] = 151;
        self.p[33] = 157;
        self.p[34] = 163;
        self.p[35] = 167;
        self.p[36] = 173;
        self.p[37] = 179;
        self.p[38] = 181;
        self.p[39] = 191;
        self.p[40] = 193;
        self.p[41] = 197;
        self.p[42] = 199;
        self.p[43] = 211;
        self.p[44] = 223;
        self.p[45] = 227;
        self.p[46] = 229;
        self.p[47] = 233;
        self.p[48] = 239;
        self.p[49] = 241;
        self.p[50] = 251;
        self.p[51] = 257;
        self.p[52] = 263;
        self.p[53] = 269;
        self.p[54] = 271;
        self.p[55] = 277;
        self.p[56] = 281;
        self.p[57] = 283;
        self.p[58] = 293;
        self.p[59] = 307;
        self.p[60] = 311;
        self.p[61] = 313;
        self.p[62] = 317;
        self.p[63] = 331;
        self.p[64] = 337;
        self.p[65] = 347;
        self.p[66] = 349;
        self.p[67] = 353;
        self.p[68] = 359;
        self.p[69] = 367;
        self.p[70] = 373;
        self.p[71] = 379;
        self.p[72] = 383;
        self.p[73] = 389;
        self.p[74] = 397;
        self.p[75] = 401;
        self.p[76] = 409;
        self.p[77] = 419;
        self.p[78] = 421;
        self.p[79] = 431;
        self.p[80] = 433;
        self.p[81] = 439;
        self.p[82] = 443;
        self.p[83] = 449;
        self.p[84] = 457;
        self.p[85] = 461;
        self.p[86] = 463;
        self.p[87] = 467;
        self.p[88] = 479;
        self.p[89] = 487;
        self.p[90] = 491;
        self.p[91] = 499;
        self.p[92] = 503;
        self.p[93] = 509;
        self.p[94] = 521;
        self.p[95] = 523;
        self.p[96] = 541;
        self.p[97] = 547;
        self.p[98] = 557;
        self.p[99] = 563;
        self.p[100] = 569;
        self.p[101] = 571;
        self.p[102] = 577;
        self.p[103] = 587;
        self.p[104] = 593;
        self.p[105] = 599;
        self.p[106] = 601;
        self.p[107] = 607;
        self.p[108] = 613;
        self.p[109] = 617;
        self.p[110] = 619;
        self.p[111] = 631;
        self.p[112] = 641;
        self.p[113] = 643;
        self.p[114] = 647;
        self.p[115] = 653;
        self.p[116] = 659;
        self.p[117] = 661;
        self.p[118] = 673;
        self.p[119] = 677;
        self.p[120] = 683;
        self.p[121] = 691;
        self.p[122] = 701;
        self.p[123] = 709;
        self.p[124] = 719;
        self.p[125] = 727;
        self.p[126] = 733;
        self.p[127] = 739;
        self.p[128] = 743;
        self.p[129] = 751;
        self.p[130] = 757;
        self.p[131] = 761;
        self.p[132] = 769;
        self.p[133] = 773;
        self.p[134] = 787;
        self.p[135] = 797;
        self.p[136] = 809;
        self.p[137] = 811;
        self.p[138] = 821;
        self.p[139] = 823;
        self.p[140] = 827;
        self.p[141] = 829;
        self.p[142] = 839;
        self.p[143] = 853;
        self.p[144] = 857;
        self.p[145] = 859;
        self.p[146] = 863;
        self.p[147] = 877;
        self.p[148] = 881;
        self.p[149] = 883;
        self.p[150] = 887;
        self.p[151] = 907;
        self.p[152] = 911;
        self.p[153] = 919;
        self.p[154] = 929;
        self.p[155] = 937;
        self.p[156] = 941;
        self.p[157] = 947;
        self.p[158] = 953;
        self.p[159] = 967;
        self.p[160] = 971;
        self.p[161] = 977;
        self.p[162] = 983;
        self.p[163] = 991;
        self.p[164] = 997;
        self.p[165] = 998;
        self.p[166] = 999;
        let mut assign: i32 = 0;
        {
            count = 0;
            while (count < 165) {
                self.t[(count) as usize] = self.p[(count) as usize];
                assign = (self.p[(count) as usize] % 10);
                'sw1: {
                    let __sw = assign;
                    match __sw {
                        1 => {
                            self.outL[(count) as usize] = 0_f64;
                            self.outR[(count) as usize] = ((self.p[(count) as usize]) as f64);
                            break 'sw1;
                        }
                        3 => {
                            self.outL[(count) as usize] =
                                (((self.p[(count) as usize]) as f64) * 0.25_f64);
                            self.outR[(count) as usize] =
                                (((self.p[(count) as usize]) as f64) * 0.75_f64);
                            break 'sw1;
                        }
                        7 => {
                            self.outL[(count) as usize] =
                                (((self.p[(count) as usize]) as f64) * 0.75_f64);
                            self.outR[(count) as usize] =
                                (((self.p[(count) as usize]) as f64) * 0.25_f64);
                            break 'sw1;
                        }
                        9 => {
                            self.outL[(count) as usize] = ((self.p[(count) as usize]) as f64);
                            self.outR[(count) as usize] = 0_f64;
                            break 'sw1;
                        }
                        _ => {}
                    }
                }
                count = count.wrapping_add(1);
            }
        }
        self.pitchCounter = 2;
        self.increment = 1;
        self.dutyCycle = 1;
        self.fpNShapeL = 0_f64;
        self.fpNShapeR = 0_f64;
    }
}

impl AirWin for StarChild {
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
                    vst_strncpy(text, "Sustain");
                    break 'sw1;
                }
                1 => {
                    vst_strncpy(text, "Grain");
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
        let mut drySampleL: f64 = 0.0;
        let mut drySampleR: f64 = 0.0;
        let mut inputSampleL: f64 = 0.0;
        let mut inputSampleR: f64 = 0.0;
        let mut bufferL: i32 = 0;
        let mut bufferR: i32 = 0;
        let mut rangeDirect: i32 =
            (((pow(((self.B) as f64), ((2) as f64)) * 156_f64) + 7_f64) as i32);
        let mut scaleDirect: f32 = (((pow(((self.A) as f64), ((2) as f64))
            * (3280_f64 / ((rangeDirect) as f64)))
            + 2_f64) as f32);
        let mut outputPad: f32 =
            (((((4_i32).wrapping_mul(rangeDirect)) as f64) * sqrt(((rangeDirect) as f64))) as f32);
        let mut overallscale: f32 = ((((1_f64 - ((self.B) as f64)) * 9_f64) + 1_f64) as f32);
        let mut gain: f32 = overallscale;
        if (((gain) as f64) > 1_f64) {
            self.factor[0] = 1_f64;
            gain = ((((gain) as f64) - 1_f64) as f32);
        } else {
            self.factor[0] = ((gain) as f64);
            gain = ((0_f64) as f32);
        }
        if (((gain) as f64) > 1_f64) {
            self.factor[1] = 1_f64;
            gain = ((((gain) as f64) - 1_f64) as f32);
        } else {
            self.factor[1] = ((gain) as f64);
            gain = ((0_f64) as f32);
        }
        if (((gain) as f64) > 1_f64) {
            self.factor[2] = 1_f64;
            gain = ((((gain) as f64) - 1_f64) as f32);
        } else {
            self.factor[2] = ((gain) as f64);
            gain = ((0_f64) as f32);
        }
        if (((gain) as f64) > 1_f64) {
            self.factor[3] = 1_f64;
            gain = ((((gain) as f64) - 1_f64) as f32);
        } else {
            self.factor[3] = ((gain) as f64);
            gain = ((0_f64) as f32);
        }
        if (((gain) as f64) > 1_f64) {
            self.factor[4] = 1_f64;
            gain = ((((gain) as f64) - 1_f64) as f32);
        } else {
            self.factor[4] = ((gain) as f64);
            gain = ((0_f64) as f32);
        }
        if (((gain) as f64) > 1_f64) {
            self.factor[5] = 1_f64;
            gain = ((((gain) as f64) - 1_f64) as f32);
        } else {
            self.factor[5] = ((gain) as f64);
            gain = ((0_f64) as f32);
        }
        if (((gain) as f64) > 1_f64) {
            self.factor[6] = 1_f64;
            gain = ((((gain) as f64) - 1_f64) as f32);
        } else {
            self.factor[6] = ((gain) as f64);
            gain = ((0_f64) as f32);
        }
        if (((gain) as f64) > 1_f64) {
            self.factor[7] = 1_f64;
            gain = ((((gain) as f64) - 1_f64) as f32);
        } else {
            self.factor[7] = ((gain) as f64);
            gain = ((0_f64) as f32);
        }
        if (((gain) as f64) > 1_f64) {
            self.factor[8] = 1_f64;
            gain = ((((gain) as f64) - 1_f64) as f32);
        } else {
            self.factor[8] = ((gain) as f64);
            gain = ((0_f64) as f32);
        }
        if (((gain) as f64) > 1_f64) {
            self.factor[9] = 1_f64;
            gain = ((((gain) as f64) - 1_f64) as f32);
        } else {
            self.factor[9] = ((gain) as f64);
            gain = ((0_f64) as f32);
        }
        if (((overallscale) as f64) < 1_f64) {
            overallscale = ((1_f64) as f32);
        }
        self.factor[0] /= ((overallscale) as f64);
        self.factor[1] /= ((overallscale) as f64);
        self.factor[2] /= ((overallscale) as f64);
        self.factor[3] /= ((overallscale) as f64);
        self.factor[4] /= ((overallscale) as f64);
        self.factor[5] /= ((overallscale) as f64);
        self.factor[6] /= ((overallscale) as f64);
        self.factor[7] /= ((overallscale) as f64);
        self.factor[8] /= ((overallscale) as f64);
        self.factor[9] /= ((overallscale) as f64);
        let mut accumulatorSample: f32 = 0.0;
        let mut correction: f32 = 0.0;
        let mut wetness: f32 = self.C;
        let mut dryness: f32 = ((1_f64 - ((wetness) as f64)) as f32);
        let mut count: i32 = 0;
        {
            count = 1;
            while (count < 165) {
                self.t[(count) as usize] =
                    ((((self.p[(count) as usize]) as f32) * scaleDirect) as i32);
                count = count.wrapping_add(1);
            }
        }
        while ({
            sampleFrames = sampleFrames.wrapping_sub(1);
            sampleFrames
        } >= 0)
        {
            inputSampleL = ((inputs0[in1]) as f64);
            inputSampleR = ((inputs1[in2]) as f64);
            drySampleL = inputSampleL;
            drySampleR = inputSampleR;
            if ((self.dCount < 0) || (self.dCount > 22050)) {
                self.dCount = 22050;
            }
            self.d[((self.dCount).wrapping_add(22050)) as usize] = {
                let __t = (inputSampleL + inputSampleR);
                self.d[(self.dCount) as usize] = __t;
                __t
            };
            self.dCount = self.dCount.wrapping_sub(1);
            self.dutyCycle = (self.dutyCycle).wrapping_add(1);
            if (((self.dutyCycle) as f32) > scaleDirect) {
                self.dutyCycle = 1;
                self.t[(self.pitchCounter) as usize] =
                    (self.t[(self.pitchCounter) as usize]).wrapping_add(self.increment);
                self.pitchCounter = (self.pitchCounter).wrapping_add(1);
                if (self.pitchCounter > rangeDirect) {
                    if (self.increment == 1) {
                        self.pitchCounter = 1;
                        if (((self.t[1]) as f32)
                            > ((((11) as f32) * scaleDirect) + ((1000) as f32)))
                        {
                            self.increment = (-1);
                        }
                    } else {
                        self.pitchCounter = 1;
                        if (((self.t[1]) as f32) < (((11) as f32) * scaleDirect)) {
                            self.increment = 1;
                            {
                                count = 1;
                                while (count < 165) {
                                    self.t[(count) as usize] =
                                        ((((self.p[(count) as usize]) as f32) * scaleDirect)
                                            as i32);
                                    count = count.wrapping_add(1);
                                }
                            }
                        }
                    }
                }
            }
            bufferL = 0;
            bufferR = 0;
            'sw1: {
                let __sw = rangeDirect;
                let mut __ft = false;
                let __any = matches!(
                    __sw,
                    164 | 163
                        | 162
                        | 161
                        | 160
                        | 159
                        | 158
                        | 157
                        | 156
                        | 155
                        | 154
                        | 153
                        | 152
                        | 151
                        | 150
                        | 149
                        | 148
                        | 147
                        | 146
                        | 145
                        | 144
                        | 143
                        | 142
                        | 141
                        | 140
                        | 139
                        | 138
                        | 137
                        | 136
                        | 135
                        | 134
                        | 133
                        | 132
                        | 131
                        | 130
                        | 129
                        | 128
                        | 127
                        | 126
                        | 125
                        | 124
                        | 123
                        | 122
                        | 121
                        | 120
                        | 119
                        | 118
                        | 117
                        | 116
                        | 115
                        | 114
                        | 113
                        | 112
                        | 111
                        | 110
                        | 109
                        | 108
                        | 107
                        | 106
                        | 105
                        | 104
                        | 103
                        | 102
                        | 101
                        | 100
                        | 99
                        | 98
                        | 97
                        | 96
                        | 95
                        | 94
                        | 93
                        | 92
                        | 91
                        | 90
                        | 89
                        | 88
                        | 87
                        | 86
                        | 85
                        | 84
                        | 83
                        | 82
                        | 81
                        | 80
                        | 79
                        | 78
                        | 77
                        | 76
                        | 75
                        | 74
                        | 73
                        | 72
                        | 71
                        | 70
                        | 69
                        | 68
                        | 67
                        | 66
                        | 65
                        | 64
                        | 63
                        | 62
                        | 61
                        | 60
                        | 59
                        | 58
                        | 57
                        | 56
                        | 55
                        | 54
                        | 53
                        | 52
                        | 51
                        | 50
                        | 49
                        | 48
                        | 47
                        | 46
                        | 45
                        | 44
                        | 43
                        | 42
                        | 41
                        | 40
                        | 39
                        | 38
                        | 37
                        | 36
                        | 35
                        | 34
                        | 33
                        | 32
                        | 31
                        | 30
                        | 29
                        | 28
                        | 27
                        | 26
                        | 25
                        | 24
                        | 23
                        | 22
                        | 21
                        | 20
                        | 19
                        | 18
                        | 17
                        | 16
                        | 15
                        | 14
                        | 13
                        | 12
                        | 11
                        | 10
                        | 9
                        | 8
                        | 7
                        | 6
                        | 5
                        | 4
                        | 3
                        | 2
                        | 1
                );
                if __ft || matches!(__sw, 164) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[164])) as usize]
                            * self.outL[164]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[164])) as usize]
                            * self.outR[164]) as i32),
                    );
                }
                if __ft || matches!(__sw, 163) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[163])) as usize]
                            * self.outL[163]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[163])) as usize]
                            * self.outR[163]) as i32),
                    );
                }
                if __ft || matches!(__sw, 162) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[162])) as usize]
                            * self.outL[162]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[162])) as usize]
                            * self.outR[162]) as i32),
                    );
                }
                if __ft || matches!(__sw, 161) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[161])) as usize]
                            * self.outL[161]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[161])) as usize]
                            * self.outR[161]) as i32),
                    );
                }
                if __ft || matches!(__sw, 160) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[160])) as usize]
                            * self.outL[160]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[160])) as usize]
                            * self.outR[160]) as i32),
                    );
                }
                if __ft || matches!(__sw, 159) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[159])) as usize]
                            * self.outL[159]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[159])) as usize]
                            * self.outR[159]) as i32),
                    );
                }
                if __ft || matches!(__sw, 158) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[158])) as usize]
                            * self.outL[158]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[158])) as usize]
                            * self.outR[158]) as i32),
                    );
                }
                if __ft || matches!(__sw, 157) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[157])) as usize]
                            * self.outL[157]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[157])) as usize]
                            * self.outR[157]) as i32),
                    );
                }
                if __ft || matches!(__sw, 156) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[156])) as usize]
                            * self.outL[156]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[156])) as usize]
                            * self.outR[156]) as i32),
                    );
                }
                if __ft || matches!(__sw, 155) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[155])) as usize]
                            * self.outL[155]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[155])) as usize]
                            * self.outR[155]) as i32),
                    );
                }
                if __ft || matches!(__sw, 154) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[154])) as usize]
                            * self.outL[154]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[154])) as usize]
                            * self.outR[154]) as i32),
                    );
                }
                if __ft || matches!(__sw, 153) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[153])) as usize]
                            * self.outL[153]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[153])) as usize]
                            * self.outR[153]) as i32),
                    );
                }
                if __ft || matches!(__sw, 152) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[152])) as usize]
                            * self.outL[152]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[152])) as usize]
                            * self.outR[152]) as i32),
                    );
                }
                if __ft || matches!(__sw, 151) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[151])) as usize]
                            * self.outL[151]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[151])) as usize]
                            * self.outR[151]) as i32),
                    );
                }
                if __ft || matches!(__sw, 150) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[150])) as usize]
                            * self.outL[150]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[150])) as usize]
                            * self.outR[150]) as i32),
                    );
                }
                if __ft || matches!(__sw, 149) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[149])) as usize]
                            * self.outL[149]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[149])) as usize]
                            * self.outR[149]) as i32),
                    );
                }
                if __ft || matches!(__sw, 148) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[148])) as usize]
                            * self.outL[148]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[148])) as usize]
                            * self.outR[148]) as i32),
                    );
                }
                if __ft || matches!(__sw, 147) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[147])) as usize]
                            * self.outL[147]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[147])) as usize]
                            * self.outR[147]) as i32),
                    );
                }
                if __ft || matches!(__sw, 146) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[146])) as usize]
                            * self.outL[146]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[146])) as usize]
                            * self.outR[146]) as i32),
                    );
                }
                if __ft || matches!(__sw, 145) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[145])) as usize]
                            * self.outL[145]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[145])) as usize]
                            * self.outR[145]) as i32),
                    );
                }
                if __ft || matches!(__sw, 144) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[144])) as usize]
                            * self.outL[144]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[144])) as usize]
                            * self.outR[144]) as i32),
                    );
                }
                if __ft || matches!(__sw, 143) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[143])) as usize]
                            * self.outL[143]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[143])) as usize]
                            * self.outR[143]) as i32),
                    );
                }
                if __ft || matches!(__sw, 142) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[142])) as usize]
                            * self.outL[142]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[142])) as usize]
                            * self.outR[142]) as i32),
                    );
                }
                if __ft || matches!(__sw, 141) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[141])) as usize]
                            * self.outL[141]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[141])) as usize]
                            * self.outR[141]) as i32),
                    );
                }
                if __ft || matches!(__sw, 140) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[140])) as usize]
                            * self.outL[140]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[140])) as usize]
                            * self.outR[140]) as i32),
                    );
                }
                if __ft || matches!(__sw, 139) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[139])) as usize]
                            * self.outL[139]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[139])) as usize]
                            * self.outR[139]) as i32),
                    );
                }
                if __ft || matches!(__sw, 138) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[138])) as usize]
                            * self.outL[138]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[138])) as usize]
                            * self.outR[138]) as i32),
                    );
                }
                if __ft || matches!(__sw, 137) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[137])) as usize]
                            * self.outL[137]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[137])) as usize]
                            * self.outR[137]) as i32),
                    );
                }
                if __ft || matches!(__sw, 136) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[136])) as usize]
                            * self.outL[136]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[136])) as usize]
                            * self.outR[136]) as i32),
                    );
                }
                if __ft || matches!(__sw, 135) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[135])) as usize]
                            * self.outL[135]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[135])) as usize]
                            * self.outR[135]) as i32),
                    );
                }
                if __ft || matches!(__sw, 134) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[134])) as usize]
                            * self.outL[134]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[134])) as usize]
                            * self.outR[134]) as i32),
                    );
                }
                if __ft || matches!(__sw, 133) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[133])) as usize]
                            * self.outL[133]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[133])) as usize]
                            * self.outR[133]) as i32),
                    );
                }
                if __ft || matches!(__sw, 132) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[132])) as usize]
                            * self.outL[132]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[132])) as usize]
                            * self.outR[132]) as i32),
                    );
                }
                if __ft || matches!(__sw, 131) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[131])) as usize]
                            * self.outL[131]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[131])) as usize]
                            * self.outR[131]) as i32),
                    );
                }
                if __ft || matches!(__sw, 130) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[130])) as usize]
                            * self.outL[130]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[130])) as usize]
                            * self.outR[130]) as i32),
                    );
                }
                if __ft || matches!(__sw, 129) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[129])) as usize]
                            * self.outL[129]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[129])) as usize]
                            * self.outR[129]) as i32),
                    );
                }
                if __ft || matches!(__sw, 128) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[128])) as usize]
                            * self.outL[128]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[128])) as usize]
                            * self.outR[128]) as i32),
                    );
                }
                if __ft || matches!(__sw, 127) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[127])) as usize]
                            * self.outL[127]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[127])) as usize]
                            * self.outR[127]) as i32),
                    );
                }
                if __ft || matches!(__sw, 126) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[126])) as usize]
                            * self.outL[126]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[126])) as usize]
                            * self.outR[126]) as i32),
                    );
                }
                if __ft || matches!(__sw, 125) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[125])) as usize]
                            * self.outL[125]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[125])) as usize]
                            * self.outR[125]) as i32),
                    );
                }
                if __ft || matches!(__sw, 124) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[124])) as usize]
                            * self.outL[124]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[124])) as usize]
                            * self.outR[124]) as i32),
                    );
                }
                if __ft || matches!(__sw, 123) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[123])) as usize]
                            * self.outL[123]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[123])) as usize]
                            * self.outR[123]) as i32),
                    );
                }
                if __ft || matches!(__sw, 122) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[122])) as usize]
                            * self.outL[122]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[122])) as usize]
                            * self.outR[122]) as i32),
                    );
                }
                if __ft || matches!(__sw, 121) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[121])) as usize]
                            * self.outL[121]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[121])) as usize]
                            * self.outR[121]) as i32),
                    );
                }
                if __ft || matches!(__sw, 120) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[120])) as usize]
                            * self.outL[120]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[120])) as usize]
                            * self.outR[120]) as i32),
                    );
                }
                if __ft || matches!(__sw, 119) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[119])) as usize]
                            * self.outL[119]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[119])) as usize]
                            * self.outR[119]) as i32),
                    );
                }
                if __ft || matches!(__sw, 118) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[118])) as usize]
                            * self.outL[118]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[118])) as usize]
                            * self.outR[118]) as i32),
                    );
                }
                if __ft || matches!(__sw, 117) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[117])) as usize]
                            * self.outL[117]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[117])) as usize]
                            * self.outR[117]) as i32),
                    );
                }
                if __ft || matches!(__sw, 116) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[116])) as usize]
                            * self.outL[116]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[116])) as usize]
                            * self.outR[116]) as i32),
                    );
                }
                if __ft || matches!(__sw, 115) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[115])) as usize]
                            * self.outL[115]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[115])) as usize]
                            * self.outR[115]) as i32),
                    );
                }
                if __ft || matches!(__sw, 114) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[114])) as usize]
                            * self.outL[114]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[114])) as usize]
                            * self.outR[114]) as i32),
                    );
                }
                if __ft || matches!(__sw, 113) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[113])) as usize]
                            * self.outL[113]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[113])) as usize]
                            * self.outR[113]) as i32),
                    );
                }
                if __ft || matches!(__sw, 112) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[112])) as usize]
                            * self.outL[112]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[112])) as usize]
                            * self.outR[112]) as i32),
                    );
                }
                if __ft || matches!(__sw, 111) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[111])) as usize]
                            * self.outL[111]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[111])) as usize]
                            * self.outR[111]) as i32),
                    );
                }
                if __ft || matches!(__sw, 110) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[110])) as usize]
                            * self.outL[110]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[110])) as usize]
                            * self.outR[110]) as i32),
                    );
                }
                if __ft || matches!(__sw, 109) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[109])) as usize]
                            * self.outL[109]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[109])) as usize]
                            * self.outR[109]) as i32),
                    );
                }
                if __ft || matches!(__sw, 108) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[108])) as usize]
                            * self.outL[108]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[108])) as usize]
                            * self.outR[108]) as i32),
                    );
                }
                if __ft || matches!(__sw, 107) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[107])) as usize]
                            * self.outL[107]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[107])) as usize]
                            * self.outR[107]) as i32),
                    );
                }
                if __ft || matches!(__sw, 106) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[106])) as usize]
                            * self.outL[106]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[106])) as usize]
                            * self.outR[106]) as i32),
                    );
                }
                if __ft || matches!(__sw, 105) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[105])) as usize]
                            * self.outL[105]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[105])) as usize]
                            * self.outR[105]) as i32),
                    );
                }
                if __ft || matches!(__sw, 104) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[104])) as usize]
                            * self.outL[104]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[104])) as usize]
                            * self.outR[104]) as i32),
                    );
                }
                if __ft || matches!(__sw, 103) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[103])) as usize]
                            * self.outL[103]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[103])) as usize]
                            * self.outR[103]) as i32),
                    );
                }
                if __ft || matches!(__sw, 102) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[102])) as usize]
                            * self.outL[102]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[102])) as usize]
                            * self.outR[102]) as i32),
                    );
                }
                if __ft || matches!(__sw, 101) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[101])) as usize]
                            * self.outL[101]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[101])) as usize]
                            * self.outR[101]) as i32),
                    );
                }
                if __ft || matches!(__sw, 100) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[100])) as usize]
                            * self.outL[100]) as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[100])) as usize]
                            * self.outR[100]) as i32),
                    );
                }
                if __ft || matches!(__sw, 99) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[99])) as usize] * self.outL[99])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[99])) as usize] * self.outR[99])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 98) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[98])) as usize] * self.outL[98])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[98])) as usize] * self.outR[98])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 97) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[97])) as usize] * self.outL[97])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[97])) as usize] * self.outR[97])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 96) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[96])) as usize] * self.outL[96])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[96])) as usize] * self.outR[96])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 95) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[95])) as usize] * self.outL[95])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[95])) as usize] * self.outR[95])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 94) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[94])) as usize] * self.outL[94])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[94])) as usize] * self.outR[94])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 93) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[93])) as usize] * self.outL[93])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[93])) as usize] * self.outR[93])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 92) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[92])) as usize] * self.outL[92])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[92])) as usize] * self.outR[92])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 91) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[91])) as usize] * self.outL[91])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[91])) as usize] * self.outR[91])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 90) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[90])) as usize] * self.outL[90])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[90])) as usize] * self.outR[90])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 89) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[89])) as usize] * self.outL[89])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[89])) as usize] * self.outR[89])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 88) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[88])) as usize] * self.outL[88])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[88])) as usize] * self.outR[88])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 87) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[87])) as usize] * self.outL[87])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[87])) as usize] * self.outR[87])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 86) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[86])) as usize] * self.outL[86])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[86])) as usize] * self.outR[86])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 85) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[85])) as usize] * self.outL[85])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[85])) as usize] * self.outR[85])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 84) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[84])) as usize] * self.outL[84])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[84])) as usize] * self.outR[84])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 83) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[83])) as usize] * self.outL[83])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[83])) as usize] * self.outR[83])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 82) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[82])) as usize] * self.outL[82])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[82])) as usize] * self.outR[82])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 81) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[81])) as usize] * self.outL[81])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[81])) as usize] * self.outR[81])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 80) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[80])) as usize] * self.outL[80])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[80])) as usize] * self.outR[80])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 79) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[79])) as usize] * self.outL[79])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[79])) as usize] * self.outR[79])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 78) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[78])) as usize] * self.outL[78])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[78])) as usize] * self.outR[78])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 77) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[77])) as usize] * self.outL[77])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[77])) as usize] * self.outR[77])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 76) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[76])) as usize] * self.outL[76])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[76])) as usize] * self.outR[76])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 75) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[75])) as usize] * self.outL[75])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[75])) as usize] * self.outR[75])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 74) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[74])) as usize] * self.outL[74])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[74])) as usize] * self.outR[74])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 73) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[73])) as usize] * self.outL[73])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[73])) as usize] * self.outR[73])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 72) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[72])) as usize] * self.outL[72])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[72])) as usize] * self.outR[72])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 71) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[71])) as usize] * self.outL[71])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[71])) as usize] * self.outR[71])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 70) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[70])) as usize] * self.outL[70])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[70])) as usize] * self.outR[70])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 69) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[69])) as usize] * self.outL[69])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[69])) as usize] * self.outR[69])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 68) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[68])) as usize] * self.outL[68])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[68])) as usize] * self.outR[68])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 67) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[67])) as usize] * self.outL[67])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[67])) as usize] * self.outR[67])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 66) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[66])) as usize] * self.outL[66])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[66])) as usize] * self.outR[66])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 65) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[65])) as usize] * self.outL[65])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[65])) as usize] * self.outR[65])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 64) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[64])) as usize] * self.outL[64])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[64])) as usize] * self.outR[64])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 63) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[63])) as usize] * self.outL[63])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[63])) as usize] * self.outR[63])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 62) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[62])) as usize] * self.outL[62])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[62])) as usize] * self.outR[62])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 61) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[61])) as usize] * self.outL[61])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[61])) as usize] * self.outR[61])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 60) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[60])) as usize] * self.outL[60])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[60])) as usize] * self.outR[60])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 59) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[59])) as usize] * self.outL[59])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[59])) as usize] * self.outR[59])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 58) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[58])) as usize] * self.outL[58])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[58])) as usize] * self.outR[58])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 57) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[57])) as usize] * self.outL[57])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[57])) as usize] * self.outR[57])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 56) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[56])) as usize] * self.outL[56])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[56])) as usize] * self.outR[56])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 55) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[55])) as usize] * self.outL[55])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[55])) as usize] * self.outR[55])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 54) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[54])) as usize] * self.outL[54])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[54])) as usize] * self.outR[54])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 53) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[53])) as usize] * self.outL[53])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[53])) as usize] * self.outR[53])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 52) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[52])) as usize] * self.outL[52])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[52])) as usize] * self.outR[52])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 51) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[51])) as usize] * self.outL[51])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[51])) as usize] * self.outR[51])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 50) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[50])) as usize] * self.outL[50])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[50])) as usize] * self.outR[50])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 49) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[49])) as usize] * self.outL[49])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[49])) as usize] * self.outR[49])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 48) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[48])) as usize] * self.outL[48])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[48])) as usize] * self.outR[48])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 47) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[47])) as usize] * self.outL[47])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[47])) as usize] * self.outR[47])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 46) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[46])) as usize] * self.outL[46])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[46])) as usize] * self.outR[46])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 45) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[45])) as usize] * self.outL[45])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[45])) as usize] * self.outR[45])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 44) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[44])) as usize] * self.outL[44])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[44])) as usize] * self.outR[44])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 43) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[43])) as usize] * self.outL[43])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[43])) as usize] * self.outR[43])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 42) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[42])) as usize] * self.outL[42])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[42])) as usize] * self.outR[42])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 41) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[41])) as usize] * self.outL[41])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[41])) as usize] * self.outR[41])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 40) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[40])) as usize] * self.outL[40])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[40])) as usize] * self.outR[40])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 39) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[39])) as usize] * self.outL[39])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[39])) as usize] * self.outR[39])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 38) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[38])) as usize] * self.outL[38])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[38])) as usize] * self.outR[38])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 37) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[37])) as usize] * self.outL[37])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[37])) as usize] * self.outR[37])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 36) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[36])) as usize] * self.outL[36])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[36])) as usize] * self.outR[36])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 35) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[35])) as usize] * self.outL[35])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[35])) as usize] * self.outR[35])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 34) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[34])) as usize] * self.outL[34])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[34])) as usize] * self.outR[34])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 33) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[33])) as usize] * self.outL[33])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[33])) as usize] * self.outR[33])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 32) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[32])) as usize] * self.outL[32])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[32])) as usize] * self.outR[32])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 31) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[31])) as usize] * self.outL[31])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[31])) as usize] * self.outR[31])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 30) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[30])) as usize] * self.outL[30])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[30])) as usize] * self.outR[30])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 29) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[29])) as usize] * self.outL[29])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[29])) as usize] * self.outR[29])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 28) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[28])) as usize] * self.outL[28])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[28])) as usize] * self.outR[28])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 27) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[27])) as usize] * self.outL[27])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[27])) as usize] * self.outR[27])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 26) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[26])) as usize] * self.outL[26])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[26])) as usize] * self.outR[26])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 25) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[25])) as usize] * self.outL[25])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[25])) as usize] * self.outR[25])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 24) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[24])) as usize] * self.outL[24])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[24])) as usize] * self.outR[24])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 23) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[23])) as usize] * self.outL[23])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[23])) as usize] * self.outR[23])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 22) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[22])) as usize] * self.outL[22])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[22])) as usize] * self.outR[22])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 21) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[21])) as usize] * self.outL[21])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[21])) as usize] * self.outR[21])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 20) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[20])) as usize] * self.outL[20])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[20])) as usize] * self.outR[20])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 19) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[19])) as usize] * self.outL[19])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[19])) as usize] * self.outR[19])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 18) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[18])) as usize] * self.outL[18])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[18])) as usize] * self.outR[18])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 17) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[17])) as usize] * self.outL[17])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[17])) as usize] * self.outR[17])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 16) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[16])) as usize] * self.outL[16])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[16])) as usize] * self.outR[16])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 15) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[15])) as usize] * self.outL[15])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[15])) as usize] * self.outR[15])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 14) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[14])) as usize] * self.outL[14])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[14])) as usize] * self.outR[14])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 13) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[13])) as usize] * self.outL[13])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[13])) as usize] * self.outR[13])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 12) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[12])) as usize] * self.outL[12])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[12])) as usize] * self.outR[12])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 11) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[11])) as usize] * self.outL[11])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[11])) as usize] * self.outR[11])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 10) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[10])) as usize] * self.outL[10])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[10])) as usize] * self.outR[10])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 9) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[9])) as usize] * self.outL[9])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[9])) as usize] * self.outR[9])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 8) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[8])) as usize] * self.outL[8])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[8])) as usize] * self.outR[8])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 7) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[7])) as usize] * self.outL[7])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[7])) as usize] * self.outR[7])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 6) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[6])) as usize] * self.outL[6])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[6])) as usize] * self.outR[6])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 5) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[5])) as usize] * self.outL[5])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[5])) as usize] * self.outR[5])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 4) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[4])) as usize] * self.outL[4])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[4])) as usize] * self.outR[4])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 3) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[3])) as usize] * self.outL[3])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[3])) as usize] * self.outR[3])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 2) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[2])) as usize] * self.outL[2])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[2])) as usize] * self.outR[2])
                            as i32),
                    );
                }
                if __ft || matches!(__sw, 1) {
                    __ft = true;
                    bufferL = (bufferL).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[1])) as usize] * self.outL[1])
                            as i32),
                    );
                    bufferR = (bufferR).wrapping_add(
                        ((self.d[((self.dCount).wrapping_add(self.t[1])) as usize] * self.outR[1])
                            as i32),
                    );
                }
            }
            inputSampleL = ((bufferL) as f64);
            inputSampleR = ((bufferR) as f64);
            self.wearR[9] = self.wearR[8];
            self.wearR[8] = self.wearR[7];
            self.wearR[7] = self.wearR[6];
            self.wearR[6] = self.wearR[5];
            self.wearR[5] = self.wearR[4];
            self.wearR[4] = self.wearR[3];
            self.wearR[3] = self.wearR[2];
            self.wearR[2] = self.wearR[1];
            self.wearR[1] = self.wearR[0];
            self.wearR[0] = (({
                let __t = ((inputSampleR - self.wearRPrev) as f32);
                accumulatorSample = __t;
                __t
            }) as f64);
            accumulatorSample = ((((accumulatorSample) as f64) * self.factor[0]) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearR[1] * self.factor[1])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearR[2] * self.factor[2])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearR[3] * self.factor[3])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearR[4] * self.factor[4])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearR[5] * self.factor[5])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearR[6] * self.factor[6])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearR[7] * self.factor[7])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearR[8] * self.factor[8])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearR[9] * self.factor[9])) as f32);
            correction = (((inputSampleR - self.wearRPrev) + ((accumulatorSample) as f64)) as f32);
            self.wearRPrev = inputSampleR;
            inputSampleR += ((correction) as f64);
            self.wearL[9] = self.wearL[8];
            self.wearL[8] = self.wearL[7];
            self.wearL[7] = self.wearL[6];
            self.wearL[6] = self.wearL[5];
            self.wearL[5] = self.wearL[4];
            self.wearL[4] = self.wearL[3];
            self.wearL[3] = self.wearL[2];
            self.wearL[2] = self.wearL[1];
            self.wearL[1] = self.wearL[0];
            self.wearL[0] = (({
                let __t = ((inputSampleL - self.wearLPrev) as f32);
                accumulatorSample = __t;
                __t
            }) as f64);
            accumulatorSample = ((((accumulatorSample) as f64) * self.factor[0]) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearL[1] * self.factor[1])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearL[2] * self.factor[2])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearL[3] * self.factor[3])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearL[4] * self.factor[4])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearL[5] * self.factor[5])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearL[6] * self.factor[6])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearL[7] * self.factor[7])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearL[8] * self.factor[8])) as f32);
            accumulatorSample =
                ((((accumulatorSample) as f64) + (self.wearL[9] * self.factor[9])) as f32);
            correction = (((inputSampleL - self.wearLPrev) + ((accumulatorSample) as f64)) as f32);
            self.wearLPrev = inputSampleL;
            inputSampleL += ((correction) as f64);
            inputSampleL /= ((outputPad) as f64);
            inputSampleR /= ((outputPad) as f64);
            drySampleL *= ((dryness) as f64);
            drySampleR *= ((dryness) as f64);
            inputSampleL *= ((wetness) as f64);
            inputSampleR *= ((wetness) as f64);
            inputSampleL += drySampleL;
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
