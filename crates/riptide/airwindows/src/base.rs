// SPDX-License-Identifier: GPL-3.0-or-later
//! Rust form of `libs/airwindows/include/airwindows/AirWinBaseClass.h` (Surge XT; Copyright the
//! Surge Synth Team, GPL-3.0-or-later) plus the small libc/libm surface the Airwindows sources
//! (Copyright Chris Johnson, MIT) use: `rand()`, `frexpf`, `atof`, the `*2string` formatters.
//!
//! The generated algorithm modules in [`crate::algos`] call these by their C names so the
//! translated code reads like the original.
#![allow(non_snake_case)]

use alloc::string::String;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Shared state of every Airwindows plugin (the members of `AirWinBaseClass`).
#[derive(Clone, Debug)]
pub struct AwBase {
    /// `sr`: the sample rate the plugin runs at (`getSampleRate()`).
    pub sr: f64,
    /// `displayPrecision`: digits after the point used by `float2string`.
    pub display_precision: i32,
    /// `paramCount`.
    pub param_count: i32,
    /// `denormBeforeProcess`: flush |x| <= 2e-15 inputs to 0 before processing (DeRez2, #4900).
    pub denorm_before_process: bool,
    /// State of the C library `rand()` the algorithms call (see [`AwBase::rand`]).
    pub rand_state: u32,
}

/// `RAND_MAX` of the C library the reference build uses (Apple libc / glibc: 2^31 - 1).
pub const RAND_MAX: i32 = 0x7fff_ffff;

impl AwBase {
    pub fn new(param_count: i32) -> Self {
        AwBase {
            sr: 0.0,
            display_precision: 2,
            param_count,
            denorm_before_process: false,
            rand_state: 1,
        }
    }

    /// C `rand()`. Upstream calls the process-wide libc generator; we keep one generator per
    /// plugin instance, using the Park-Miller "minimal standard" recurrence of Apple's/BSD libc
    /// (seed 1, so a fresh instance replays what the C++ build gives after `srand(1)`).
    #[inline]
    pub fn rand(&mut self) -> i32 {
        let mut x = self.rand_state as i64;
        if x == 0 {
            x = 123_459_876;
        }
        let hi = x / 127_773;
        let lo = x % 127_773;
        x = 16_807 * lo - 2_836 * hi;
        if x < 0 {
            x += 0x7fff_ffff;
        }
        self.rand_state = x as u32;
        (x as u32 & 0x7fff_ffff) as i32
    }

    /// `float2string`: `snprintf(t, n, "%.*f", displayPrecision, f)`.
    pub fn float2string(&self, f: f32, t: &mut String) {
        t.clear();
        fmt_fixed(t, f as f64, self.display_precision.max(0) as usize);
    }

    /// `int2string`: `snprintf(t, n, "%d", i)`.
    pub fn int2string(&self, i: i32, t: &mut String) {
        use core::fmt::Write;
        t.clear();
        let _ = write!(t, "{}", i);
    }

    /// `dB2string`: "-inf" below -100 dB, else `20 log10(value)`.
    pub fn db2string(&self, value: f32, t: &mut String) {
        if (value as f64) <= 0.00001 {
            vst_strncpy(t, "-inf");
        } else {
            self.float2string((20.0 * (log10f(value) as f64)) as f32, t);
        }
    }
}

/// printf `%.*f` (incl. "inf"/"nan" spellings).
pub fn fmt_fixed(t: &mut String, v: f64, dp: usize) {
    use core::fmt::Write;
    if v.is_nan() {
        t.push_str(if v.is_sign_negative() { "-nan" } else { "nan" });
    } else if v.is_infinite() {
        t.push_str(if v < 0.0 { "-inf" } else { "inf" });
    } else {
        let _ = write!(t, "{:.*}", dp, v);
    }
}

/// `vst_strncpy(dst, src, n)` on our `String` text buffers.
#[inline]
pub fn vst_strncpy(t: &mut String, s: &str) {
    t.clear();
    t.push_str(s);
}

/// `string2dB`.
pub fn string2db(t: &str, value: f32) -> f32 {
    if t == "-inf" {
        0.0
    } else {
        pow(10.0, (value as f64) / 20.0) as f32
    }
}

