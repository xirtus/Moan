// SPDX-License-Identifier: GPL-3.0-or-later
//! Filter types, subtypes, names and counts: port of sst-filters `FilterConfiguration.h` and
//! `FilterConfigurationLabels.h` (Copyright 2019-2025 the Surge Synth Team, GPL-3.0-or-later;
//! some filters originated in Surge 2018 by Claes Johanson / Vember Audio).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// sst-filters `FilterType`. The discriminants are the values stored in patches.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(non_camel_case_types)]
pub enum FilterType {
    /// Off
    None = 0,
    /// Lowpass - 12 dB
    Lp12,
    /// Lowpass - 24 dB
    Lp24,
    /// Lowpass - Legacy Ladder
    LpMoog,
    /// Highpass - 12 dB
    Hp12,
    /// Highpass - 24 dB
    Hp24,
    /// Bandpass - 12 dB
    Bp12,
    /// Notch - 12 dB
    Notch12,
    /// Effect - Comb +
    CombPos,
    /// Effect - Sample & Hold
    SNH,
    /// Lowpass - Vintage Ladder
    VintageLadder,
    /// Lowpass - OB-Xd 12 dB
    ObxdTwoPoleLp,
    /// Lowpass - OB-Xd 24 dB
    ObxdFourPole,
    /// Lowpass - K35
    K35Lp,
    /// Highpass - K35
    K35Hp,
    /// Lowpass - Diode Ladder
    Diode,
    /// Lowpass - Cutoff Warp
    CutoffWarpLp,
    /// Highpass - Cutoff Warp
    CutoffWarpHp,
    /// Notch - Cutoff Warp
    CutoffWarpN,
    /// Bandpass - Cutoff Warp
    CutoffWarpBp,
    /// Highpass - OB-Xd 12 dB
    ObxdTwoPoleHp,
    /// Notch - OB-Xd 12 dB
    ObxdTwoPoleN,
    /// Bandpass - OB-Xd 12 dB
    ObxdTwoPoleBp,
    /// Bandpass - 24 dB
    Bp24,
    /// Notch - 24 dB
    Notch24,
    /// Effect - Comb -
    CombNeg,
    /// Effect - Allpass
    Apf,
    /// Effect - Cutoff Warp Allpass
    CutoffWarpAp,
    /// Lowpass - Resonance Warp
    ResonanceWarpLp,
    /// Highpass - Resonance Warp
    ResonanceWarpHp,
    /// Notch - Resonance Warp
    ResonanceWarpN,
    /// Bandpass - Resonance Warp
    ResonanceWarpBp,
    /// Effect - Resonance Warp Allpass
    ResonanceWarpAp,
    /// Multi - Tri-pole
    TriPole,
    /// Multi - Cytomic SVF ("Fast SVF")
    CytomicSvf,
    /// Multi - OB-Xd Xpander
    ObxdXpander,
    /// Lowpass - Cascade SVF
    CytomicCascadeLp,
    /// Highpass - Cascade SVF
    CytomicCascadeHp,
    /// Bandpass - Cascade SVF
    CytomicCascadeBp,
    /// Notch - Cascade SVF
    CytomicCascadeN,
    /// Effect - Cascade SVF Peak
    CytomicCascadePk,
    /// Effect - Cascade SVF Allpass
    CytomicCascadeAp,
}

/// `num_filter_types` (every type sst-filters implements).
pub const NUM_FILTER_TYPES: usize = 42;
/// Surge XT `n_surge_filter_types = fut_obxd_xpander + 1`: the types exposed by the synth's
/// filter-type parameter (the cascade SVFs are only reachable from code).
pub const N_SURGE_FILTER_TYPES: usize = FilterType::ObxdXpander as usize + 1;

