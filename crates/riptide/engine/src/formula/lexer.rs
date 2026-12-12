// SPDX-License-Identifier: GPL-3.0-or-later
//! Lexer for the Lua 5.1 / LuaJIT dialect that formula modulators are written in (the language
//! Surge XT's formula LFO hosts; Surge XT is GPL-3.0-or-later, (c) Surge Synth Team).
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Name(String),
    Str(Vec<u8>),
    Num(f64),
    // keywords
    And,
    Break,
    Do,
    Else,
    Elseif,
    End,
    False,
    For,
    Function,
    Goto,
    If,
    In,
    Local,
    Nil,
    Not,
    Or,
    Repeat,
    Return,
    Then,
    True,
    Until,
    While,
    // symbols
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Hash,
    Eq,
    Ne,
    Le,
    Ge,
    Lt,
    Gt,
    Assign,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    DColon,
    Semi,
    Colon,
    Comma,
    Dot,
    Concat,
    Dots,
    Eof,
}

pub struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    pub line: u32,
}

fn keyword(s: &str) -> Option<Tok> {
    Some(match s {
        "and" => Tok::And,
        "break" => Tok::Break,
        "do" => Tok::Do,
        "else" => Tok::Else,
        "elseif" => Tok::Elseif,
        "end" => Tok::End,
        "false" => Tok::False,
        "for" => Tok::For,
        "function" => Tok::Function,
        "goto" => Tok::Goto,
        "if" => Tok::If,
        "in" => Tok::In,
        "local" => Tok::Local,
        "nil" => Tok::Nil,
        "not" => Tok::Not,
        "or" => Tok::Or,
        "repeat" => Tok::Repeat,
        "return" => Tok::Return,
        "then" => Tok::Then,
        "true" => Tok::True,
        "until" => Tok::Until,
        "while" => Tok::While,
        _ => return None,
    })
}

/// Parse a Lua numeric literal or numeric string (`lua_str2number` rules: decimal with optional
/// exponent, or hexadecimal with optional fraction / binary exponent). Surrounding whitespace is
/// allowed. Returns None if the whole string isn't a number.
pub fn str_to_number(s: &[u8]) -> Option<f64> {
    let is_ws = |c: u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c);
    let mut a = 0;
    let mut b = s.len();
    while a < b && is_ws(s[a]) {
        a += 1;
    }
    while b > a && is_ws(s[b - 1]) {
        b -= 1;
    }
    let t = &s[a..b];
    if t.is_empty() {
        return None;
    }
    let (neg, body) = match t[0] {
        b'-' => (true, &t[1..]),
        b'+' => (false, &t[1..]),
        _ => (false, t),
    };
    if body.len() > 2 && body[0] == b'0' && (body[1] == b'x' || body[1] == b'X') {
        let v = parse_hex(&body[2..])?;
        return Some(if neg { -v } else { v });
    }
    // decimal: validate charset strictly (Rust's parser accepts "inf"/"nan" which Lua doesn't)
    let mut i = 0;
    let mut digits = 0;
    while i < body.len() && body[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < body.len() && body[i] == b'.' {
        i += 1;
        while i < body.len() && body[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if i < body.len() && (body[i] == b'e' || body[i] == b'E') {
        i += 1;
        if i < body.len() && (body[i] == b'+' || body[i] == b'-') {
            i += 1;
        }
        let st = i;
        while i < body.len() && body[i].is_ascii_digit() {
            i += 1;
        }
        if i == st {
            return None;
        }
    }
    if i != body.len() {
        return None;
    }
    let st = core::str::from_utf8(body).ok()?;
    // Rust rejects "5." and ".5"? It accepts both; guard anyway.
    let v: f64 = match st.parse() {
        Ok(v) => v,
        Err(_) => {
            let mut owned = String::from(st);
            if owned.ends_with('.') {
                owned.push('0');
            }
            if owned.starts_with('.') {
                owned.insert(0, '0');
            }
            owned.parse().ok()?
        }
    };
    Some(if neg { -v } else { v })
}

fn hexval(c: u8) -> Option<u32> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as u32),
        b'a'..=b'f' => Some((c - b'a' + 10) as u32),
        b'A'..=b'F' => Some((c - b'A' + 10) as u32),
        _ => None,
    }
}

