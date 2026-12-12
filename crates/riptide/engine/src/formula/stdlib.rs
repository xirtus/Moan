// SPDX-License-Identifier: GPL-3.0-or-later
//! Standard library of the formula interpreter: the parts of LuaJIT 2.1's base, `math`,
//! `string`, `table` and `bit` libraries that formula scripts can reach (Surge XT whitelists
//! these in `LuaSupport.cpp::setSurgeFunctionEnvironment`, GPL-3.0-or-later, (c) Surge Synth
//! Team). `math.random` reproduces LuaJIT's Tausworthe generator (`lib_math.c`, LuaJIT,
//! Copyright (C) 2005-2023 Mike Pall, MIT licence) so seeded sequences match.
use super::heap::*;
use super::interp::{type_name, LErr, Runtime, MAX_RESULTS};
use super::lexer::ldexp;
use super::lstr::{self, Cap, MatchState};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub type NativeFn = fn(&mut Runtime, usize, usize) -> Result<usize, LErr>;

pub struct NativeDef {
    pub name: &'static str,
    pub f: NativeFn,
}

macro_rules! natives {
    ($($id:ident = $name:expr => $f:ident),* $(,)?) => {
        #[allow(non_camel_case_types, dead_code, clippy::upper_case_acronyms)]
        #[repr(u16)]
        #[derive(Clone, Copy)]
        pub enum N { $($id,)* }
        pub static NATIVES: &[NativeDef] = &[ $(NativeDef { name: $name, f: $f },)* ];
    };
}

natives! {
    next = "next" => b_next,
    ipairs_aux = "ipairs_aux" => b_ipairs_aux,
    pairs = "pairs" => b_pairs,
    ipairs = "ipairs" => b_ipairs,
    print = "print" => b_print,
    type_ = "type" => b_type,
    tostring = "tostring" => b_tostring,
    tonumber = "tonumber" => b_tonumber,
    unpack = "unpack" => b_unpack,
    select = "select" => b_select,
    setmetatable = "setmetatable" => b_setmetatable,
    getmetatable = "getmetatable" => b_getmetatable,
    rawget = "rawget" => b_rawget,
    rawset = "rawset" => b_rawset,
    rawequal = "rawequal" => b_rawequal,
    error = "error" => b_error,
    assert = "assert" => b_assert,
    pcall = "pcall" => b_pcall,
    xpcall = "xpcall" => b_xpcall,
    abs = "abs" => m_abs,
    ceil = "ceil" => m_ceil,
    floor = "floor" => m_floor,
    sqrt = "sqrt" => m_sqrt,
    sin = "sin" => m_sin,
    cos = "cos" => m_cos,
    tan = "tan" => m_tan,
    asin = "asin" => m_asin,
    acos = "acos" => m_acos,
    atan = "atan" => m_atan,
    atan2 = "atan2" => m_atan2,
    sinh = "sinh" => m_sinh,
    cosh = "cosh" => m_cosh,
    tanh = "tanh" => m_tanh,
    exp = "exp" => m_exp,
    log = "log" => m_log,
    log10 = "log10" => m_log10,
    pow = "pow" => m_pow,
    fmod = "fmod" => m_fmod,
    modf = "modf" => m_modf,
    frexp = "frexp" => m_frexp,
    ldexp_ = "ldexp" => m_ldexp,
    deg = "deg" => m_deg,
    rad = "rad" => m_rad,
    min = "min" => m_min,
    max = "max" => m_max,
    random = "random" => m_random,
    randomseed = "randomseed" => m_randomseed,
    s_len = "len" => s_len,
    s_sub = "sub" => s_sub,
    s_upper = "upper" => s_upper,
    s_lower = "lower" => s_lower,
    s_rep = "rep" => s_rep,
    s_reverse = "reverse" => s_reverse,
    s_byte = "byte" => s_byte,
    s_char = "char" => s_char,
    s_format = "format" => s_format,
    s_find = "find" => s_find,
    s_match = "match" => s_match,
    s_gmatch = "gmatch" => s_gmatch,
    s_gmatch_aux = "gmatch_aux" => s_gmatch_aux,
    s_gsub = "gsub" => s_gsub,
    t_insert = "insert" => t_insert,
    t_remove = "remove" => t_remove,
    t_concat = "concat" => t_concat,
    t_sort = "sort" => t_sort,
    t_maxn = "maxn" => t_maxn,
    t_getn = "getn" => t_getn,
    t_foreach = "foreach" => t_foreach,
    t_foreachi = "foreachi" => t_foreachi,
    bit_tobit = "tobit" => bit_tobit,
    bit_bnot = "bnot" => bit_bnot,
    bit_band = "band" => bit_band,
    bit_bor = "bor" => bit_bor,
    bit_bxor = "bxor" => bit_bxor,
    bit_lshift = "lshift" => bit_lshift,
    bit_rshift = "rshift" => bit_rshift,
    bit_arshift = "arshift" => bit_arshift,
    bit_rol = "rol" => bit_rol,
    bit_ror = "ror" => bit_ror,
    bit_bswap = "bswap" => bit_bswap,
    bit_tohex = "tohex" => bit_tohex,
}

pub const NATIVE_NEXT: u16 = N::next as u16;
pub const NATIVE_IPAIRS_AUX: u16 = N::ipairs_aux as u16;
pub const NATIVE_PRINT: u16 = N::print as u16;

fn set_field(rt: &mut Runtime, t: TabId, k: &str, v: Value) {
    let k = rt.heap.intern(k.as_bytes());
    rt.heap.tab_mut(t).set(Value::Str(k), v);
}