/// C `strcmp` (sign only).
pub fn strcmp(a: &str, b: &str) -> i32 {
    match a.cmp(b) {
        core::cmp::Ordering::Less => -1,
        core::cmp::Ordering::Equal => 0,
        core::cmp::Ordering::Greater => 1,
    }
}

/// C `atof`: parse the longest leading decimal floating-point number, 0.0 if none.
pub fn atof(s: &str) -> f64 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i] == b' ' || (b'\t'..=b'\r').contains(&b[i])) {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let lower = s[i..].to_ascii_lowercase();
    if lower.starts_with("inf") || lower.starts_with("nan") {
        let neg = start < i && b[start] == b'-';
        let v = if lower.starts_with("inf") {
            f64::INFINITY
        } else {
            f64::NAN
        };
        return if neg { -v } else { v };
    }
    let mut digits = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return 0.0;
    }
    let mut end = i;
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let ds = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > ds {
            end = j;
        }
    }
    let mut txt = String::from(&s[start..end]);
    if txt.ends_with('.') {
        txt.push('0');
    }
    if txt.starts_with('.') || txt.starts_with("-.") || txt.starts_with("+.") {
        txt = txt.replacen('.', "0.", 1);
    }
    txt.parse::<f64>().unwrap_or(0.0)
}

/// C `frexpf`: mantissa in [0.5, 1) and power-of-two exponent.
pub fn frexpf(x: f32, e: &mut i32) -> f32 {
    if x == 0.0 || x.is_nan() || x.is_infinite() {
        *e = 0;
        return x;
    }
    let mut bits = x.to_bits();
    let mut ex = ((bits >> 23) & 0xff) as i32;
    let mut adj = 0;
    if ex == 0 {
        // subnormal: scale up by 2^25
        let y = x * 33_554_432.0;
        bits = y.to_bits();
        ex = ((bits >> 23) & 0xff) as i32;
        adj = -25;
    }
    *e = ex - 126 + adj;
    f32::from_bits((bits & 0x807f_ffff) | (126 << 23))
}

/// C `frexp`.
pub fn frexp(x: f64, e: &mut i32) -> f64 {
    if x == 0.0 || x.is_nan() || x.is_infinite() {
        *e = 0;
        return x;
    }
    let mut bits = x.to_bits();
    let mut ex = ((bits >> 52) & 0x7ff) as i32;
    let mut adj = 0;
    if ex == 0 {
        let y = x * 18_014_398_509_481_984.0; // 2^54
        bits = y.to_bits();
        ex = ((bits >> 52) & 0x7ff) as i32;
        adj = -54;
    }
    *e = ex - 1022 + adj;
    f64::from_bits((bits & 0x800f_ffff_ffff_ffff) | (1022u64 << 52))
}

// ------------------------------------------------------------------------------------------
// libm surface. With `std` these are the platform libm (bit-identical to the C++ build on the
// same platform); without it they fall back to symp-dsp's no_std maths.
// ------------------------------------------------------------------------------------------
macro_rules! m1 {
    ($($name:ident => $t:ty, $m:ident);* $(;)?) => {$(
        #[inline(always)] pub fn $name(x: $t) -> $t { x.$m() }
    )*};
}
m1! {
    fabs => f64, abs; sin => f64, sin; cos => f64, cos; tan => f64, tan; sqrt => f64, sqrt;
    floor => f64, floor; ceil => f64, ceil; exp => f64, exp; log10 => f64, log10; round => f64, round;
    tanh => f64, tanh; atan => f64, atan;
    fabsf => f32, abs; sinf => f32, sin; cosf => f32, cos; tanf => f32, tan; sqrtf => f32, sqrt;
    floorf => f32, floor; log10f => f32, log10; expf => f32, exp;
}
#[inline(always)]
pub fn log(x: f64) -> f64 {
    x.ln()
}
#[inline(always)]
pub fn pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}
#[inline(always)]
pub fn powf(x: f32, y: f32) -> f32 {
    x.powf(y)
}
#[cfg(feature = "std")]
#[inline(always)]
pub fn asin(x: f64) -> f64 {
    x.asin()
}
#[cfg(not(feature = "std"))]
pub fn asin(x: f64) -> f64 {
    if !(-1.0..=1.0).contains(&x) {
        return f64::NAN;
    }
    (x / (1.0 - x * x).sqrt()).atan()
}
#[cfg(feature = "std")]
#[inline(always)]
pub fn cbrt(x: f64) -> f64 {
    x.cbrt()
}
#[cfg(not(feature = "std"))]
pub fn cbrt(x: f64) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let mut y = x.abs().powf(1.0 / 3.0);
    y = y - (y * y * y - x.abs()) / (3.0 * y * y);
    if x < 0.0 {
        -y
    } else {
        y
    }
}