fn parse_hex(s: &[u8]) -> Option<f64> {
    let mut v = 0.0f64;
    let mut i = 0;
    let mut any = false;
    let mut exp: i32 = 0;
    while i < s.len() {
        match hexval(s[i]) {
            Some(d) => {
                v = v * 16.0 + d as f64;
                any = true;
                i += 1;
            }
            None => break,
        }
    }
    if i < s.len() && s[i] == b'.' {
        i += 1;
        while i < s.len() {
            match hexval(s[i]) {
                Some(d) => {
                    v = v * 16.0 + d as f64;
                    exp -= 4;
                    any = true;
                    i += 1;
                }
                None => break,
            }
        }
    }
    if !any {
        return None;
    }
    if i < s.len() && (s[i] == b'p' || s[i] == b'P') {
        i += 1;
        let mut eneg = false;
        if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
            eneg = s[i] == b'-';
            i += 1;
        }
        let st = i;
        let mut e: i32 = 0;
        while i < s.len() && s[i].is_ascii_digit() {
            e = e.saturating_mul(10).saturating_add((s[i] - b'0') as i32);
            i += 1;
        }
        if i == st {
            return None;
        }
        exp = exp.saturating_add(if eneg { -e } else { e });
    }
    if i != s.len() {
        return None;
    }
    Some(ldexp(v, exp))
}

pub fn ldexp(mut x: f64, mut e: i32) -> f64 {
    while e > 0 {
        let k = e.min(1000);
        x *= pow2(k);
        e -= k;
    }
    while e < 0 {
        let k = (-e).min(1000);
        x /= pow2(k);
        e += k;
    }
    x
}