impl FilterType {
    pub const ALL: [FilterType; NUM_FILTER_TYPES] = {
        use FilterType::*;
        [
            None,
            Lp12,
            Lp24,
            LpMoog,
            Hp12,
            Hp24,
            Bp12,
            Notch12,
            CombPos,
            SNH,
            VintageLadder,
            ObxdTwoPoleLp,
            ObxdFourPole,
            K35Lp,
            K35Hp,
            Diode,
            CutoffWarpLp,
            CutoffWarpHp,
            CutoffWarpN,
            CutoffWarpBp,
            ObxdTwoPoleHp,
            ObxdTwoPoleN,
            ObxdTwoPoleBp,
            Bp24,
            Notch24,
            CombNeg,
            Apf,
            CutoffWarpAp,
            ResonanceWarpLp,
            ResonanceWarpHp,
            ResonanceWarpN,
            ResonanceWarpBp,
            ResonanceWarpAp,
            TriPole,
            CytomicSvf,
            ObxdXpander,
            CytomicCascadeLp,
            CytomicCascadeHp,
            CytomicCascadeBp,
            CytomicCascadeN,
            CytomicCascadePk,
            CytomicCascadeAp,
        ]
    };

    /// From a patch value; out of range gives `None` (off).
    pub fn from_i32(v: i32) -> FilterType {
        if v >= 0 && (v as usize) < NUM_FILTER_TYPES {
            Self::ALL[v as usize]
        } else {
            FilterType::None
        }
    }
    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }
    /// `filter_type_names`.
    pub fn name(self) -> &'static str {
        FILTER_TYPE_NAMES[self as usize]
    }
    /// `filter_menu_names`.
    pub fn menu_name(self) -> &'static str {
        FILTER_MENU_NAMES[self as usize]
    }
    /// `fut_subcount`.
    pub fn subtype_count(self) -> i32 {
        FUT_SUBCOUNT[self as usize]
    }
}

/// `filter_type_names`.
pub const FILTER_TYPE_NAMES: [&str; NUM_FILTER_TYPES] = [
    "Off",
    "LP 12 dB",
    "LP 24 dB",
    "LP Legacy Ladder",
    "HP 12 dB",
    "HP 24 dB",
    "BP 12 dB",
    "N 12 dB",
    "FX Comb +",
    "FX Sample & Hold",
    "LP Vintage Ladder",
    "LP OB-Xd 12 dB",
    "LP OB-Xd 24 dB",
    "LP K35",
    "HP K35",
    "LP Diode Ladder",
    "LP Cutoff Warp",
    "HP Cutoff Warp",
    "N Cutoff Warp",
    "BP Cutoff Warp",
    "HP OB-Xd 12 dB",
    "N OB-Xd 12 dB",
    "BP OB-Xd 12 dB",
    "BP 24 dB",
    "N 24 dB",
    "FX Comb -",
    "FX Allpass",
    "FX Cutoff Warp AP",
    "LP Res Warp",
    "HP Res Warp",
    "N Res Warp",
    "BP Res Warp",
    "FX Res Warp AP",
    "MULTI Tri-pole",
    "MULTI Fast SVF",
    "MULTI Xpander",
    "LP Cascade SVF",
    "HP Cascade SVF",
    "BP Cascade SVF",
    "N Cascade SVF",
    "FX Cascade SVF Peak",
    "FX Cascade SVF AP",
];

/// `filter_menu_names`.
pub const FILTER_MENU_NAMES: [&str; NUM_FILTER_TYPES] = [
    "Off",
    "12 dB",
    "24 dB",
    "Legacy Ladder",
    "12 dB",
    "24 dB",
    "12 dB",
    "12 dB",
    "Comb +",
    "Sample & Hold",
    "Vintage Ladder",
    "OB-Xd 12 dB",
    "OB-Xd 24 dB",
    "K35",
    "K35",
    "Diode Ladder",
    "Cutoff Warp",
    "Cutoff Warp",
    "Cutoff Warp",
    "Cutoff Warp",
    "OB-Xd 12 dB",
    "OB-Xd 12 dB",
    "OB-Xd 12 dB",
    "24 dB",
    "24 dB",
    "Comb -",
    "Allpass",
    "Cutoff Warp Allpass",
    "Resonance Warp",
    "Resonance Warp",
    "Resonance Warp",
    "Resonance Warp",
    "Resonance Warp Allpass",
    "Tri-pole",
    "Fast SVF",
    "Xpander",
    "Cascade SVF",
    "Cascade SVF",
    "Cascade SVF",
    "Cascade SVF",
    "Cascade SVF Peak",
    "Cascade SVF Allpass",
];

