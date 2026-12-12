// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `tables/TemposyncSupport.h` (Copyright 2023 Paul Walker and the
//! Surge Synth Team, various authors; GPL-3.0-or-later).
//!
//! EXPONENT CONVENTION (used everywhere - there is deliberately no second scale):
//!
//!   A Note's `exponent` is base-2 in BEATS with a QUARTER NOTE == 0, i.e. beats = 2^exponent.
//!
//! ```text
//!     exponent   note        beats
//!       -5       1/128       1/32
//!       -1       1/8         1/2
//!        0       1/4         1     (quarter)
//!        1       1/2         2
//!        2       whole       4
//!        5       8 wholes    32
//! ```
//!
//! A modifier scales the duration: triplet x2/3, dotted x3/2.
//!
//! Two encodings ("flavors") map a parameter's float onto a Note:
//!   ZERO_ONE   - a 0..1 index into the 33-entry discrete table ([`ZeroOne`]).
//!   TWO_TO_THE - the legacy Surge 2^x form ([`TwoToThe`]).
//!
//! Everything that does not depend on the encoding - the Note struct, seconds_for, and
//! compact/verbose rendering - is shared and flavor-free.

#[allow(unused_imports)]
use crate::util::*;
use alloc::format;
use alloc::string::{String, ToString};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(non_camel_case_types)]
pub enum Flavor {
    TWO_TO_THE,
    ZERO_ONE,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i8)]
pub enum Modifier {
    Triplet = -1,
    Straight = 0,
    Dotted = 1,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// quarter == 0; beats = 2^exponent
    pub exponent: i32,
    pub modifier: Modifier,
    /// duration in beats = 2^exponent * (2/3 | 1 | 3/2)
    pub beats: f64,
}

impl Default for Note {
    fn default() -> Self {
        Self {
            exponent: 0,
            modifier: Modifier::Straight,
            beats: 1.0,
        }
    }
}

impl Note {
    pub const fn new(e: i32, m: Modifier) -> Self {
        Self {
            exponent: e,
            modifier: m,
            beats: Self::beats_for(e, m),
        }
    }

    pub const fn beats_for(e: i32, m: Modifier) -> f64 {
        let base = if e >= 0 {
            (1i64 << e) as f64
        } else {
            1.0 / (1i64 << (-e)) as f64
        };
        let f = match m {
            Modifier::Triplet => 2.0 / 3.0,
            Modifier::Dotted => 3.0 / 2.0,
            Modifier::Straight => 1.0,
        };
        base * f
    }

    /// A true zero-duration stage (e.g. an envelope segment of 0 s). beats == 0 is the
    /// sentinel; exponent/modifier are unused for a zero Note.
    pub const fn zero_stage() -> Self {
        Self {
            exponent: 0,
            modifier: Modifier::Straight,
            beats: 0.0,
        }
    }
    pub fn is_zero(&self) -> bool {
        self.beats == 0.0
    }
}

/// Duration in seconds at a given tempo. Flavor-free: a beat = 60/bpm seconds, so
/// seconds = beats * 60 / bpm. (1/4 note @ 60bpm -> 1s.)
pub fn seconds_for(n: &Note, bpm: f64) -> f64 {
    n.beats * 60.0 / bpm
}

/// Compact ("1/4 T") rendering. Sub-whole durations (exponent < 2) read as "1/X";
/// whole-or-longer as "NW". Dotted in the whole regime resolves to its integer whole-count
/// (dotted 2W -> "3W", dotted 8W -> "12W"); a dotted single whole keeps the dotted form.
/// Triplets never resolve.
pub fn to_string_compact(n: &Note) -> String {
    if n.is_zero() {
        return "0".to_string();
    }
    let e = n.exponent;
    if e < 2 {
        // sub-whole: 1/X note
        let mut s = format!("1/{}", 1i64 << (2 - e));
        if n.modifier == Modifier::Triplet {
            s += " T";
        } else if n.modifier == Modifier::Dotted {
            s += " D";
        }
        return s;
    }
    let n_whole = 1i64 << (e - 2);
    if n.modifier == Modifier::Straight {
        return format!("{n_whole}W");
    }
    if n.modifier == Modifier::Triplet {
        return format!("{n_whole}W T");
    }
    if e >= 3 {
        // dotted of an even whole-count is integral
        return format!("{}W", n_whole * 3 / 2);
    }
    format!("{n_whole}W D") // dotted single whole == 1.5 wholes
}