/// `luaL_openlibs` for the subset we provide.
pub fn open_libs(rt: &mut Runtime) {
    let g = rt.globals;
    set_field(rt, g, "_G", Value::Table(g));
    for id in [
        N::next,
        N::pairs,
        N::ipairs,
        N::print,
        N::type_,
        N::tostring,
        N::tonumber,
        N::unpack,
        N::select,
        N::setmetatable,
        N::getmetatable,
        N::rawget,
        N::rawset,
        N::rawequal,
        N::error,
        N::assert,
        N::pcall,
        N::xpcall,
    ] {
        let name = NATIVES[id as usize].name;
        set_field(rt, g, name, Value::Native(id as u16));
    }
    let math = rt.heap.new_table();
    for id in N::abs as u16..=N::randomseed as u16 {
        set_field(rt, math, NATIVES[id as usize].name, Value::Native(id));
    }
    set_field(rt, math, "pi", Value::Num(core::f64::consts::PI));
    set_field(rt, math, "huge", Value::Num(f64::INFINITY));
    set_field(rt, g, "math", Value::Table(math));
    let string = rt.string_lib;
    for id in N::s_len as u16..=N::s_gsub as u16 {
        if id == N::s_gmatch_aux as u16 {
            continue;
        }
        set_field(rt, string, NATIVES[id as usize].name, Value::Native(id));
    }
    set_field(rt, g, "string", Value::Table(string));
    let table = rt.heap.new_table();
    for id in N::t_insert as u16..=N::t_foreachi as u16 {
        set_field(rt, table, NATIVES[id as usize].name, Value::Native(id));
    }
    set_field(rt, g, "table", Value::Table(table));
    let bit = rt.heap.new_table();
    for id in N::bit_tobit as u16..=N::bit_tohex as u16 {
        set_field(rt, bit, NATIVES[id as usize].name, Value::Native(id));
    }
    set_field(rt, g, "bit", Value::Table(bit));
}

// ------------------------------------------------------------------- helpers

#[inline]
fn arg(rt: &Runtime, base: usize, n: usize, i: usize) -> Value {
    if i < n {
        rt.stack[base + i]
    } else {
        Value::Nil
    }
}

fn arg_err(rt: &mut Runtime, i: usize, msg: &str) -> LErr {
    let name = NATIVES[rt.cur_native as usize].name;
    let m = format!("bad argument #{} to '{}' ({})", i + 1, name, msg);
    rt.rt_err(&m)
}

fn type_err(rt: &mut Runtime, base: usize, n: usize, i: usize, expected: &str) -> LErr {
    let got = if i < n {
        type_name(rt.stack[base + i])
    } else {
        "no value"
    };
    let m = format!("{} expected, got {}", expected, got);
    arg_err(rt, i, &m)
}

fn check_num(rt: &mut Runtime, base: usize, n: usize, i: usize) -> Result<f64, LErr> {
    match rt.to_number(arg(rt, base, n, i)) {
        Some(x) => Ok(x),
        None => Err(type_err(rt, base, n, i, "number")),
    }
}

fn to_int(x: f64) -> i64 {
    if x.is_nan() {
        0
    } else {
        x as i64
    }
}

fn check_int(rt: &mut Runtime, base: usize, n: usize, i: usize) -> Result<i64, LErr> {
    Ok(to_int(check_num(rt, base, n, i)?))
}

fn opt_int(rt: &mut Runtime, base: usize, n: usize, i: usize, def: i64) -> Result<i64, LErr> {
    if arg(rt, base, n, i).is_nil() {
        Ok(def)
    } else {
        check_int(rt, base, n, i)
    }
}

fn check_table(rt: &mut Runtime, base: usize, n: usize, i: usize) -> Result<TabId, LErr> {
    match arg(rt, base, n, i) {
        Value::Table(t) => Ok(t),
        _ => Err(type_err(rt, base, n, i, "table")),
    }
}

/// `luaL_checklstring`: strings, or numbers converted.
fn check_str(rt: &mut Runtime, base: usize, n: usize, i: usize) -> Result<StrId, LErr> {
    match arg(rt, base, n, i) {
        Value::Str(s) => Ok(s),
        v @ Value::Num(_) => rt.tostr_val(v),
        _ => Err(type_err(rt, base, n, i, "string")),
    }
}

fn check_bytes(rt: &mut Runtime, base: usize, n: usize, i: usize) -> Result<Vec<u8>, LErr> {
    let s = check_str(rt, base, n, i)?;
    Ok(rt.heap.str(s).to_vec())
}

fn ret(rt: &mut Runtime, base: usize, vals: &[Value]) -> Result<usize, LErr> {
    rt.stack.truncate(base);
    rt.stack.extend_from_slice(vals);
    Ok(vals.len())
}

fn ret_num(rt: &mut Runtime, base: usize, x: f64) -> Result<usize, LErr> {
    ret(rt, base, &[Value::Num(x)])
}

fn ret_str(rt: &mut Runtime, base: usize, s: &[u8]) -> Result<usize, LErr> {
    let id = rt.heap.intern(s);
    ret(rt, base, &[Value::Str(id)])
}

/// `next(t, k)` over the array part then the hash part.
pub fn table_next(rt: &mut Runtime, t: TabId, k: Value) -> Result<Option<(Value, Value)>, LErr> {
    let tab = rt.heap.tab(t);
    let alen = tab.arr.len();
    let mut start_arr = 0usize; // next array index (0-based) to inspect
    let mut start_map = 0usize;
    let mut in_map = false;
    match k {
        Value::Nil => {}
        Value::Num(n) if n >= 1.0 && n <= alen as f64 && n == (n as usize) as f64 => {
            start_arr = n as usize
        }
        _ => {
            let kk = match k {
                Value::Num(n) if n == 0.0 => Value::Num(0.0),
                k => k,
            };
            let mut found = None;
            for i in 0..tab.map.keys.len() {
                let key = tab.map.keys[i];
                if !key.is_nil()
                    && match (key, kk) {
                        (Value::Num(a), Value::Num(b)) => a.to_bits() == b.to_bits(),
                        (a, b) => a.raw_eq(b),
                    }
                {
                    found = Some(i);
                    break;
                }
            }
            match found {
                Some(i) => {
                    in_map = true;
                    start_map = i + 1;
                }
                None => return Err(rt.rt_err("invalid key to 'next'")),
            }
        }
    }
    let tab = rt.heap.tab(t);
    if !in_map {
        let mut i = start_arr;
        while i < alen {
            let v = tab.arr[i];
            if !v.is_nil() {
                return Ok(Some((Value::Num((i + 1) as f64), v)));
            }
            i += 1;
        }
    }
    Ok(tab.map.next_from(start_map).map(|(_, k, v)| (k, v)))
}

// ------------------------------------------------------------------- base

fn b_next(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let k = arg(rt, base, n, 1);
    match table_next(rt, t, k)? {
        Some((k, v)) => ret(rt, base, &[k, v]),
        None => ret(rt, base, &[Value::Nil]),
    }
}

fn b_ipairs_aux(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let i = check_num(rt, base, n, 1)? + 1.0;
    let v = rt.heap.tab(t).get(Value::Num(i));
    if v.is_nil() {
        ret(rt, base, &[Value::Nil])
    } else {
        ret(rt, base, &[Value::Num(i), v])
    }
}