pub const FUT_NOTCH_SUBTYPES: [&str; 2] = ["Standard", "Mild"];
pub const FUT_COMB_SUBTYPES: [&str; 2] = ["50% Wet", "100% Wet"];
pub const FUT_DEF_SUBTYPES: [&str; 3] = ["Standard", "Driven", "Clean"];
pub const FUT_BP12_SUBTYPES: [&str; 5] = [
    "Standard",
    "Driven",
    "Clean",
    "Driven (Legacy)",
    "Clean (Legacy)",
];
pub const FUT_LDR_SUBTYPES: [&str; 4] = ["6 dB", "12 dB", "18 dB", "24 dB"];
pub const FUT_VINTAGELADDER_SUBTYPES: [&str; 6] = [
    "Type 1",
    "Type 1 Compensated",
    "Type 2",
    "Type 2 Compensated",
    "Type 3",
    "Type 3 Compensated",
];
pub const FUT_OBXD_2P_SUBTYPES: [&str; 2] = ["Standard", "Pushed"];
pub const FUT_OBXD_4P_SUBTYPES: [&str; 6] =
    ["6 dB", "12 dB", "18 dB", "24 dB", "24 dB (Legacy)", "Morph"];
pub const FUT_K35_SUBTYPES: [&str; 5] = [
    "No Saturation",
    "Mild Saturation",
    "Moderate Saturation",
    "Heavy Saturation",
    "Extreme Saturation",
];
pub const FUT_K35_SATURATIONS: [f32; 5] = [0.0, 1.0, 2.0, 3.0, 4.0];
pub const FUT_NLF_SUBTYPES: [&str; 4] = ["1 Stage", "2 Stages", "3 Stages", "4 Stages"];
pub const FUT_NLF_SATURATORS: [&str; 4] = ["tanh", "Soft Clip", "OJD", "Sine"];
pub const FUT_TRIPOLE_SUBTYPES: [&str; 4] = [
    "Low -> Low -> Low",
    "Low -> High -> Low",
    "High -> Low -> High",
    "High -> High -> High",
];
pub const FUT_TRIPOLE_OUTPUT_STAGE: [&str; 3] = ["First", "Second", "Third"];
pub const FUT_CYTOMIC_SUBTYPES: [&str; 9] = [
    "LP",
    "HP",
    "BP",
    "Notch",
    "Peak",
    "Allpass",
    "Bell",
    "Low Shelf",
    "High Shelf",
];
pub const FUT_OBXD_XPANDER_SUBTYPES: [&str; 15] = [
    "LP1", "LP2", "LP3", "LP4", "HP1", "HP2", "HP3", "BP2", "BP4", "N2", "PH3", "HP2+LP1",
    "HP3+LP1", "N2+LP1", "PH3+LP1",
];
pub const FUT_CYTOMIC_CASCADE_SUBTYPES: [&str; 4] =
    ["Standard", "Driven", "Compensated", "Driven Compensated"];

/// `fut_subcount`: number of user-visible subtypes per type.
pub const FUT_SUBCOUNT: [i32; NUM_FILTER_TYPES] = [
    0,  // fut_none
    3,  // fut_lp12
    3,  // fut_lp24
    4,  // fut_lpmoog
    3,  // fut_hp12
    3,  // fut_hp24
    5,  // fut_bp12
    2,  // fut_notch12
    2,  // fut_comb_pos (excluding morph)
    0,  // fut_SNH
    6,  // fut_vintageladder
    2,  // fut_obxd_2pole
    5,  // fut_obxd_4pole (excluding morph)
    5,  // fut_k35_lp
    5,  // fut_k35_hp
    4,  // fut_diode
    12, // fut_cutoffwarp_lp
    12, // fut_cutoffwarp_hp
    12, // fut_cutoffwarp_n
    12, // fut_cutoffwarp_bp
    2,  // fut_obxd_2pole_hp
    2,  // fut_obxd_2pole_n
    2,  // fut_obxd_2pole_bp
    3,  // fut_bp24
    2,  // fut_notch24
    2,  // fut_comb_neg
    0,  // fut_apf
    12, // fut_cutoffwarp_ap
    8,  // fut_resonancewarp_lp
    8,  // fut_resonancewarp_hp
    8,  // fut_resonancewarp_n
    8,  // fut_resonancewarp_bp
    8,  // fut_resonancewarp_ap
    12, // fut_tripole
    9,  // fut_cytomic
    15, // fut_obxd_xpander
    4,  // fut_cytomic_cascade_lp
    2,  // fut_cytomic_cascade_hp
    2,  // fut_cytomic_cascade_bp
    2,  // fut_cytomic_cascade_n
    2,  // fut_cytomic_cascade_pk
    2,  // fut_cytomic_cascade_ap
];

