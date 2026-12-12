// SPDX-License-Identifier: GPL-3.0-or-later
//! String helpers for the formula interpreter: Lua number formatting (`%.14g`), a printf
//! subset for `string.format`, and a port of Lua 5.1's pattern matcher (`lstrlib.c`,
//! Copyright (C) 1994-2012 Lua.org, PUC-Rio, MIT licence) used by `find` / `match` / `gsub` /
//! `gmatch`. Part of the native replacement for Surge XT's Lua formula LFO
//! (GPL-3.0-or-later, (c) Surge Synth Team).
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Longest string a formula may build.
pub const MAX_STR: usize = 1 << 24;

#[inline]
pub fn lua_pow(x: f64, y: f64) -> f64 {
    if y == 2.0 {
        return x * x;
    }
    if y == 0.5 {
        return x.sqrt();
    }
    x.powf(y)
}

/// Lua / LuaJIT `tostring` for numbers (`"%.14g"`).
pub fn fmt_num(n: f64) -> Vec<u8> {
    if n.is_nan() {
        return b"nan".to_vec();
    }
    if n.is_infinite() {
        return if n > 0.0 {
            b"inf".to_vec()
        } else {
            b"-inf".to_vec()
        };
    }
    if n == 0.0 {
        return if n.is_sign_negative() {
            b"-0".to_vec()
        } else {
            b"0".to_vec()
        };
    }
    if n.abs() < 1e14 && n == (n as i64) as f64 {
        return format!("{}", n as i64).into_bytes();
    }
    let spec = Spec {
        prec: Some(14),
        conv: b'g',
        ..Spec::default()
    };
    fmt_float(n, &spec)
}

#[derive(Default, Clone)]
pub struct Spec {
    pub left: bool,
    pub plus: bool,
    pub space: bool,
    pub alt: bool,
    pub zero: bool,
    pub width: usize,
    pub prec: Option<usize>,
    pub conv: u8,
}

fn pad(sign: &[u8], body: &[u8], spec: &Spec, numeric: bool) -> Vec<u8> {
    let len = sign.len() + body.len();
    let mut out = Vec::with_capacity(len.max(spec.width));
    if len >= spec.width {
        out.extend_from_slice(sign);
        out.extend_from_slice(body);
    } else if spec.left {
        out.extend_from_slice(sign);
        out.extend_from_slice(body);
        out.resize(spec.width, b' ');
    } else if spec.zero && numeric {
        out.extend_from_slice(sign);
        out.resize(spec.width - body.len(), b'0');
        out.extend_from_slice(body);
    } else {
        out.resize(spec.width - len, b' ');
        out.extend_from_slice(sign);
        out.extend_from_slice(body);
    }
    out
}

fn sign_of(neg: bool, spec: &Spec) -> &'static [u8] {
    if neg {
        b"-"
    } else if spec.plus {
        b"+"
    } else if spec.space {
        b" "
    } else {
        b""
    }
}

/// Rust `{:.*e}` gives `1.5e2`; return (mantissa, exponent).
fn exp_parts(x: f64, p: usize) -> (String, i32) {
    let s = format!("{:.*e}", p, x);
    match s.find('e') {
        Some(i) => (String::from(&s[..i]), s[i + 1..].parse().unwrap_or(0)),
        None => (s, 0),
    }
}

fn exp_suffix(e: i32, upper: bool) -> String {
    let c = if upper { 'E' } else { 'e' };
    if e < 0 {
        format!("{}-{:02}", c, -e)
    } else {
        format!("{}+{:02}", c, e)
    }
}

fn strip_zeros(s: &mut String) {
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
}

/// printf `%e %f %g` (and upper-case forms) for a double.
pub fn fmt_float(x: f64, spec: &Spec) -> Vec<u8> {
    let upper = spec.conv.is_ascii_uppercase();
    let neg = x.is_sign_negative() && !x.is_nan();
    let a = x.abs();
    let sign = sign_of(neg, spec);
    if !a.is_finite() {
        let body: &[u8] = match (a.is_nan(), upper) {
            (true, false) => b"nan",
            (true, true) => b"NAN",
            (false, false) => b"inf",
            (false, true) => b"INF",
        };
        return pad(sign, body, spec, false);
    }
    let body = match spec.conv.to_ascii_lowercase() {
        b'f' => {
            let mut s = format!("{:.*}", spec.prec.unwrap_or(6), a);
            if spec.alt && !s.contains('.') {
                s.push('.');
            }
            s
        }
        b'e' => {
            let p = spec.prec.unwrap_or(6);
            let (mut m, e) = exp_parts(a, p);
            if spec.alt && !m.contains('.') {
                m.push('.');
            }
            m.push_str(&exp_suffix(e, upper));
            m
        }
        _ => {
            // %g
            let p = match spec.prec {
                Some(0) => 1,
                Some(p) => p,
                None => 6,
            };
            let (_, x_exp) = exp_parts(a, p - 1);
            if x_exp < p as i32 && x_exp >= -4 {
                let mut s = format!("{:.*}", (p as i32 - 1 - x_exp) as usize, a);
                if !spec.alt {
                    strip_zeros(&mut s);
                }
                s
            } else {
                let (mut m, e) = exp_parts(a, p - 1);
                if !spec.alt {
                    strip_zeros(&mut m);
                }
                m.push_str(&exp_suffix(e, upper));
                m
            }
        }
    };
    let body = if upper {
        body.to_ascii_uppercase()
    } else {
        body
    };
    pad(sign, body.as_bytes(), spec, true)
}