fn b_pairs(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    ret(
        rt,
        base,
        &[Value::Native(NATIVE_NEXT), Value::Table(t), Value::Nil],
    )
}

fn b_ipairs(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    ret(
        rt,
        base,
        &[
            Value::Native(NATIVE_IPAIRS_AUX),
            Value::Table(t),
            Value::Num(0.0),
        ],
    )
}

/// The formula sandbox `print` (`lua_sandboxPrint`): validates its arguments; output is
/// discarded (no console on the audio thread).
fn b_print(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    for i in 0..n {
        if !matches!(
            rt.stack[base + i],
            Value::Nil | Value::Bool(_) | Value::Num(_) | Value::Str(_)
        ) {
            return Err(rt.rt_err("Error: print() only accepts strings, numbers, booleans or nil."));
        }
    }
    ret(rt, base, &[])
}

fn b_type(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    if n == 0 {
        return Err(arg_err(rt, 0, "value expected"));
    }
    let s = type_name(rt.stack[base]);
    ret_str(rt, base, s.as_bytes())
}

fn b_tostring(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    if n == 0 {
        return Err(arg_err(rt, 0, "value expected"));
    }
    let s = rt.tostr_val(rt.stack[base])?;
    ret(rt, base, &[Value::Str(s)])
}

fn b_tonumber(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let v = arg(rt, base, n, 0);
    let b = arg(rt, base, n, 1);
    if b.is_nil() || matches!(b, Value::Num(x) if x == 10.0) {
        let r = rt.to_number(v);
        return ret(rt, base, &[r.map(Value::Num).unwrap_or(Value::Nil)]);
    }
    let radix = check_int(rt, base, n, 1)?;
    if !(2..=36).contains(&radix) {
        return Err(arg_err(rt, 1, "base out of range"));
    }
    let s = check_bytes(rt, base, n, 0)?;
    let t: &[u8] = {
        let mut a = 0;
        let mut e = s.len();
        while a < e && s[a].is_ascii_whitespace() {
            a += 1;
        }
        while e > a && s[e - 1].is_ascii_whitespace() {
            e -= 1;
        }
        &s[a..e]
    };
    let (neg, t) = match t.first() {
        Some(b'-') => (true, &t[1..]),
        _ => (false, t),
    };
    let mut acc: f64 = 0.0;
    let mut ok = !t.is_empty();
    for &c in t {
        let d = match c {
            b'0'..=b'9' => (c - b'0') as i64,
            b'a'..=b'z' => (c - b'a' + 10) as i64,
            b'A'..=b'Z' => (c - b'A' + 10) as i64,
            _ => 99,
        };
        if d >= radix {
            ok = false;
            break;
        }
        acc = acc * radix as f64 + d as f64;
    }
    let r = if ok {
        Value::Num(if neg { -acc } else { acc })
    } else {
        Value::Nil
    };
    ret(rt, base, &[r])
}

fn b_unpack(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let i = opt_int(rt, base, n, 1, 1)?;
    let len = rt.heap.tab(t).len() as i64;
    let j = opt_int(rt, base, n, 2, len)?;
    if i > j {
        return ret(rt, base, &[]);
    }
    if j - i >= MAX_RESULTS as i64 {
        return Err(rt.rt_err("too many results to unpack"));
    }
    let vals: Vec<Value> = (i..=j).map(|k| rt.heap.tab(t).get_int(k)).collect();
    ret(rt, base, &vals)
}

fn b_select(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    if let Value::Str(s) = arg(rt, base, n, 0) {
        if rt.heap.str(s) == b"#" {
            return ret_num(rt, base, (n.max(1) - 1) as f64);
        }
    }
    let i = check_int(rt, base, n, 0)?;
    let count = n as i64 - 1;
    let start = if i < 0 {
        if -i > count {
            return Err(arg_err(rt, 0, "index out of range"));
        }
        count + i
    } else if i == 0 {
        return Err(arg_err(rt, 0, "index out of range"));
    } else {
        (i - 1).min(count)
    };
    let vals: Vec<Value> = rt.stack[base + 1 + start as usize..base + n].to_vec();
    ret(rt, base, &vals)
}

fn b_setmetatable(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let m = match arg(rt, base, n, 1) {
        Value::Nil => None,
        Value::Table(m) => Some(m),
        _ => return Err(type_err(rt, base, n, 1, "nil or table")),
    };
    if let Some(old) = rt.heap.tab(t).meta {
        if !rt
            .heap
            .tab(old)
            .map
            .get(Value::Str(rt.names.metatable))
            .is_nil()
        {
            return Err(rt.rt_err("cannot change a protected metatable"));
        }
    }
    rt.heap.tab_mut(t).meta = m;
    ret(rt, base, &[Value::Table(t)])
}

fn b_getmetatable(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let v = arg(rt, base, n, 0);
    let r = match v {
        Value::Table(t) => match rt.heap.tab(t).meta {
            Some(m) => {
                let p = rt.heap.tab(m).map.get(Value::Str(rt.names.metatable));
                if p.is_nil() {
                    Value::Table(m)
                } else {
                    p
                }
            }
            None => Value::Nil,
        },
        _ => Value::Nil,
    };
    ret(rt, base, &[r])
}

fn b_rawget(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let v = rt.heap.tab(t).get(arg(rt, base, n, 1));
    ret(rt, base, &[v])
}

fn b_rawset(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let (k, v) = (arg(rt, base, n, 1), arg(rt, base, n, 2));
    rt.rawset(t, k, v)?;
    ret(rt, base, &[Value::Table(t)])
}

fn b_rawequal(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let r = arg(rt, base, n, 0).raw_eq(arg(rt, base, n, 1));
    ret(rt, base, &[Value::Bool(r)])
}

fn b_error(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let v = arg(rt, base, n, 0);
    let level = opt_int(rt, base, n, 1, 1)?;
    if let Value::Str(s) = v {
        if level > 0 {
            let w = rt.where_(level as usize);
            let mut b = w.into_bytes();
            b.extend_from_slice(rt.heap.str(s));
            let id = rt.heap.intern(&b);
            return Err(LErr::Val(Value::Str(id)));
        }
    }
    Err(LErr::Val(v))
}

fn b_assert(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let v = arg(rt, base, n, 0);
    if v.truthy() {
        let vals: Vec<Value> = rt.stack[base..base + n].to_vec();
        return ret(rt, base, &vals);
    }
    if n == 0 {
        return Err(type_err(rt, base, n, 0, "value"));
    }
    match arg(rt, base, n, 1) {
        Value::Nil => Err(rt.rt_err("assertion failed!")),
        m => Err(LErr::Val(m)),
    }
}