/// `QFUSubtypeMasks`.
pub const UNMASK_SUBTYPE: i32 = (1 << 8) - 1;
/// `QFUSubtypeMasks::EXTENDED_COMB`: or into a comb subtype to get the long (2048*64) delay line
/// and the -2..2 feedback range (used by the Combulator, not by the synth's filter bank).
pub const EXTENDED_COMB: i32 = 1 << 9;

/// `FilterSubType` values. Several names share a value; they are meaningful per type.
#[allow(non_upper_case_globals)]
pub mod st {
    use super::EXTENDED_COMB;
    pub const Standard: i32 = 0;
    pub const Driven: i32 = 1;
    pub const Clean: i32 = 2;
    pub const Medium: i32 = 3;

    pub const Notch: i32 = 0;
    pub const NotchMild: i32 = 1;

    pub const lpmoog_6dB: i32 = 0;
    pub const lpmoog_12dB: i32 = 1;
    pub const lpmoog_18dB: i32 = 2;
    pub const lpmoog_24dB: i32 = 3;

    pub const diode_6dB: i32 = 0;
    pub const diode_12dB: i32 = 1;
    pub const diode_18dB: i32 = 2;
    pub const diode_24dB: i32 = 3;

    pub const cutoffwarp_tanh1: i32 = 0;
    pub const cutoffwarp_tanh2: i32 = 1;
    pub const cutoffwarp_tanh3: i32 = 2;
    pub const cutoffwarp_tanh4: i32 = 3;
    pub const cutoffwarp_softclip1: i32 = 4;
    pub const cutoffwarp_softclip2: i32 = 5;
    pub const cutoffwarp_softclip3: i32 = 6;
    pub const cutoffwarp_softclip4: i32 = 7;
    pub const cutoffwarp_ojd1: i32 = 8;
    pub const cutoffwarp_ojd2: i32 = 9;
    pub const cutoffwarp_ojd3: i32 = 10;
    pub const cutoffwarp_ojd4: i32 = 11;

    pub const vintage_type1: i32 = 0;
    pub const vintage_type1_compensated: i32 = 1;
    pub const vintage_type2: i32 = 2;
    pub const vintage_type2_compensated: i32 = 3;
    pub const vintage_type3: i32 = 4;
    pub const vintage_type3_compensated: i32 = 5;

    pub const resonancewarp_tanh1: i32 = 0;
    pub const resonancewarp_tanh2: i32 = 1;
    pub const resonancewarp_tanh3: i32 = 2;
    pub const resonancewarp_tanh4: i32 = 3;
    pub const resonancewarp_softclip1: i32 = 4;
    pub const resonancewarp_softclip2: i32 = 5;
    pub const resonancewarp_softclip3: i32 = 6;
    pub const resonancewarp_softclip4: i32 = 7;

    pub const tripole_LLL1: i32 = 0;
    pub const tripole_LHL1: i32 = 1;
    pub const tripole_HLH1: i32 = 2;
    pub const tripole_HHH1: i32 = 3;
    pub const tripole_LLL2: i32 = 4;
    pub const tripole_LHL2: i32 = 5;
    pub const tripole_HLH2: i32 = 6;
    pub const tripole_HHH2: i32 = 7;
    pub const tripole_LLL3: i32 = 8;
    pub const tripole_LHL3: i32 = 9;
    pub const tripole_HLH3: i32 = 10;
    pub const tripole_HHH3: i32 = 11;