/// printf `%d %i %u %x %X %o` for an integer (LuaJIT truncates the double).
pub fn fmt_int(n: f64, spec: &Spec) -> Vec<u8> {
    let k = if n.is_nan() { 0i64 } else { n as i64 };
    let (neg, digits) = match spec.conv {
        b'x' => (false, format!("{:x}", k as u64)),
        b'X' => (false, format!("{:X}", k as u64)),
        b'o' => (false, format!("{:o}", k as u64)),
        b'u' => (false, format!("{}", k as u64)),
        _ => (k < 0, format!("{}", k.unsigned_abs())),
    };
    let mut body = digits;
    if let Some(p) = spec.prec {
        if p == 0 && k == 0 {
            body.clear();
        }
        while body.len() < p {
            body.insert(0, '0');
        }
    }
    if spec.alt && k != 0 {
        match spec.conv {
            b'x' => body.insert_str(0, "0x"),
            b'X' => body.insert_str(0, "0X"),
            b'o' => body.insert(0, '0'),
            _ => {}
        }
    }
    let mut sp = spec.clone();
    if spec.prec.is_some() {
        sp.zero = false;
    }
    let sign: &[u8] = if matches!(spec.conv, b'd' | b'i') {
        sign_of(neg, spec)
    } else {
        b""
    };
    pad(sign, body.as_bytes(), &sp, true)
}

pub fn fmt_str(s: &[u8], spec: &Spec) -> Vec<u8> {
    let s = match spec.prec {
        Some(p) if p < s.len() => &s[..p],
        _ => s,
    };
    pad(b"", s, spec, false)
}

/// Parses one `%` spec starting after the `%`; returns (spec, bytes consumed).
pub fn parse_spec(f: &[u8]) -> Result<(Spec, usize), String> {
    let mut sp = Spec::default();
    let mut i = 0;
    while i < f.len() {
        match f[i] {
            b'-' => sp.left = true,
            b'+' => sp.plus = true,
            b' ' => sp.space = true,
            b'#' => sp.alt = true,
            b'0' => sp.zero = true,
            _ => break,
        }
        i += 1;
    }
    let mut nd = 0;
    while i < f.len() && f[i].is_ascii_digit() {
        sp.width = sp.width * 10 + (f[i] - b'0') as usize;
        i += 1;
        nd += 1;
    }
    if nd > 2 {
        return Err(String::from("invalid format (width or precision too long)"));
    }
    if i < f.len() && f[i] == b'.' {
        i += 1;
        let mut p = 0;
        let mut nd = 0;
        while i < f.len() && f[i].is_ascii_digit() {
            p = p * 10 + (f[i] - b'0') as usize;
            i += 1;
            nd += 1;
        }
        if nd > 2 {
            return Err(String::from("invalid format (width or precision too long)"));
        }
        sp.prec = Some(p);
    }
    if i >= f.len() {
        return Err(String::from("invalid option '%' to 'format'"));
    }
    sp.conv = f[i];
    Ok((sp, i + 1))
}

// ------------------------------------------------------------------- pattern matching

pub const MAXCAPTURES: usize = 32;
const CAP_UNFINISHED: isize = -1;
const CAP_POSITION: isize = -2;
const MAXCCALLS: u32 = 200;

pub struct MatchState<'a> {
    pub src: &'a [u8],
    pub pat: &'a [u8],
    pub level: usize,
    pub capture: [(usize, isize); MAXCAPTURES],
    depth: u32,
}

/// A capture's value: a substring or a position.
pub enum Cap<'a> {
    Str(&'a [u8]),
    Pos(usize),
}

type MRes = Result<Option<usize>, String>;

impl<'a> MatchState<'a> {
    pub fn new(src: &'a [u8], pat: &'a [u8]) -> Self {
        MatchState {
            src,
            pat,
            level: 0,
            capture: [(0, 0); MAXCAPTURES],
            depth: 0,
        }
    }

    #[inline]
    fn p(&self, i: usize) -> u8 {
        *self.pat.get(i).unwrap_or(&0)
    }