fn b_pcall(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    if n == 0 {
        return Err(arg_err(rt, 0, "value expected"));
    }
    let f = rt.stack[base];
    match rt.call_value(f, base + 1, n - 1) {
        Ok(k) => {
            rt.stack[base] = Value::Bool(true);
            Ok(k + 1)
        }
        Err(LErr::Val(e)) => ret(rt, base, &[Value::Bool(false), e]),
        Err(f) => Err(f),
    }
}

fn b_xpcall(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    if n < 2 {
        return Err(type_err(rt, base, n, 1, "value"));
    }
    let f = rt.stack[base];
    let h = rt.stack[base + 1];
    let extra: Vec<Value> = rt.stack[base + 2..base + n].to_vec();
    rt.stack.truncate(base + 1);
    rt.stack.extend_from_slice(&extra);
    match rt.call_value(f, base + 1, extra.len()) {
        Ok(k) => {
            rt.stack[base] = Value::Bool(true);
            Ok(k + 1)
        }
        Err(LErr::Val(e)) => {
            rt.stack.truncate(base);
            let r = rt.call1(h, &[e])?;
            ret(rt, base, &[Value::Bool(false), r])
        }
        Err(f) => Err(f),
    }
}

// ------------------------------------------------------------------- math

macro_rules! math1 {
    ($name:ident, |$x:ident| $e:expr) => {
        fn $name(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
            let $x = check_num(rt, base, n, 0)?;
            ret_num(rt, base, $e)
        }
    };
}

#[cfg(feature = "std")]
mod fx {
    pub fn asin(x: f64) -> f64 {
        x.asin()
    }
    pub fn acos(x: f64) -> f64 {
        x.acos()
    }
    pub fn sinh(x: f64) -> f64 {
        x.sinh()
    }
    pub fn cosh(x: f64) -> f64 {
        x.cosh()
    }
}

#[cfg(not(feature = "std"))]
mod fx {
    use symp_riptide_core::util::*;
    pub fn asin(x: f64) -> f64 {
        if !(-1.0..=1.0).contains(&x) {
            return f64::NAN;
        }
        x.atan2((1.0 - x * x).sqrt())
    }
    pub fn acos(x: f64) -> f64 {
        if !(-1.0..=1.0).contains(&x) {
            return f64::NAN;
        }
        (1.0 - x * x).sqrt().atan2(x)
    }
    pub fn sinh(x: f64) -> f64 {
        0.5 * (x.exp() - (-x).exp())
    }
    pub fn cosh(x: f64) -> f64 {
        0.5 * (x.exp() + (-x).exp())
    }
}

math1!(m_abs, |x| x.abs());
math1!(m_ceil, |x| x.ceil());
math1!(m_floor, |x| x.floor());
math1!(m_sqrt, |x| x.sqrt());
math1!(m_sin, |x| x.sin());
math1!(m_cos, |x| x.cos());
math1!(m_tan, |x| x.tan());
math1!(m_asin, |x| fx::asin(x));
math1!(m_acos, |x| fx::acos(x));
math1!(m_sinh, |x| fx::sinh(x));
math1!(m_cosh, |x| fx::cosh(x));
math1!(m_tanh, |x| x.tanh());
math1!(m_exp, |x| x.exp());
math1!(m_log10, |x| x.log10());
math1!(m_deg, |x| x * (180.0 / core::f64::consts::PI));
math1!(m_rad, |x| x * (core::f64::consts::PI / 180.0));

fn m_atan(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let y = check_num(rt, base, n, 0)?;
    // LuaJIT's math.atan takes one argument; a second is accepted as atan2 (5.3 style)
    if !arg(rt, base, n, 1).is_nil() {
        let x = check_num(rt, base, n, 1)?;
        return ret_num(rt, base, y.atan2(x));
    }
    ret_num(rt, base, y.atan())
}

fn m_atan2(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let y = check_num(rt, base, n, 0)?;
    let x = check_num(rt, base, n, 1)?;
    ret_num(rt, base, y.atan2(x))
}

fn m_log(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let x = check_num(rt, base, n, 0)?;
    if arg(rt, base, n, 1).is_nil() {
        return ret_num(rt, base, x.ln());
    }
    let b = check_num(rt, base, n, 1)?;
    let r = if b == 2.0 {
        x.log2()
    } else if b == 10.0 {
        x.log10()
    } else {
        x.ln() / b.ln()
    };
    ret_num(rt, base, r)
}

fn m_pow(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let x = check_num(rt, base, n, 0)?;
    let y = check_num(rt, base, n, 1)?;
    ret_num(rt, base, x.powf(y))
}

fn m_fmod(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let x = check_num(rt, base, n, 0)?;
    let y = check_num(rt, base, n, 1)?;
    ret_num(rt, base, x % y)
}

fn m_modf(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let x = check_num(rt, base, n, 0)?;
    let ip = if x.is_infinite() { x } else { x.trunc() };
    let fp = if x.is_infinite() { 0.0 } else { x - ip };
    ret(rt, base, &[Value::Num(ip), Value::Num(fp)])
}

fn m_frexp(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let x = check_num(rt, base, n, 0)?;
    if x == 0.0 || !x.is_finite() {
        return ret(rt, base, &[Value::Num(x), Value::Num(0.0)]);
    }
    let mut m = x;
    let mut e = 0i32;
    // normalise subnormals
    if m.abs() < f64::MIN_POSITIVE {
        m *= ldexp(1.0, 64);
        e -= 64;
    }
    let bits = m.to_bits();
    let ex = ((bits >> 52) & 0x7ff) as i32;
    e += ex - 1022;
    let mb = (bits & !(0x7ffu64 << 52)) | (1022u64 << 52);
    ret(
        rt,
        base,
        &[Value::Num(f64::from_bits(mb)), Value::Num(e as f64)],
    )
}

fn m_ldexp(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let x = check_num(rt, base, n, 0)?;
    let e = check_int(rt, base, n, 1)?;
    ret_num(rt, base, ldexp(x, e.clamp(-100_000, 100_000) as i32))
}

fn m_min(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let mut a = check_num(rt, base, n, 0)?;
    for i in 1..n {
        let b = check_num(rt, base, n, i)?;
        if b < a {
            a = b;
        }
    }
    ret_num(rt, base, a)
}