    pub const obxd4pole_6dB: i32 = 0;
    pub const obxd4pole_12dB: i32 = 1;
    pub const obxd4pole_18dB: i32 = 2;
    pub const obxd4pole_24dB: i32 = 3;
    /// Surge 1.x had a broken 24 dB; this retains it.
    pub const obxd4pole_broken24dB: i32 = 4;
    /// Sentinel: continuous pole morph driven by `extra`.
    pub const obxd4pole_morph: i32 = 5;

    pub const obxd2pole_standard: i32 = 0;
    pub const obxd2pole_pushed: i32 = 1;

    pub const comb_pos_50: i32 = 0;
    pub const comb_pos_100: i32 = 1;
    pub const comb_neg_50: i32 = 2;
    pub const comb_neg_100: i32 = 3;
    pub const comb_continuous_pos: i32 = 4;
    pub const comb_continuous_neg: i32 = 5;
    pub const comb_continuous_posneg: i32 = 6;
    pub const comb_pos_50_ext: i32 = comb_pos_50 | EXTENDED_COMB;
    pub const comb_pos_100_ext: i32 = comb_pos_100 | EXTENDED_COMB;
    pub const comb_neg_50_ext: i32 = comb_neg_50 | EXTENDED_COMB;
    pub const comb_neg_100_ext: i32 = comb_neg_100 | EXTENDED_COMB;

    pub const bp12_LegacyDriven: i32 = 3;
    pub const bp12_LegacyClean: i32 = 4;

    pub const k35_none: i32 = 0;
    pub const k35_mild: i32 = 1;
    pub const k35_moderate: i32 = 2;
    pub const k35_heavy: i32 = 3;
    pub const k35_extreme: i32 = 4;
    pub const k35_continuous: i32 = 5;

    pub const cytomic_lp: i32 = 0;
    pub const cytomic_hp: i32 = 1;
    pub const cytomic_bp: i32 = 2;
    pub const cytomic_notch: i32 = 3;
    pub const cytomic_peak: i32 = 4;
    pub const cytomic_allpass: i32 = 5;
    pub const cytomic_bell: i32 = 6;
    pub const cytomic_lowshelf: i32 = 7;
    pub const cytomic_highshelf: i32 = 8;

    pub const obxdxpander_lp1: i32 = 0;
    pub const obxdxpander_lp2: i32 = 1;
    pub const obxdxpander_lp3: i32 = 2;
    pub const obxdxpander_lp4: i32 = 3;
    pub const obxdxpander_hp1: i32 = 4;
    pub const obxdxpander_hp2: i32 = 5;
    pub const obxdxpander_hp3: i32 = 6;
    pub const obxdxpander_bp2: i32 = 7;
    pub const obxdxpander_bp4: i32 = 8;
    pub const obxdxpander_n2: i32 = 9;
    pub const obxdxpander_ph3: i32 = 10;
    pub const obxdxpander_hp2lp1: i32 = 11;
    pub const obxdxpander_hp3lp1: i32 = 12;
    pub const obxdxpander_n2lp1: i32 = 13;
    pub const obxdxpander_ph3lp1: i32 = 14;

    pub const cascade_standard: i32 = 0;
    pub const cascade_driven: i32 = 1;
    pub const cascade_compensated: i32 = 2;
    pub const cascade_driven_compensated: i32 = 3;
}