    fn class_end(&self, mut p: usize) -> Result<usize, String> {
        let c = self.p(p);
        p += 1;
        match c {
            b'%' => {
                if p >= self.pat.len() {
                    return Err(String::from("malformed pattern (ends with '%')"));
                }
                Ok(p + 1)
            }
            b'[' => {
                if self.p(p) == b'^' {
                    p += 1;
                }
                loop {
                    if p >= self.pat.len() {
                        return Err(String::from("malformed pattern (missing ']')"));
                    }
                    let cc = self.p(p);
                    p += 1;
                    if cc == b'%' && p < self.pat.len() {
                        p += 1;
                    }
                    if self.p(p) == b']' {
                        break;
                    }
                }
                Ok(p + 1)
            }
            _ => Ok(p),
        }
    }

    fn match_bracket_class(&self, c: u8, mut p: usize, ec: usize) -> bool {
        let mut sig = true;
        if self.p(p + 1) == b'^' {
            sig = false;
            p += 1;
        }
        loop {
            p += 1;
            if p >= ec {
                break;
            }
            let pc = self.p(p);
            if pc == b'%' {
                p += 1;
                if match_class(c, self.p(p)) {
                    return sig;
                }
            } else if self.p(p + 1) == b'-' && p + 2 < ec {
                p += 2;
                if pc <= c && c <= self.p(p) {
                    return sig;
                }
            } else if pc == c {
                return sig;
            }
        }
        !sig
    }

    fn single_match(&self, s: usize, p: usize, ep: usize) -> bool {
        if s >= self.src.len() {
            return false;
        }
        let c = self.src[s];
        match self.p(p) {
            b'.' => true,
            b'%' => match_class(c, self.p(p + 1)),
            b'[' => self.match_bracket_class(c, p, ep - 1),
            pc => pc == c,
        }
    }

    pub fn do_match(&mut self, s: usize, p: usize) -> MRes {
        self.depth += 1;
        if self.depth > MAXCCALLS {
            return Err(String::from("pattern too complex"));
        }
        let r = self.match_inner(s, p);
        self.depth -= 1;
        r
    }

    fn match_inner(&mut self, mut s: usize, mut p: usize) -> MRes {
        loop {
            if p >= self.pat.len() {
                return Ok(Some(s));
            }
            match self.p(p) {
                b'(' => {
                    return if self.p(p + 1) == b')' {
                        self.start_capture(s, p + 2, CAP_POSITION)
                    } else {
                        self.start_capture(s, p + 1, CAP_UNFINISHED)
                    };
                }
                b')' => return self.end_capture(s, p + 1),
                b'$' if p + 1 == self.pat.len() => {
                    return Ok(if s == self.src.len() { Some(s) } else { None });
                }
                b'%' if self.p(p + 1) == b'b' => match self.match_balance(s, p + 2)? {
                    Some(ns) => {
                        s = ns;
                        p += 4;
                        continue;
                    }
                    None => return Ok(None),
                },
                b'%' if self.p(p + 1) == b'f' => {
                    p += 2;
                    if self.p(p) != b'[' {
                        return Err(String::from("missing '[' after '%f' in pattern"));
                    }
                    let ep = self.class_end(p)?;
                    let prev = if s == 0 { 0 } else { self.src[s - 1] };
                    let cur = *self.src.get(s).unwrap_or(&0);
                    if self.match_bracket_class(prev, p, ep - 1)
                        || !self.match_bracket_class(cur, p, ep - 1)
                    {
                        return Ok(None);
                    }
                    p = ep;
                    continue;
                }
                b'%' if self.p(p + 1).is_ascii_digit() => {
                    match self.match_capture(s, self.p(p + 1))? {
                        Some(ns) => {
                            s = ns;
                            p += 2;
                            continue;
                        }
                        None => return Ok(None),
                    }
                }
                _ => {
                    let ep = self.class_end(p)?;
                    let m = self.single_match(s, p, ep);
                    match self.p(ep) {
                        b'?' if ep < self.pat.len() => {
                            if m {
                                if let Some(r) = self.do_match(s + 1, ep + 1)? {
                                    return Ok(Some(r));
                                }
                            }
                            p = ep + 1;
                            continue;
                        }
                        b'*' if ep < self.pat.len() => return self.max_expand(s, p, ep),
                        b'+' if ep < self.pat.len() => {
                            return if m {
                                self.max_expand(s + 1, p, ep)
                            } else {
                                Ok(None)
                            };
                        }
                        b'-' if ep < self.pat.len() => return self.min_expand(s, p, ep),
                        _ => {
                            if !m {
                                return Ok(None);
                            }
                            s += 1;
                            p = ep;
                            continue;
                        }
                    }
                }
            }
        }
    }