/// Verbose ("1/4 triplet") rendering.
pub fn to_string(n: &Note) -> String {
    if n.is_zero() {
        return "0 s".to_string();
    }
    let e = n.exponent;
    if e < 2 {
        let mut s = format!("1/{}", 1i64 << (2 - e));
        match n.modifier {
            Modifier::Triplet => s += " triplet",
            Modifier::Dotted => s += " dotted",
            Modifier::Straight => s += " note",
        }
        return s;
    }
    let n_whole = 1i64 << (e - 2);
    if n.modifier == Modifier::Straight {
        return if n_whole == 1 {
            "whole note".to_string()
        } else {
            format!("{n_whole} whole notes")
        };
    }
    if n.modifier == Modifier::Triplet {
        return if n_whole == 1 {
            "whole triplet".to_string()
        } else {
            format!("{n_whole} whole triplets")
        };
    }
    if e >= 3 {
        return format!("{} whole notes", n_whole * 3 / 2);
    }
    "dotted whole note".to_string()
}

mod detail {
    /// stoi-like prefix parse which never throws: skip leading blanks, consume digits, stop at
    /// the first non-digit; None on no digits or overflow.
    pub fn prefix_to_int(s: &str) -> Option<i32> {
        let b = s.as_bytes();
        let mut i = 0;
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        if i >= b.len() || !b[i].is_ascii_digit() {
            return None;
        }
        let mut acc: i64 = 0;
        while i < b.len() && b[i].is_ascii_digit() {
            acc = acc * 10 + (b[i] - b'0') as i64;
            if acc > i32::MAX as i64 {
                return None;
            }
            i += 1;
        }
        Some(acc as i32)
    }
}

/// Parse a temposync notation string back into a Note - the inverse of [`to_string`] (and
/// [`to_string_compact`]). Handles verbose words ("1/4 triplet", "whole note", "dotted whole
/// note"), compact suffixes ("1/4 T", "2W", "1W D"), and the resolved-dotted whole forms
/// ("3 whole notes" == dotted 2-whole, "12W" == dotted 8-whole). Flavor-neutral; returns None
/// on anything unrecognized.
pub fn from_string(s: &str) -> Option<Note> {
    let mut num_part = String::new();
    let mut rest_part = String::new();
    let mut in_num = true;
    for c in s.chars() {
        if in_num && (c.is_ascii_digit() || c == '/' || c == ' ') {
            num_part.push(c);
        } else {
            in_num = false;
            if c != ' ' {
                rest_part.push(c.to_ascii_uppercase());
            }
        }
    }

    // Modifier: verbose words win; otherwise the compact T/D/. suffix (the 'W' whole-marker is
    // stripped first so "1W T" -> "T").
    let mut m = Modifier::Straight;
    if rest_part.contains("TRIPLET") {
        m = Modifier::Triplet;
    } else if rest_part.contains("DOTTED") || rest_part.contains('.') {
        m = Modifier::Dotted;
    } else {
        let core: String = rest_part.chars().filter(|c| *c != 'W').collect();
        if core == "T" {
            m = Modifier::Triplet;
        } else if core == "D" {
            m = Modifier::Dotted;
        }
    }

    let has_whole = rest_part.contains('W');
    let has_digit = num_part.chars().any(|c| c.is_ascii_digit());

    let mut num = 1i32;
    let mut den = 1i32;
    if has_digit {
        match num_part.find('/') {
            None => num = detail::prefix_to_int(&num_part)?,
            Some(slpos) => {
                // has_digit only proves a digit somewhere in num_part, not on both sides of
                // the slash, so "1/" and "/4" can still arrive with an empty side.
                num = detail::prefix_to_int(&num_part[..slpos])?;
                den = detail::prefix_to_int(&num_part[slpos + 1..])?;
            }
        }
    } else if !has_whole {
        // no number and not a bare "whole ..." form
        return None;
    }
    if has_digit && num == 0 {
        return Some(Note::zero_stage());
    }
    if num <= 0 || den <= 0 {
        return None;
    }

    // exponent on the quarter==0 scale from the literal note value
    let mut exponent = 1 - (den as f64 / (2.0 * num as f64)).log2().floor() as i32;

    // A whole-count that is not a power of two and has no modifier word is a resolved-dotted
    // form: "3 whole notes" == dotted 2-whole (count = base*3/2).
    let is_pow2 = |n: i32| n > 0 && (n & (n - 1)) == 0;
    if m == Modifier::Straight && den == 1 && !is_pow2(num) {
        if num % 3 == 0 && is_pow2(2 * num / 3) {
            m = Modifier::Dotted;
            exponent = 2 + ((2 * num / 3) as f64).log2().round() as i32;
        } else {
            return None;
        }
    }

    Some(Note::new(exponent, m))
}