/// `subtypeLabel(type, subtype)` from `FilterConfigurationLabels.h`.
pub fn subtype_label(ty: i32, subtype: i32) -> String {
    use FilterType::*;
    if ty < 0 || ty as usize >= NUM_FILTER_TYPES {
        return "Error".into();
    }
    let t = FilterType::from_i32(ty);
    if FUT_SUBCOUNT[ty as usize] == 0 {
        return "None".into();
    }
    let i = subtype.max(0) as usize;
    let pick = |a: &[&str]| -> String { a.get(i).copied().unwrap_or("Error").into() };
    match t {
        LpMoog | Diode => pick(&FUT_LDR_SUBTYPES),
        Notch12 | Notch24 | Apf => pick(&FUT_NOTCH_SUBTYPES),
        CombPos | CombNeg => pick(&FUT_COMB_SUBTYPES),
        VintageLadder => pick(&FUT_VINTAGELADDER_SUBTYPES),
        ObxdTwoPoleLp | ObxdTwoPoleHp | ObxdTwoPoleN | ObxdTwoPoleBp => pick(&FUT_OBXD_2P_SUBTYPES),
        ObxdFourPole => pick(&FUT_OBXD_4P_SUBTYPES),
        K35Lp | K35Hp => pick(&FUT_K35_SUBTYPES),
        CutoffWarpLp | CutoffWarpHp | CutoffWarpN | CutoffWarpBp | CutoffWarpAp
        | ResonanceWarpLp | ResonanceWarpHp | ResonanceWarpN | ResonanceWarpBp
        | ResonanceWarpAp => {
            format!(
                "{} {}",
                FUT_NLF_SUBTYPES[i & 3],
                FUT_NLF_SATURATORS[(i >> 2) & 3]
            )
        }
        None | Lp12 | Lp24 | Bp24 | Hp12 | Hp24 | SNH => pick(&FUT_DEF_SUBTYPES),
        Bp12 => pick(&FUT_BP12_SUBTYPES),
        TriPole => {
            let o = (i >> 2) & 3;
            format!(
                "{} {}",
                FUT_TRIPOLE_SUBTYPES[i & 3],
                FUT_TRIPOLE_OUTPUT_STAGE.get(o).copied().unwrap_or("Error")
            )
        }
        CytomicSvf | ObxdXpander => "t/k".into(),
        CytomicCascadeLp | CytomicCascadeHp | CytomicCascadeBp | CytomicCascadeN
        | CytomicCascadePk | CytomicCascadeAp => pick(&FUT_CYTOMIC_CASCADE_SUBTYPES),
    }
}

/// `filterGroupName()`: (type, menu group) pairs in menu order.
pub fn filter_group_names() -> Vec<(FilterType, &'static str)> {
    use FilterType::*;
    alloc::vec![
        (None, ""),
        (Lp12, "Lowpass"),
        (Lp24, "Lowpass"),
        (LpMoog, "Lowpass"),
        (VintageLadder, "Lowpass"),
        (K35Lp, "Lowpass"),
        (Diode, "Lowpass"),
        (ObxdTwoPoleLp, "Lowpass"),
        (ObxdFourPole, "Lowpass"),
        (CutoffWarpLp, "Lowpass"),
        (ResonanceWarpLp, "Lowpass"),
        (CytomicCascadeLp, "Lowpass"),
        (Bp12, "Bandpass"),
        (Bp24, "Bandpass"),
        (ObxdTwoPoleBp, "Bandpass"),
        (CutoffWarpBp, "Bandpass"),
        (ResonanceWarpBp, "Bandpass"),
        (CytomicCascadeBp, "Bandpass"),
        (Hp12, "Highpass"),
        (Hp24, "Highpass"),
        (K35Hp, "Highpass"),
        (ObxdTwoPoleHp, "Highpass"),
        (CutoffWarpHp, "Highpass"),
        (ResonanceWarpHp, "Highpass"),
        (CytomicCascadeHp, "Highpass"),
        (Notch12, "Notch"),
        (Notch24, "Notch"),
        (ObxdTwoPoleN, "Notch"),
        (CutoffWarpN, "Notch"),
        (ResonanceWarpN, "Notch"),
        (CytomicCascadeN, "Notch"),
        (TriPole, "Multi"),
        (Apf, "Effect"),
        (CutoffWarpAp, "Effect"),
        (ResonanceWarpAp, "Effect"),
        (CytomicCascadePk, "Effect"),
        (CytomicCascadeAp, "Effect"),
        (CombPos, "Effect"),
        (CombNeg, "Effect"),
        (SNH, "Effect"),
    ]
}