    fn max_expand(&mut self, s: usize, p: usize, ep: usize) -> MRes {
        let mut i = 0usize;
        while self.single_match(s + i, p, ep) {
            i += 1;
        }
        loop {
            if let Some(r) = self.do_match(s + i, ep + 1)? {
                return Ok(Some(r));
            }
            if i == 0 {
                return Ok(None);
            }
            i -= 1;
        }
    }

    fn min_expand(&mut self, mut s: usize, p: usize, ep: usize) -> MRes {
        loop {
            if let Some(r) = self.do_match(s, ep + 1)? {
                return Ok(Some(r));
            }
            if self.single_match(s, p, ep) {
                s += 1;
            } else {
                return Ok(None);
            }
        }
    }

    fn start_capture(&mut self, s: usize, p: usize, what: isize) -> MRes {
        if self.level >= MAXCAPTURES {
            return Err(String::from("too many captures"));
        }
        self.capture[self.level] = (s, what);
        self.level += 1;
        let r = self.do_match(s, p)?;
        if r.is_none() {
            self.level -= 1;
        }
        Ok(r)
    }

    fn end_capture(&mut self, s: usize, p: usize) -> MRes {
        let mut l = None;
        for i in (0..self.level).rev() {
            if self.capture[i].1 == CAP_UNFINISHED {
                l = Some(i);
                break;
            }
        }
        let Some(l) = l else {
            return Err(String::from("invalid pattern capture"));
        };
        self.capture[l].1 = (s - self.capture[l].0) as isize;
        let r = self.do_match(s, p)?;
        if r.is_none() {
            self.capture[l].1 = CAP_UNFINISHED;
        }
        Ok(r)
    }

    fn match_balance(&self, s: usize, p: usize) -> MRes {
        if p + 1 >= self.pat.len() {
            return Err(String::from("unbalanced pattern"));
        }
        if s >= self.src.len() || self.src[s] != self.p(p) {
            return Ok(None);
        }
        let b = self.p(p);
        let e = self.p(p + 1);
        let mut cont = 1;
        let mut i = s + 1;
        while i < self.src.len() {
            let c = self.src[i];
            if c == e {
                cont -= 1;
                if cont == 0 {
                    return Ok(Some(i + 1));
                }
            } else if c == b {
                cont += 1;
            }
            i += 1;
        }
        Ok(None)
    }

    fn match_capture(&self, s: usize, l: u8) -> MRes {
        let l = self.check_capture(l)?;
        let (init, len) = self.capture[l];
        let len = len as usize;
        if self.src.len() - s >= len && self.src[init..init + len] == self.src[s..s + len] {
            Ok(Some(s + len))
        } else {
            Ok(None)
        }
    }

    fn check_capture(&self, l: u8) -> Result<usize, String> {
        let l = l as isize - b'1' as isize;
        if l < 0 || l as usize >= self.level || self.capture[l as usize].1 == CAP_UNFINISHED {
            return Err(String::from("invalid capture index"));
        }
        Ok(l as usize)
    }

    /// Capture `i` of a match spanning `s..e` (capture 0 is the whole match if none).
    pub fn get_capture(&self, i: usize, s: usize, e: usize) -> Result<Cap<'a>, String> {
        if i >= self.level {
            if i == 0 {
                return Ok(Cap::Str(&self.src[s..e]));
            }
            return Err(String::from("invalid capture index"));
        }
        let (init, len) = self.capture[i];
        if len == CAP_UNFINISHED {
            return Err(String::from("unfinished capture"));
        }
        if len == CAP_POSITION {
            return Ok(Cap::Pos(init + 1));
        }
        Ok(Cap::Str(&self.src[init..init + len as usize]))
    }

    pub fn ncaptures(&self, whole: bool) -> usize {
        if self.level == 0 && whole {
            1
        } else {
            self.level
        }
    }
}

fn match_class(c: u8, cl: u8) -> bool {
    let res = match cl.to_ascii_lowercase() {
        b'a' => c.is_ascii_alphabetic(),
        b'c' => c.is_ascii_control(),
        b'd' => c.is_ascii_digit(),
        b'l' => c.is_ascii_lowercase(),
        b'p' => c.is_ascii_punctuation(),
        b's' => matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c),
        b'u' => c.is_ascii_uppercase(),
        b'w' => c.is_ascii_alphanumeric(),
        b'x' => c.is_ascii_hexdigit(),
        b'z' => c == 0,
        _ => return cl == c,
    };
    if cl.is_ascii_lowercase() {
        res
    } else {
        !res
    }
}

pub fn has_specials(p: &[u8]) -> bool {
    p.iter().any(|c| b"^$*+?.([%-".contains(c))
}

pub fn find_plain(s: &[u8], p: &[u8], init: usize) -> Option<usize> {
    if p.is_empty() {
        return Some(init);
    }
    if p.len() > s.len() {
        return None;
    }
    (init..=s.len() - p.len()).find(|&i| &s[i..i + p.len()] == p)
}