const Z_MIN_EXP: i32 = -5;
const Z_MAX_EXP: i32 = 5;
const Z_N_ENTRIES: usize = ((Z_MAX_EXP - Z_MIN_EXP + 1) * 3) as usize; // 33

/// ZERO_ONE table. 11 bases (exponent -5..5: 1/128 note .. 8 whole notes) x 3 modifiers = 33
/// entries, sorted by duration. Within each octave cell the order is straight(k) <
/// triplet(k+1) < dotted(k) < straight(k+1), so we emit in that interleave instead of sorting.
const fn build_entries() -> [Note; Z_N_ENTRIES] {
    let mut e = [Note::zero_stage(); Z_N_ENTRIES];
    let mut i = 0;
    e[i] = Note::new(Z_MIN_EXP, Modifier::Triplet);
    i += 1;
    let mut k = Z_MIN_EXP;
    while k < Z_MAX_EXP {
        e[i] = Note::new(k, Modifier::Straight);
        e[i + 1] = Note::new(k + 1, Modifier::Triplet);
        e[i + 2] = Note::new(k, Modifier::Dotted);
        i += 3;
        k += 1;
    }
    e[i] = Note::new(Z_MAX_EXP, Modifier::Straight);
    e[i + 1] = Note::new(Z_MAX_EXP, Modifier::Dotted);
    e
}

/// Reverse map keyed by baseIndex * 3 + (modifier + 1) for O(1) (base,unit) lookup.
const fn build_reverse(e: &[Note; Z_N_ENTRIES]) -> [i32; Z_N_ENTRIES] {
    let mut r = [0i32; Z_N_ENTRIES];
    let mut idx = 0;
    while idx < Z_N_ENTRIES {
        r[((e[idx].exponent - Z_MIN_EXP) * 3 + (e[idx].modifier as i32 + 1)) as usize] = idx as i32;
        idx += 1;
    }
    r
}

/// 1/beats per entry, so DSP rate math is a lookup with no runtime division.
const fn build_inverse_beats(e: &[Note; Z_N_ENTRIES]) -> [f64; Z_N_ENTRIES] {
    let mut r = [0.0f64; Z_N_ENTRIES];
    let mut idx = 0;
    while idx < Z_N_ENTRIES {
        r[idx] = 1.0 / e[idx].beats;
        idx += 1;
    }
    r
}

const Z_ENTRIES: [Note; Z_N_ENTRIES] = build_entries();
const Z_REVERSE: [i32; Z_N_ENTRIES] = build_reverse(&Z_ENTRIES);
const Z_INVERSE_BEATS: [f64; Z_N_ENTRIES] = build_inverse_beats(&Z_ENTRIES);

/// The ZERO_ONE flavor: a 0..1 index into the 33-entry note table.
pub struct ZeroOne;

impl ZeroOne {
    pub const MIN_EXP: i32 = Z_MIN_EXP;
    pub const MAX_EXP: i32 = Z_MAX_EXP;
    pub const N_BASES: i32 = Self::MAX_EXP - Self::MIN_EXP + 1; // 11
    pub const N_ENTRIES: usize = Z_N_ENTRIES; // 33
    pub const DENOM: f32 = (Z_N_ENTRIES - 1) as f32; // 32.0 exactly

    pub const ENTRIES: &'static [Note; Z_N_ENTRIES] = &Z_ENTRIES;