fn pow2(k: i32) -> f64 {
    // k in 0..=1000
    if k <= 1023 {
        f64::from_bits(((k + 1023) as u64) << 52)
    } else {
        f64::INFINITY
    }
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        let mut l = Lexer {
            src: src.as_bytes(),
            pos: 0,
            line: 1,
        };
        // skip a leading '#' line (shebang), as luaL_loadbuffer does not, but harmless
        if l.src.first() == Some(&b'#') {
            while l.pos < l.src.len() && l.src[l.pos] != b'\n' {
                l.pos += 1;
            }
        }
        l
    }

    fn peek(&self, o: usize) -> u8 {
        *self.src.get(self.pos + o).unwrap_or(&0)
    }

    fn err(&self, msg: &str) -> String {
        format!("[string \"lua-script\"]:{}: {}", self.line, msg)
    }

    fn newline(&mut self) {
        // handles \n, \r, \r\n, \n\r as one line break
        let c = self.peek(0);
        self.pos += 1;
        let d = self.peek(0);
        if (d == b'\n' || d == b'\r') && d != c {
            self.pos += 1;
        }
        self.line += 1;
    }

    /// Returns the level of a long bracket `[==[` at pos (pos at '['), or None.
    fn long_bracket_level(&self) -> Option<usize> {
        let mut i = 1;
        while self.peek(i) == b'=' {
            i += 1;
        }
        if self.peek(i) == b'[' {
            Some(i - 1)
        } else {
            None
        }
    }

    fn read_long_string(&mut self, level: usize) -> Result<Vec<u8>, String> {
        // pos at first '['
        self.pos += level + 2;
        // skip first newline
        if self.peek(0) == b'\n' || self.peek(0) == b'\r' {
            self.newline();
        }
        let mut out = Vec::new();
        loop {
            if self.pos >= self.src.len() {
                return Err(self.err("unfinished long string/comment near '<eof>'"));
            }
            let c = self.src[self.pos];
            if c == b']' {
                let mut i = 1;
                while self.peek(i) == b'=' {
                    i += 1;
                }
                if i - 1 == level && self.peek(i) == b']' {
                    self.pos += level + 2;
                    return Ok(out);
                }
                out.push(c);
                self.pos += 1;
            } else if c == b'\n' || c == b'\r' {
                out.push(b'\n');
                self.newline();
            } else {
                out.push(c);
                self.pos += 1;
            }
        }
    }

    fn read_string(&mut self, q: u8) -> Result<Vec<u8>, String> {
        self.pos += 1;
        let mut out = Vec::new();
        loop {
            if self.pos >= self.src.len() {
                return Err(self.err("unfinished string near '<eof>'"));
            }
            let c = self.src[self.pos];
            if c == q {
                self.pos += 1;
                return Ok(out);
            }
            match c {
                b'\n' | b'\r' => return Err(self.err("unfinished string")),
                b'\\' => {
                    self.pos += 1;
                    let e = self.peek(0);
                    match e {
                        b'n' => {
                            out.push(b'\n');
                            self.pos += 1
                        }
                        b't' => {
                            out.push(b'\t');
                            self.pos += 1
                        }
                        b'r' => {
                            out.push(b'\r');
                            self.pos += 1
                        }
                        b'a' => {
                            out.push(7);
                            self.pos += 1
                        }
                        b'b' => {
                            out.push(8);
                            self.pos += 1
                        }
                        b'f' => {
                            out.push(12);
                            self.pos += 1
                        }
                        b'v' => {
                            out.push(11);
                            self.pos += 1
                        }
                        b'\\' | b'"' | b'\'' => {
                            out.push(e);
                            self.pos += 1
                        }
                        b'\n' | b'\r' => {
                            out.push(b'\n');
                            self.newline();
                        }
                        b'x' => {
                            let a = hexval(self.peek(1));
                            let b = hexval(self.peek(2));
                            match (a, b) {
                                (Some(a), Some(b)) => {
                                    out.push((a * 16 + b) as u8);
                                    self.pos += 3;
                                }
                                _ => return Err(self.err("invalid escape sequence")),
                            }
                        }
                        b'z' => {
                            self.pos += 1;
                            while self.pos < self.src.len()
                                && (self.src[self.pos] as char).is_ascii_whitespace()
                            {
                                if self.src[self.pos] == b'\n' || self.src[self.pos] == b'\r' {
                                    self.newline();
                                } else {
                                    self.pos += 1;
                                }
                            }
                        }
                        b'u' => {
                            if self.peek(1) != b'{' {
                                return Err(self.err("invalid escape sequence"));
                            }
                            self.pos += 2;
                            let mut cp: u32 = 0;
                            let mut n = 0;
                            while let Some(d) = hexval(self.peek(0)) {
                                cp = cp.saturating_mul(16).saturating_add(d);
                                self.pos += 1;
                                n += 1;
                            }
                            if n == 0 || self.peek(0) != b'}' || cp > 0x7FFF_FFFF {
                                return Err(self.err("invalid escape sequence"));
                            }
                            self.pos += 1;
                            match char::from_u32(cp) {
                                Some(ch) => {
                                    let mut buf = [0u8; 4];
                                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                                }
                                None => return Err(self.err("invalid escape sequence")),
                            }
                        }
                        b'0'..=b'9' => {
                            let mut v: u32 = 0;
                            let mut n = 0;
                            while n < 3 && self.peek(0).is_ascii_digit() {
                                v = v * 10 + (self.peek(0) - b'0') as u32;
                                self.pos += 1;
                                n += 1;
                            }
                            if v > 255 {
                                return Err(self.err("escape sequence too large"));
                            }
                            out.push(v as u8);
                        }
                        _ => return Err(self.err("invalid escape sequence")),
                    }
                }
                _ => {
                    out.push(c);
                    self.pos += 1;
                }
            }
        }
    }

    fn read_number(&mut self) -> Result<Tok, String> {
        let st = self.pos;
        if self.peek(0) == b'0' && (self.peek(1) == b'x' || self.peek(1) == b'X') {
            self.pos += 2;
            loop {
                let c = self.peek(0);
                if c.is_ascii_hexdigit() || c == b'.' {
                    self.pos += 1;
                } else if (c == b'p' || c == b'P') && (self.peek(1) == b'+' || self.peek(1) == b'-')
                {
                    self.pos += 2;
                } else if c == b'p' || c == b'P' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        } else {
            loop {
                let c = self.peek(0);
                if c.is_ascii_digit() || c == b'.' {
                    self.pos += 1;
                } else if (c == b'e' || c == b'E') && (self.peek(1) == b'+' || self.peek(1) == b'-')
                {
                    self.pos += 2;
                } else if c == b'e' || c == b'E' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        // LuaJIT: trailing alnum makes it malformed
        while self.peek(0).is_ascii_alphanumeric() || self.peek(0) == b'_' {
            self.pos += 1;
        }
        let text = &self.src[st..self.pos];
        match str_to_number(text) {
            Some(v) => Ok(Tok::Num(v)),
            None => Err(self.err(&format!(
                "malformed number near '{}'",
                String::from_utf8_lossy(text)
            ))),
        }
    }

    pub fn next_token(&mut self) -> Result<Tok, String> {
        loop {
            if self.pos >= self.src.len() {
                return Ok(Tok::Eof);
            }
            let c = self.src[self.pos];
            match c {
                b'\n' | b'\r' => self.newline(),
                b' ' | b'\t' | 0x0b | 0x0c => self.pos += 1,
                b'-' => {
                    if self.peek(1) != b'-' {
                        self.pos += 1;
                        return Ok(Tok::Minus);
                    }
                    self.pos += 2;
                    if self.peek(0) == b'[' {
                        if let Some(level) = self.long_bracket_level() {
                            self.read_long_string(level)?;
                            continue;
                        }
                    }
                    while self.pos < self.src.len()
                        && self.src[self.pos] != b'\n'
                        && self.src[self.pos] != b'\r'
                    {
                        self.pos += 1;
                    }
                }
                b'[' => {
                    if let Some(level) = self.long_bracket_level() {
                        let s = self.read_long_string(level)?;
                        return Ok(Tok::Str(s));
                    }
                    self.pos += 1;
                    return Ok(Tok::LBracket);
                }
                b'=' => {
                    if self.peek(1) == b'=' {
                        self.pos += 2;
                        return Ok(Tok::Eq);
                    }
                    self.pos += 1;
                    return Ok(Tok::Assign);
                }
                b'<' => {
                    if self.peek(1) == b'=' {
                        self.pos += 2;
                        return Ok(Tok::Le);
                    }
                    self.pos += 1;
                    return Ok(Tok::Lt);
                }
                b'>' => {
                    if self.peek(1) == b'=' {
                        self.pos += 2;
                        return Ok(Tok::Ge);
                    }
                    self.pos += 1;
                    return Ok(Tok::Gt);
                }
                b'~' => {
                    if self.peek(1) == b'=' {
                        self.pos += 2;
                        return Ok(Tok::Ne);
                    }
                    return Err(self.err("unexpected symbol near '~'"));
                }
                b':' => {
                    if self.peek(1) == b':' {
                        self.pos += 2;
                        return Ok(Tok::DColon);
                    }
                    self.pos += 1;
                    return Ok(Tok::Colon);
                }
                b'"' | b'\'' => {
                    let s = self.read_string(c)?;
                    return Ok(Tok::Str(s));
                }
                b'.' => {
                    if self.peek(1) == b'.' {
                        if self.peek(2) == b'.' {
                            self.pos += 3;
                            return Ok(Tok::Dots);
                        }
                        self.pos += 2;
                        return Ok(Tok::Concat);
                    }
                    if self.peek(1).is_ascii_digit() {
                        return self.read_number();
                    }
                    self.pos += 1;
                    return Ok(Tok::Dot);
                }
                b'0'..=b'9' => return self.read_number(),
                _ if c.is_ascii_alphabetic() || c == b'_' => {
                    let st = self.pos;
                    while self.peek(0).is_ascii_alphanumeric() || self.peek(0) == b'_' {
                        self.pos += 1;
                    }
                    // identifiers are ASCII here, so this is valid UTF-8
                    let s = core::str::from_utf8(&self.src[st..self.pos]).unwrap_or("_");
                    return Ok(keyword(s).unwrap_or_else(|| Tok::Name(String::from(s))));
                }
                _ => {
                    self.pos += 1;
                    let t = match c {
                        b'+' => Tok::Plus,
                        b'*' => Tok::Star,
                        b'/' => Tok::Slash,
                        b'%' => Tok::Percent,
                        b'^' => Tok::Caret,
                        b'#' => Tok::Hash,
                        b'(' => Tok::LParen,
                        b')' => Tok::RParen,
                        b'{' => Tok::LBrace,
                        b'}' => Tok::RBrace,
                        b']' => Tok::RBracket,
                        b';' => Tok::Semi,
                        b',' => Tok::Comma,
                        _ => {
                            return Err(
                                self.err(&format!("unexpected symbol near '{}'", c as char))
                            );
                        }
                    };
                    return Ok(t);
                }
            }
        }
    }
}