/// The plugin interface (`AirWinBaseClass` virtuals) every algorithm implements.
///
/// Parameter values are the plugin's own 0..1 floats. `index` is the plugin parameter index.
pub trait AirWin: Send {
    fn base(&self) -> &AwBase;
    fn base_mut(&mut self) -> &mut AwBase;

    fn get_parameter(&mut self, index: i32) -> f32;
    fn set_parameter(&mut self, index: i32, value: f32);
    fn get_parameter_name(&mut self, index: i32, text: &mut String);
    fn get_parameter_label(&mut self, index: i32, text: &mut String);
    /// `getParameterDisplay(index, text, extVal, isExternal)`.
    fn get_parameter_display(
        &mut self,
        index: i32,
        text: &mut String,
        ext_val: f32,
        is_external: bool,
    );
    fn parse_parameter_value_from_string(&mut self, _index: i32, _txt: &str, _f: &mut f32) -> bool {
        false
    }
    fn is_parameter_bipolar(&mut self, _index: i32) -> bool {
        false
    }
    fn is_parameter_integral(&mut self, _index: i32) -> bool {
        false
    }
    fn parameter_integral_upper_bound(&mut self, _index: i32) -> i32 {
        -1
    }
    fn get_integral_display_for_value(&mut self, index: i32, value: f32, text: &mut String) {
        use core::fmt::Write;
        let ub = self.parameter_integral_upper_bound(index);
        text.clear();
        let _ = write!(text, "{}", ((value as f64) * (ub as f64 + 0.99)) as i32);
    }
    /// `processReplacing(inputs, outputs, sampleFrames)` on separate input/output buffers.
    fn process_replacing(
        &mut self,
        inputs: [&[f32]; 2],
        outputs: [&mut [f32]; 2],
        sample_frames: i32,
    );

    fn param_count(&self) -> i32 {
        self.base().param_count
    }
    fn sample_rate(&self) -> f64 {
        self.base().sr
    }
    fn set_sample_rate(&mut self, sr: f64) {
        self.base_mut().sr = sr;
    }
}

/// `AirWindowsNoOp`: the placeholder for retired algorithms (outputs silence, no params).
pub struct AirWindowsNoOp {
    pub base: AwBase,
}
impl AirWindowsNoOp {
    pub fn new() -> alloc::boxed::Box<Self> {
        alloc::boxed::Box::new(AirWindowsNoOp {
            base: AwBase::new(0),
        })
    }
}
impl AirWin for AirWindowsNoOp {
    fn base(&self) -> &AwBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut AwBase {
        &mut self.base
    }
    fn get_parameter(&mut self, _index: i32) -> f32 {
        0.0
    }
    fn set_parameter(&mut self, _index: i32, _value: f32) {}
    fn get_parameter_name(&mut self, _index: i32, _text: &mut String) {}
    fn get_parameter_label(&mut self, _index: i32, _text: &mut String) {}
    fn get_parameter_display(
        &mut self,
        _index: i32,
        _text: &mut String,
        _ext_val: f32,
        _is_external: bool,
    ) {
    }
    fn process_replacing(
        &mut self,
        _inputs: [&[f32]; 2],
        outputs: [&mut [f32]; 2],
        sample_frames: i32,
    ) {
        let [o0, o1] = outputs;
        let n = sample_frames.max(0) as usize;
        o0[..n].fill(0.0);
        o1[..n].fill(0.0);
    }
}