fn m_max(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let mut a = check_num(rt, base, n, 0)?;
    for i in 1..n {
        let b = check_num(rt, base, n, i)?;
        if b > a {
            a = b;
        }
    }
    ret_num(rt, base, a)
}

/// LuaJIT `lj_math_random_step` (Tausworthe 223).
fn random_step(rs: &mut [u64; 4]) -> u64 {
    let mut r: u64 = 0;
    let mut gen = |i: usize, k: u32, q: u32, s: u32| {
        let mut z = rs[i];
        z = (((z << q) ^ z) >> (k - s)) ^ ((z & (u64::MAX << (64 - k))) << s);
        r ^= z;
        rs[i] = z;
    };
    gen(0, 63, 31, 18);
    gen(1, 58, 19, 28);
    gen(2, 55, 24, 7);
    gen(3, 47, 21, 8);
    (r & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000
}

/// LuaJIT `random_seed`. The C source computes `d * pi + e` unfused on x86-64 builds, while
/// clang on arm64 contracts it into an FMA, so seeded sequences differ between those LuaJIT
/// builds. We use the portable unfused form (matches x86-64 builds on every platform).
pub fn random_seed(rs: &mut [u64; 4], mut d: f64) {
    let mut r: u32 = 0x1109_0601;
    for g in rs.iter_mut() {
        let m: u64 = 1u64 << (r & 255);
        r >>= 8;
        d = d * 3.141_592_653_589_793_238_46 + 2.718_281_828_459_045_235_4;
        let mut u = d.to_bits();
        if u < m {
            u += m;
        }
        *g = u;
    }
    for _ in 0..10 {
        random_step(rs);
    }
}

fn m_random(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let u = random_step(&mut rt.rng);
    let mut d = f64::from_bits(u) - 1.0;
    if n > 0 {
        let r1 = check_num(rt, base, n, 0)?;
        if n == 1 || arg(rt, base, n, 1).is_nil() {
            d = (d * r1).floor() + 1.0;
        } else {
            let r2 = check_num(rt, base, n, 1)?;
            d = (d * (r2 - r1 + 1.0)).floor() + r1;
        }
    }
    ret_num(rt, base, d)
}

fn m_randomseed(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let s = check_num(rt, base, n, 0)?;
    random_seed(&mut rt.rng, s);
    ret(rt, base, &[])
}

// ------------------------------------------------------------------- string

fn posrelat(pos: i64, len: usize) -> i64 {
    if pos < 0 {
        (len as i64 + pos + 1).max(0)
    } else {
        pos
    }
}

fn s_len(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let s = check_str(rt, base, n, 0)?;
    let l = rt.heap.str(s).len();
    ret_num(rt, base, l as f64)
}

fn s_sub(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let s = check_str(rt, base, n, 0)?;
    let i = opt_int(rt, base, n, 1, 1)?;
    let j = opt_int(rt, base, n, 2, -1)?;
    let b = rt.heap.str(s);
    let l = b.len();
    let st = posrelat(i, l).max(1);
    let en = posrelat(j, l).min(l as i64);
    if st <= en {
        let sub = b[(st - 1) as usize..en as usize].to_vec();
        ret_str(rt, base, &sub)
    } else {
        ret_str(rt, base, b"")
    }
}

fn s_upper(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let b = check_bytes(rt, base, n, 0)?.to_ascii_uppercase();
    ret_str(rt, base, &b)
}

fn s_lower(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let b = check_bytes(rt, base, n, 0)?.to_ascii_lowercase();
    ret_str(rt, base, &b)
}

fn s_rep(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let b = check_bytes(rt, base, n, 0)?;
    let k = check_int(rt, base, n, 1)?;
    let sep = if arg(rt, base, n, 2).is_nil() {
        Vec::new()
    } else {
        check_bytes(rt, base, n, 2)?
    };
    if k <= 0 {
        return ret_str(rt, base, b"");
    }
    let total = (b.len() + sep.len()).saturating_mul(k as usize);
    if total > lstr::MAX_STR {
        return Err(rt.rt_err("resulting string too large"));
    }
    let mut out = Vec::with_capacity(total);
    for i in 0..k {
        if i > 0 {
            out.extend_from_slice(&sep);
        }
        out.extend_from_slice(&b);
    }
    ret_str(rt, base, &out)
}

fn s_reverse(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let mut b = check_bytes(rt, base, n, 0)?;
    b.reverse();
    ret_str(rt, base, &b)
}

fn s_byte(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let b = check_bytes(rt, base, n, 0)?;
    let i = opt_int(rt, base, n, 1, 1)?;
    let st = posrelat(i, b.len());
    let j = opt_int(rt, base, n, 2, st)?;
    let en = posrelat(j, b.len()).min(b.len() as i64);
    let st = st.max(1);
    if st > en {
        return ret(rt, base, &[]);
    }
    let vals: Vec<Value> = b[(st - 1) as usize..en as usize]
        .iter()
        .map(|&c| Value::Num(c as f64))
        .collect();
    ret(rt, base, &vals)
}

fn s_char(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let c = check_int(rt, base, n, i)?;
        if !(0..=255).contains(&c) {
            return Err(arg_err(rt, i, "invalid value"));
        }
        out.push(c as u8);
    }
    ret_str(rt, base, &out)
}