    // ---- 0..1 <-> index ----
    pub fn index_from_zero_one(v: f32) -> i32 {
        // round by hand (+0.5 then truncate via int cast)
        (v.clamp(0.0, 1.0) * Self::DENOM + 0.5) as i32
    }
    pub fn zero_one_from_index(idx: i32) -> f32 {
        idx as f32 / Self::DENOM
    }
    pub fn snap(v: f32) -> f32 {
        Self::zero_one_from_index(Self::index_from_zero_one(v))
    }

    // ---- value <-> note (provider interface: fromFloat/toFloat) ----
    /// zero_at_bottom: when true the lowest slot (index 0) is a true "0 s" stage
    /// (Note::zero_stage) instead of the smallest note, for envelope segments that want a real
    /// zero. The other 32 slots are unchanged; the smallest note (1/128 triplet) is simply
    /// unavailable in that mode.
    pub fn from_float(v: f32, zero_at_bottom: bool) -> Note {
        let idx = Self::index_from_zero_one(v);
        if zero_at_bottom && idx == 0 {
            return Note::zero_stage();
        }
        Z_ENTRIES[idx as usize]
    }
    pub fn to_float(n: &Note, _zero_at_bottom: bool) -> f32 {
        if n.is_zero() {
            return Self::zero_one_from_index(0); // index 0; valid as zero only when zeroAtBottom
        }
        let e = n.exponent.clamp(Self::MIN_EXP, Self::MAX_EXP);
        Self::zero_one_from_index(
            Z_REVERSE[((e - Self::MIN_EXP) * 3 + (n.modifier as i32 + 1)) as usize],
        )
    }

    /// Duration in beats for a 0..1 value (snaps internally). Returns 0 at the zero stage
    /// (index 0 when zero_at_bottom), so DSP can do seconds = beats*60/bpm and get a true 0 s
    /// segment.
    pub fn beats_from_float(v: f32, zero_at_bottom: bool) -> f64 {
        Self::from_float(v, zero_at_bottom).beats
    }

    /// 1/beats for a 0..1 value (snaps internally), as a table lookup. Returns 0 at the zero
    /// stage so DSP can treat it as "no rate" (instant).
    pub fn inverse_beats_from_float(v: f32, zero_at_bottom: bool) -> f64 {
        let idx = Self::index_from_zero_one(v);
        if zero_at_bottom && idx == 0 {
            return 0.0;
        }
        Z_INVERSE_BEATS[idx as usize]
    }

    /// Continuous duration in beats: piecewise-linear in beats between adjacent grid notes, so
    /// a modulated value glides instead of snapping cell-to-cell. Exact at grid points
    /// (index/denom), where it equals beats_from_float, so an unmodulated (UI-snapped) value
    /// reproduces the snapped duration with no special case. Interpolating beats (rather than
    /// inverseBeats) keeps the zero stage well behaved: the index 0->1 cell ramps up from 0.
    pub fn interpolated_beats_from_float(v: f32, zero_at_bottom: bool) -> f64 {
        let xp = v.clamp(0.0, 1.0) * Self::DENOM;
        let xpi = xp as i32;
        if xpi >= Self::N_ENTRIES as i32 - 1 {
            return Z_ENTRIES[Self::N_ENTRIES - 1].beats;
        }
        let xpf = xp - xpi as f32;
        let b0 = if zero_at_bottom && xpi == 0 {
            0.0
        } else {
            Z_ENTRIES[xpi as usize].beats
        };
        let b1 = Z_ENTRIES[xpi as usize + 1].beats;
        (1.0 - xpf as f64) * b0 + xpf as f64 * b1
    }

    // ---- independent base/unit editor ----
    /// 0..10
    pub fn base_index_of(idx: i32) -> i32 {
        Z_ENTRIES[idx as usize].exponent - Self::MIN_EXP
    }
    pub fn modifier_of(idx: i32) -> Modifier {
        Z_ENTRIES[idx as usize].modifier
    }
    pub fn index_for(base_index: i32, m: Modifier) -> i32 {
        Z_REVERSE[(base_index * 3 + (m as i32 + 1)) as usize]
    }
}

/// C `modff`: (integer part, fractional part), both with the sign of `f`.
#[inline]
fn modff(f: f32) -> (f32, f32) {
    let a = f.trunc();
    (a, f - a)
}

/// TWO_TO_THE flavor: the legacy Surge 2^x temposync encoding. Same provider interface as
/// ZeroOne. The magic constants (0.51, 0.6, 1.167, 1.41) are historical Surge values; preserve
/// verbatim.
pub struct TwoToThe;