fn s_format(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let f = check_bytes(rt, base, n, 0)?;
    let mut out: Vec<u8> = Vec::with_capacity(f.len() + 16);
    let mut ai = 1;
    let mut i = 0;
    while i < f.len() {
        let c = f[i];
        if c != b'%' {
            out.push(c);
            i += 1;
            continue;
        }
        if f.get(i + 1) == Some(&b'%') {
            out.push(b'%');
            i += 2;
            continue;
        }
        let (spec, used) = match lstr::parse_spec(&f[i + 1..]) {
            Ok(x) => x,
            Err(e) => return Err(rt.rt_err(&e)),
        };
        i += 1 + used;
        if ai >= n && spec.conv != b'%' {
            return Err(type_err(
                rt,
                base,
                n,
                ai,
                if spec.conv == b's' {
                    "string"
                } else {
                    "number"
                },
            ));
        }
        match spec.conv {
            b'd' | b'i' | b'u' | b'x' | b'X' | b'o' => {
                let x = check_num(rt, base, n, ai)?;
                out.extend_from_slice(&lstr::fmt_int(x, &spec));
            }
            b'c' => {
                let x = check_int(rt, base, n, ai)?;
                out.extend_from_slice(&lstr::fmt_str(&[x as u8], &spec));
            }
            b'e' | b'E' | b'f' | b'F' | b'g' | b'G' | b'a' | b'A' => {
                let x = check_num(rt, base, n, ai)?;
                let mut sp = spec.clone();
                if matches!(sp.conv, b'a' | b'A') {
                    sp.conv = if sp.conv == b'a' { b'e' } else { b'E' };
                }
                out.extend_from_slice(&lstr::fmt_float(x, &sp));
            }
            b's' => {
                let v = rt.stack[base + ai];
                let s = rt.tostr_val(v)?;
                let b = rt.heap.str(s).to_vec();
                out.extend_from_slice(&lstr::fmt_str(&b, &spec));
            }
            b'q' => {
                let b = check_bytes(rt, base, n, ai)?;
                out.push(b'"');
                for &ch in &b {
                    match ch {
                        b'"' | b'\\' | b'\n' => {
                            out.push(b'\\');
                            out.push(ch);
                        }
                        b'\r' => out.extend_from_slice(b"\\r"),
                        0 => out.extend_from_slice(b"\\000"),
                        _ => out.push(ch),
                    }
                }
                out.push(b'"');
            }
            other => {
                let m = format!("invalid option '%{}' to 'format'", other as char);
                return Err(rt.rt_err(&m));
            }
        }
        ai += 1;
        if out.len() > lstr::MAX_STR {
            return Err(rt.rt_err("resulting string too large"));
        }
    }
    ret_str(rt, base, &out)
}

fn cap_value(rt: &mut Runtime, c: Cap) -> Value {
    match c {
        Cap::Str(s) => Value::Str(rt.heap.intern(s)),
        Cap::Pos(p) => Value::Num(p as f64),
    }
}

fn push_captures(
    rt: &mut Runtime,
    ms: &MatchState,
    s: usize,
    e: usize,
    whole: bool,
    out: &mut Vec<Value>,
) -> Result<(), LErr> {
    let n = ms.ncaptures(whole);
    for i in 0..n {
        match ms.get_capture(i, s, e) {
            Ok(c) => {
                let v = cap_value(rt, c);
                out.push(v);
            }
            Err(m) => return Err(rt.rt_err(&m)),
        }
    }
    Ok(())
}

fn str_find_aux(rt: &mut Runtime, base: usize, n: usize, find: bool) -> Result<usize, LErr> {
    let s = check_bytes(rt, base, n, 0)?;
    let p = check_bytes(rt, base, n, 1)?;
    let init = posrelat(opt_int(rt, base, n, 2, 1)?, s.len()) - 1;
    let init = if init < 0 {
        0
    } else if init as usize > s.len() {
        s.len()
    } else {
        init as usize
    };
    let plain = arg(rt, base, n, 3).truthy();
    if find && (plain || !lstr::has_specials(&p)) {
        return match lstr::find_plain(&s, &p, init) {
            Some(i) => ret(
                rt,
                base,
                &[Value::Num((i + 1) as f64), Value::Num((i + p.len()) as f64)],
            ),
            None => ret(rt, base, &[Value::Nil]),
        };
    }
    let anchor = p.first() == Some(&b'^');
    let pat = if anchor { &p[1..] } else { &p[..] };
    let mut ms = MatchState::new(&s, pat);
    let mut st = init;
    loop {
        ms.level = 0;
        let r = match ms.do_match(st, 0) {
            Ok(r) => r,
            Err(m) => return Err(rt.rt_err(&m)),
        };
        if let Some(e) = r {
            let mut out = Vec::new();
            if find {
                out.push(Value::Num((st + 1) as f64));
                out.push(Value::Num(e as f64));
                push_captures(rt, &ms, st, e, false, &mut out)?;
            } else {
                push_captures(rt, &ms, st, e, true, &mut out)?;
            }
            return ret(rt, base, &out);
        }
        st += 1;
        if st > s.len() || anchor {
            break;
        }
    }
    ret(rt, base, &[Value::Nil])
}

fn s_find(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    str_find_aux(rt, base, n, true)
}

fn s_match(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    str_find_aux(rt, base, n, false)
}

/// `gmatch` returns (iterator, state, nil); the state table holds {s, p, pos}. Works in generic
/// `for` loops (the only way formula scripts use it).
fn s_gmatch(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let s = check_str(rt, base, n, 0)?;
    let p = check_str(rt, base, n, 1)?;
    let t = rt.heap.new_table();
    let tab = rt.heap.tab_mut(t);
    tab.set(Value::Num(1.0), Value::Str(s));
    tab.set(Value::Num(2.0), Value::Str(p));
    tab.set(Value::Num(3.0), Value::Num(0.0));
    ret(
        rt,
        base,
        &[
            Value::Native(N::s_gmatch_aux as u16),
            Value::Table(t),
            Value::Nil,
        ],
    )
}

fn s_gmatch_aux(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let (sv, pv, pos) = {
        let tab = rt.heap.tab(t);
        (tab.get_int(1), tab.get_int(2), tab.get_int(3))
    };
    let (Value::Str(s), Value::Str(p), Value::Num(pos)) = (sv, pv, pos) else {
        return ret(rt, base, &[Value::Nil]);
    };
    let src = rt.heap.str(s).to_vec();
    let pat = rt.heap.str(p).to_vec();
    let mut ms = MatchState::new(&src, &pat);
    let mut st = pos as usize;
    while st <= src.len() {
        ms.level = 0;
        let r = match ms.do_match(st, 0) {
            Ok(r) => r,
            Err(m) => return Err(rt.rt_err(&m)),
        };
        if let Some(e) = r {
            let np = if e == st { e + 1 } else { e };
            rt.heap
                .tab_mut(t)
                .set(Value::Num(3.0), Value::Num(np as f64));
            let mut out = Vec::new();
            push_captures(rt, &ms, st, e, true, &mut out)?;
            return ret(rt, base, &out);
        }
        st += 1;
    }
    ret(rt, base, &[Value::Nil])
}