impl TwoToThe {
    pub fn snap(f: f32) -> f32 {
        let (mut a, mut b) = modff(f);
        if b < 0.0 {
            b += 1.0;
            a -= 1.0;
        }
        b = 2.0f32.powf(b);

        if b > 1.41 {
            b = 1.5f32.log2();
        } else if b > 1.167 {
            b = 1.3333333333f32.log2();
        } else {
            b = 0.0;
        }

        a + b
    }

    /// Decode a (snapped) legacy 2^x value into a Note. With the fractional part normalized to
    /// [0,1), the integer part `a` plus the modifier offset give the note - straight: a+1,
    /// triplet (off ~0.415): a+2, dotted (off ~0.585): a+1.
    pub fn from_float(g: f32) -> Note {
        let (fa, mut b) = modff(g);
        let mut a = fa as i32;
        if b < 0.0 {
            b += 1.0;
            a -= 1;
        }
        if b > 0.5 {
            return Note::new(a + 1, Modifier::Dotted);
        }
        if b > 0.2 {
            return Note::new(a + 2, Modifier::Triplet);
        }
        Note::new(a + 1, Modifier::Straight)
    }

    /// Encode a Note back to the legacy 2^x value. Matches the old valueFromTemposyncNotation
    /// exactly (rate-like, i.e. WITHOUT the temposyncMultiplier). The 0.51 / 0.6 offsets are
    /// historical Surge values; preserve verbatim.
    pub fn to_float(n: &Note) -> f32 {
        let mut pfrac = (1 - n.exponent) as f32;
        if n.modifier == Modifier::Triplet {
            pfrac += 0.51;
        } else if n.modifier == Modifier::Dotted {
            pfrac -= 0.6;
        }
        Self::snap(pfrac)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_sorted_and_round_trips() {
        for i in 1..ZeroOne::N_ENTRIES {
            assert!(Z_ENTRIES[i].beats > Z_ENTRIES[i - 1].beats);
        }
        for i in 0..ZeroOne::N_ENTRIES as i32 {
            let v = ZeroOne::zero_one_from_index(i);
            let n = ZeroOne::from_float(v, false);
            assert_eq!(ZeroOne::to_float(&n, false), v);
            assert_eq!(ZeroOne::interpolated_beats_from_float(v, false), n.beats);
            assert!((ZeroOne::inverse_beats_from_float(v, false) * n.beats - 1.0).abs() < 1e-12);
            assert_eq!(
                ZeroOne::index_for(ZeroOne::base_index_of(i), ZeroOne::modifier_of(i)),
                i
            );
            let s = to_string(&n);
            assert_eq!(from_string(&s), Some(n), "{s}");
            let c = to_string_compact(&n);
            assert_eq!(from_string(&c), Some(n), "{c}");
        }
        assert!(ZeroOne::from_float(0.0, true).is_zero());
        assert_eq!(ZeroOne::interpolated_beats_from_float(0.0, true), 0.0);
    }

    #[test]
    fn strings() {
        assert_eq!(to_string_compact(&Note::new(0, Modifier::Triplet)), "1/4 T");
        assert_eq!(to_string(&Note::new(3, Modifier::Dotted)), "3 whole notes");
        assert_eq!(
            to_string(&Note::new(2, Modifier::Dotted)),
            "dotted whole note"
        );
        assert_eq!(from_string("12W"), Some(Note::new(5, Modifier::Dotted)));
        assert_eq!(from_string("0"), Some(Note::zero_stage()));
        assert_eq!(from_string("1/"), None);
        assert_eq!(from_string("bogus"), None);
        assert_eq!(seconds_for(&Note::new(0, Modifier::Straight), 60.0), 1.0);
    }

    #[test]
    fn two_to_the() {
        for e in -5..=5 {
            for m in [Modifier::Triplet, Modifier::Straight, Modifier::Dotted] {
                let n = Note::new(e, m);
                let f = TwoToThe::to_float(&n);
                // to_float is rate-like (1 - exponent); from_float decodes the duration-like
                // (negated) value, as ParamMetaData applies the sign between them
                assert_eq!(TwoToThe::from_float(-f), n, "{e} {m:?} {f}");
            }
        }
    }
}