fn s_gsub(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let src = check_bytes(rt, base, n, 0)?;
    let p = check_bytes(rt, base, n, 1)?;
    let repl = arg(rt, base, n, 2);
    let repl_str = match repl {
        Value::Num(_) | Value::Str(_) => {
            let s = rt.tostr_val(repl)?;
            Some(rt.heap.str(s).to_vec())
        }
        Value::Table(_) | Value::Func(_) | Value::Native(_) => None,
        _ => return Err(type_err(rt, base, n, 2, "string/function/table")),
    };
    let max_s = opt_int(rt, base, n, 3, src.len() as i64 + 1)?;
    let anchor = p.first() == Some(&b'^');
    let pat = if anchor { &p[1..] } else { &p[..] };
    let mut ms = MatchState::new(&src, pat);
    let mut out: Vec<u8> = Vec::with_capacity(src.len());
    let mut s = 0usize;
    let mut count = 0i64;
    while count < max_s {
        ms.level = 0;
        let e = match ms.do_match(s, 0) {
            Ok(r) => r,
            Err(m) => return Err(rt.rt_err(&m)),
        };
        if let Some(e) = e {
            count += 1;
            // add_value
            match &repl_str {
                Some(r) => {
                    let mut i = 0;
                    while i < r.len() {
                        let c = r[i];
                        if c != b'%' {
                            out.push(c);
                        } else {
                            i += 1;
                            let d = *r.get(i).unwrap_or(&0);
                            if !d.is_ascii_digit() {
                                out.push(d);
                            } else if d == b'0' {
                                out.extend_from_slice(&src[s..e]);
                            } else {
                                match ms.get_capture((d - b'1') as usize, s, e) {
                                    Ok(Cap::Str(x)) => out.extend_from_slice(x),
                                    Ok(Cap::Pos(p)) => {
                                        out.extend_from_slice(&lstr::fmt_num(p as f64))
                                    }
                                    Err(m) => return Err(rt.rt_err(&m)),
                                }
                            }
                        }
                        i += 1;
                    }
                }
                None => {
                    let first = match ms.get_capture(0, s, e) {
                        Ok(c) => cap_value(rt, c),
                        Err(m) => return Err(rt.rt_err(&m)),
                    };
                    let v = match repl {
                        Value::Table(_) => rt.index(repl, first)?,
                        _ => {
                            let mut caps = Vec::new();
                            push_captures(rt, &ms, s, e, true, &mut caps)?;
                            rt.call1(repl, &caps)?
                        }
                    };
                    match v {
                        Value::Nil | Value::Bool(false) => out.extend_from_slice(&src[s..e]),
                        Value::Str(_) | Value::Num(_) => {
                            let id = rt.tostr_val(v)?;
                            out.extend_from_slice(rt.heap.str(id));
                        }
                        other => {
                            let m = format!("invalid replacement value (a {})", type_name(other));
                            return Err(rt.rt_err(&m));
                        }
                    }
                }
            }
            if out.len() > lstr::MAX_STR {
                return Err(rt.rt_err("resulting string too large"));
            }
            if e > s {
                s = e;
            } else if s < src.len() {
                out.push(src[s]);
                s += 1;
            } else {
                break;
            }
        } else if s < src.len() {
            out.push(src[s]);
            s += 1;
        } else {
            break;
        }
        if anchor {
            break;
        }
    }
    if s < src.len() {
        out.extend_from_slice(&src[s..]);
    }
    let id = rt.heap.intern(&out);
    ret(rt, base, &[Value::Str(id), Value::Num(count as f64)])
}

// ------------------------------------------------------------------- table

fn t_insert(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let e = rt.heap.tab(t).len() as i64 + 1;
    match n {
        2 => {
            let v = rt.stack[base + 1];
            rt.rawset(t, Value::Num(e as f64), v)?;
        }
        3 => {
            let pos = check_int(rt, base, n, 1)?;
            let v = rt.stack[base + 2];
            let mut i = e;
            while i > pos {
                let x = rt.heap.tab(t).get_int(i - 1);
                rt.rawset(t, Value::Num(i as f64), x)?;
                i -= 1;
            }
            rt.rawset(t, Value::Num(pos as f64), v)?;
        }
        _ => return Err(rt.rt_err("wrong number of arguments to 'insert'")),
    }
    ret(rt, base, &[])
}

fn t_remove(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let e = rt.heap.tab(t).len() as i64;
    let pos = opt_int(rt, base, n, 1, e)?;
    if e == 0 {
        return ret(rt, base, &[]);
    }
    let v = rt.heap.tab(t).get_int(pos);
    let mut p = pos;
    while p < e {
        let x = rt.heap.tab(t).get_int(p + 1);
        rt.rawset(t, Value::Num(p as f64), x)?;
        p += 1;
    }
    rt.rawset(t, Value::Num(p as f64), Value::Nil)?;
    ret(rt, base, &[v])
}

fn t_concat(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let sep = if arg(rt, base, n, 1).is_nil() {
        Vec::new()
    } else {
        check_bytes(rt, base, n, 1)?
    };
    let i = opt_int(rt, base, n, 2, 1)?;
    let len = rt.heap.tab(t).len() as i64;
    let j = opt_int(rt, base, n, 3, len)?;
    let mut out = Vec::new();
    let mut k = i;
    while k <= j {
        let v = rt.heap.tab(t).get_int(k);
        match v {
            Value::Str(_) | Value::Num(_) => {
                let s = rt.tostr_val(v)?;
                out.extend_from_slice(rt.heap.str(s));
            }
            _ => {
                let m = format!("invalid value (at index {}) in table for 'concat'", k);
                return Err(rt.rt_err(&m));
            }
        }
        if k < j {
            out.extend_from_slice(&sep);
        }
        if out.len() > lstr::MAX_STR {
            return Err(rt.rt_err("resulting string too large"));
        }
        k += 1;
    }
    ret_str(rt, base, &out)
}

fn sort_lt(rt: &mut Runtime, comp: Value, a: Value, b: Value) -> Result<bool, LErr> {
    if comp.is_nil() {
        rt.less_than(a, b, false)
    } else {
        Ok(rt.call1(comp, &[a, b])?.truthy())
    }
}

/// Port of Lua 5.1's `auxsort` (`ltablib.c`) over a 1-based view of `a`.
fn auxsort(
    rt: &mut Runtime,
    a: &mut [Value],
    comp: Value,
    mut l: i64,
    mut u: i64,
) -> Result<(), LErr> {
    let get = |a: &[Value], i: i64| -> Value {
        if i >= 1 && (i as usize) <= a.len() {
            a[i as usize - 1]
        } else {
            Value::Nil
        }
    };
    let swap = |a: &mut [Value], i: i64, j: i64| a.swap(i as usize - 1, j as usize - 1);
    while l < u {
        if sort_lt(rt, comp, get(a, u), get(a, l))? {
            swap(a, l, u);
        }
        if u - l == 1 {
            break;
        }
        let mut i = (l + u) / 2;
        if sort_lt(rt, comp, get(a, i), get(a, l))? {
            swap(a, i, l);
        } else if sort_lt(rt, comp, get(a, u), get(a, i))? {
            swap(a, i, u);
        }
        if u - l == 2 {
            break;
        }
        let p = get(a, i);
        swap(a, i, u - 1);
        i = l;
        let mut j = u - 1;
        loop {
            loop {
                i += 1;
                if !sort_lt(rt, comp, get(a, i), p)? {
                    break;
                }
                if i > u {
                    return Err(rt.rt_err("invalid order function for sorting"));
                }
            }
            loop {
                j -= 1;
                if !sort_lt(rt, comp, p, get(a, j))? {
                    break;
                }
                if j < l {
                    return Err(rt.rt_err("invalid order function for sorting"));
                }
            }
            if j < i {
                break;
            }
            swap(a, i, j);
        }
        swap(a, u - 1, i);
        if i - l < u - i {
            j = l;
            i -= 1;
            l = i + 2;
        } else {
            j = i + 1;
            i = u;
            u = j - 2;
        }
        auxsort(rt, a, comp, j, i)?;
    }
    Ok(())
}

fn t_sort(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let comp = arg(rt, base, n, 1);
    if !matches!(comp, Value::Nil | Value::Func(_) | Value::Native(_)) {
        return Err(type_err(rt, base, n, 1, "function"));
    }
    let len = rt.heap.tab(t).len();
    let mut a: Vec<Value> = (1..=len as i64)
        .map(|i| rt.heap.tab(t).get_int(i))
        .collect();
    auxsort(rt, &mut a, comp, 1, len as i64)?;
    for (i, v) in a.into_iter().enumerate() {
        rt.rawset(t, Value::Num((i + 1) as f64), v)?;
    }
    ret(rt, base, &[])
}

fn t_maxn(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let tab = rt.heap.tab(t);
    let mut m = tab.arr.len() as f64;
    for (k, v) in tab.map.keys.iter().zip(tab.map.vals.iter()) {
        if let (Value::Num(x), false) = (*k, v.is_nil()) {
            if x > m {
                m = x;
            }
        }
    }
    ret_num(rt, base, m)
}

fn t_getn(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let l = rt.heap.tab(t).len();
    ret_num(rt, base, l as f64)
}

fn t_foreach(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let f = arg(rt, base, n, 1);
    let mut k = Value::Nil;
    while let Some((nk, v)) = table_next(rt, t, k)? {
        let r = rt.call1(f, &[nk, v])?;
        if !r.is_nil() {
            return ret(rt, base, &[r]);
        }
        k = nk;
    }
    ret(rt, base, &[])
}

fn t_foreachi(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let t = check_table(rt, base, n, 0)?;
    let f = arg(rt, base, n, 1);
    let len = rt.heap.tab(t).len();
    for i in 1..=len as i64 {
        let v = rt.heap.tab(t).get_int(i);
        let r = rt.call1(f, &[Value::Num(i as f64), v])?;
        if !r.is_nil() {
            return ret(rt, base, &[r]);
        }
    }
    ret(rt, base, &[])
}

// ------------------------------------------------------------------- bit (LuaJIT)

/// `lj_num2bit`: round to nearest, then wrap to 32 bits.
fn tobit(x: f64) -> i32 {
    let t = x + 6_755_399_441_055_744.0;
    t.to_bits() as u32 as i32
}

fn check_bit(rt: &mut Runtime, base: usize, n: usize, i: usize) -> Result<i32, LErr> {
    Ok(tobit(check_num(rt, base, n, i)?))
}

fn ret_bit(rt: &mut Runtime, base: usize, x: i32) -> Result<usize, LErr> {
    ret_num(rt, base, x as f64)
}

fn bit_tobit(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let x = check_bit(rt, base, n, 0)?;
    ret_bit(rt, base, x)
}

fn bit_bnot(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let x = check_bit(rt, base, n, 0)?;
    ret_bit(rt, base, !x)
}

fn bit_fold(
    rt: &mut Runtime,
    base: usize,
    n: usize,
    f: fn(i32, i32) -> i32,
) -> Result<usize, LErr> {
    let mut a = check_bit(rt, base, n, 0)?;
    for i in 1..n {
        let b = check_bit(rt, base, n, i)?;
        a = f(a, b);
    }
    ret_bit(rt, base, a)
}

fn bit_band(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    bit_fold(rt, base, n, |a, b| a & b)
}

fn bit_bor(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    bit_fold(rt, base, n, |a, b| a | b)
}

fn bit_bxor(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    bit_fold(rt, base, n, |a, b| a ^ b)
}

fn bit_shift(
    rt: &mut Runtime,
    base: usize,
    n: usize,
    f: fn(i32, u32) -> i32,
) -> Result<usize, LErr> {
    let x = check_bit(rt, base, n, 0)?;
    let s = (check_bit(rt, base, n, 1)? & 31) as u32;
    ret_bit(rt, base, f(x, s))
}

fn bit_lshift(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    bit_shift(rt, base, n, |x, s| ((x as u32) << s) as i32)
}

fn bit_rshift(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    bit_shift(rt, base, n, |x, s| ((x as u32) >> s) as i32)
}

fn bit_arshift(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    bit_shift(rt, base, n, |x, s| x >> s)
}

fn bit_rol(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    bit_shift(rt, base, n, |x, s| (x as u32).rotate_left(s) as i32)
}

fn bit_ror(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    bit_shift(rt, base, n, |x, s| (x as u32).rotate_right(s) as i32)
}

fn bit_bswap(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let x = check_bit(rt, base, n, 0)?;
    ret_bit(rt, base, x.swap_bytes())
}

fn bit_tohex(rt: &mut Runtime, base: usize, n: usize) -> Result<usize, LErr> {
    let x = check_bit(rt, base, n, 0)? as u32;
    let mut k = if arg(rt, base, n, 1).is_nil() {
        8
    } else {
        check_bit(rt, base, n, 1)?
    };
    let upper = k < 0;
    if upper {
        k = -k;
    }
    let k = k.clamp(1, 8) as usize;
    let s = if upper {
        format!("{:08X}", x)
    } else {
        format!("{:08x}", x)
    };
    let s = String::from(&s[8 - k..]);
    ret_str(rt, base, s.as_bytes())
}
