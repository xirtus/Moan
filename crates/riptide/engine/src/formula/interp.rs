// SPDX-License-Identifier: GPL-3.0-or-later
//! Tree-walking evaluator for formula programs: one [`Runtime`] plays the role of the single
//! Lua state Surge XT keeps per thread kind (`FormulaModulationHelper.cpp`, GPL-3.0-or-later,
//! (c) Surge Synth Team). Semantics follow Lua 5.1 / LuaJIT 2.1, the dialect Surge runs
//! formula scripts in: doubles only, 1-based tables, metatables with `__index` & co., the
//! `bit` library, `math.log(x, base)`, and per-function environments (`setfenv`).
use super::ast::*;
use super::heap::*;
use super::lstr;
use super::stdlib;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Statements / loop iterations / calls allowed in one top-level call before it is aborted.
pub const MAX_STEPS: u64 = 20_000_000;
/// Nested Lua calls allowed (keeps the Rust stack bounded).
pub const MAX_DEPTH: u32 = 100;
/// Values a single call may return / unpack.
pub const MAX_RESULTS: usize = 8000;

pub enum LErr {
    /// A Lua error value (catchable by `pcall`).
    Val(Value),
    /// Not catchable: execution budget exhausted.
    Fatal(String),
}

pub struct LoadedChunk {
    pub ast: Arc<ChunkAst>,
    pub strs: Arc<[StrId]>,
}

macro_rules! names {
    ($($field:ident = $s:expr),* $(,)?) => {
        pub struct Names { $(pub $field: StrId,)* }
        impl Names {
            fn new(h: &mut Heap) -> Self { Names { $($field: h.intern($s.as_bytes()),)* } }
            pub fn all(&self) -> Vec<StrId> { vec![$(self.$field,)*] }
        }
    };
}

names! {
    index = "__index", newindex = "__newindex", call = "__call", add = "__add", sub = "__sub",
    mul = "__mul", div = "__div", mod_ = "__mod", pow = "__pow", unm = "__unm",
    concat = "__concat", eq = "__eq", lt = "__lt", le = "__le", len = "__len",
    tostring = "__tostring", metatable = "__metatable", n = "n",
    // state fields
    macros = "macros", subscriptions = "subscriptions", samplerate = "samplerate",
    block_size = "block_size", delay = "delay", attack = "attack", hold = "hold", decay = "decay",
    sustain = "sustain", release = "release", rate = "rate", startphase = "startphase",
    deform = "deform", amplitude = "amplitude", tempo = "tempo", songpos = "songpos",
    is_playing = "is_playing", pb_range_up = "pb_range_up", pb_range_dn = "pb_range_dn",
    mpe_bendrange = "mpe_bendrange", channel = "channel", key = "key", velocity = "velocity",
    voice_id = "voice_id", tuned_key = "tuned_key", released = "released",
    voice_count = "voice_count", poly_limit = "poly_limit", scene_mode = "scene_mode",
    play_mode = "play_mode", split_point = "split_point", lfo_id = "lfo_id",
    mpe_enabled = "mpe_enabled", is_voice = "is_voice", is_rendering_to_ui = "is_rendering_to_ui",
    clamp_output = "clamp_output", use_amplitude = "use_amplitude", use_envelope = "use_envelope",
    use_rate = "use_rate", retrigger_aeg = "retrigger_AEG", retrigger_feg = "retrigger_FEG",
    intphase = "intphase", cycle = "cycle", phase = "phase", pb = "pb", chan_at = "chan_at",
    cc_mw = "cc_mw", cc_breath = "cc_breath", cc_expr = "cc_expr", cc_sus = "cc_sus",
    lowest_key = "lowest_key", highest_key = "highest_key", latest_key = "latest_key",
    rel_velocity = "rel_velocity", poly_at = "poly_at", mpe_bend = "mpe_bend",
    mpe_timbre = "mpe_timbre", mpe_pressure = "mpe_pressure", output = "output",
    labels = "labels", process = "process", init = "init", surge = "surge", shared = "shared",
}

pub struct Frame<'p> {
    pub ast: &'p ChunkAst,
    pub proto: &'p Proto,
    pub strs: &'p [StrId],
    pub base: usize,
    pub fnid: FnId,
    pub chunk: u32,
    pub env: TabId,
    pub varargs: Vec<Value>,
}

enum Flow {
    Normal,
    Break,
    Return(usize, usize),
}

pub struct Runtime {
    pub heap: Heap,
    pub chunks: Vec<Option<LoadedChunk>>,
    pub stack: Vec<Value>,
    pub globals: TabId,
    pub string_lib: TabId,
    pub shared: TabId,
    pub names: Names,
    pub rng: [u64; 4],
    /// Registry of values kept alive for the host (evaluator states, entry points).
    pub roots: Vec<Value>,
    root_free: Vec<usize>,
    steps: u64,
    depth: u32,
    pub line: u32,
    pub cur_chunk: u32,
    line_stack: Vec<(u32, u32)>,
    /// Native currently executing (for argument error messages).
    pub cur_native: u16,
}

pub fn type_name(v: Value) -> &'static str {
    match v {
        Value::Nil => "nil",
        Value::Bool(_) => "boolean",
        Value::Num(_) => "number",
        Value::Str(_) => "string",
        Value::Table(_) => "table",
        Value::Func(_) | Value::Native(_) => "function",
        Value::Cell(_) => "userdata",
    }
}

impl Runtime {
    /// A fresh state with the standard libraries, the `shared` table and the formula prelude
    /// (`surge` global) loaded, like Surge's `luaL_openlibs` + `loadSurgePrelude`.
    pub fn new() -> Self {
        let mut heap = Heap::new();
        let names = Names::new(&mut heap);
        let globals = heap.new_table();
        let string_lib = heap.new_table();
        let shared = heap.new_table();
        let mut rt = Runtime {
            heap,
            chunks: Vec::new(),
            stack: Vec::with_capacity(256),
            globals,
            string_lib,
            shared,
            names,
            rng: [0; 4],
            roots: Vec::new(),
            root_free: Vec::new(),
            steps: 0,
            depth: 0,
            line: 0,
            cur_chunk: 0,
            line_stack: Vec::new(),
            cur_native: 0,
        };
        stdlib::random_seed(&mut rt.rng, 0.0);
        stdlib::open_libs(&mut rt);
        let shared_k = Value::Str(rt.names.shared);
        rt.heap.tab_mut(globals).set(shared_k, Value::Table(shared));
        // The prelude: a chunk returning the `surge` table.
        match super::parser::parse(super::PRELUDE, "prelude") {
            Ok(ast) => {
                if let Ok((_, Some(v))) = rt.load_chunk(Arc::new(ast)) {
                    let k = Value::Str(rt.names.surge);
                    rt.heap.tab_mut(globals).set(k, v);
                }
            }
            Err(_) => debug_assert!(false, "prelude parses"),
        }
        rt
    }

    // ---------------------------------------------------------------- registry & GC

    pub fn add_root(&mut self, v: Value) -> usize {
        match self.root_free.pop() {
            Some(i) => {
                self.roots[i] = v;
                i
            }
            None => {
                self.roots.push(v);
                self.roots.len() - 1
            }
        }
    }

    pub fn set_root(&mut self, i: usize, v: Value) {
        self.roots[i] = v;
    }

    pub fn remove_root(&mut self, i: usize) {
        if i < self.roots.len() {
            self.roots[i] = Value::Nil;
            self.root_free.push(i);
        }
    }

    pub fn collect_garbage(&mut self) {
        let mut roots = Vec::with_capacity(self.roots.len() + 4);
        roots.push(Value::Table(self.globals));
        roots.push(Value::Table(self.string_lib));
        roots.push(Value::Table(self.shared));
        roots.extend(self.roots.iter().copied().filter(|v| !v.is_nil()));
        let mut pinned = self.names.all();
        for c in self.chunks.iter().flatten() {
            pinned.extend_from_slice(&c.strs);
        }
        self.heap.collect(&roots, &pinned);
    }

    /// Collect if enough has been allocated since the last collection.
    pub fn maybe_collect(&mut self) {
        if self.heap.allocs > 2048 + self.heap.live {
            self.collect_garbage();
        }
    }

    // ---------------------------------------------------------------- loading

    /// Interns the chunk's strings, runs its main function with the global environment and
    /// returns (chunk index, first return value).
    pub fn load_chunk(&mut self, ast: Arc<ChunkAst>) -> Result<(u32, Option<Value>), String> {
        let strs: Vec<StrId> = ast.strings.iter().map(|s| self.heap.intern(s)).collect();
        let lc = LoadedChunk {
            ast,
            strs: strs.into(),
        };
        let idx = match self.chunks.iter().position(|c| c.is_none()) {
            Some(i) => {
                self.chunks[i] = Some(lc);
                i
            }
            None => {
                self.chunks.push(Some(lc));
                self.chunks.len() - 1
            }
        } as u32;
        let main = self.heap.new_closure(Closure {
            chunk: idx,
            proto: 0,
            upvals: Vec::new(),
            env: self.globals,
        });
        match self.call_top(Value::Func(main), &[]) {
            Ok(v) => Ok((idx, v)),
            Err(e) => {
                self.chunks[idx as usize] = None;
                Err(e)
            }
        }
    }

    pub fn unload_chunk(&mut self, idx: u32) {
        if let Some(c) = self.chunks.get_mut(idx as usize) {
            *c = None;
        }
    }

    /// Protected top-level call (`lua_pcall`): returns the first result, or the error text.
    pub fn call_top(&mut self, f: Value, args: &[Value]) -> Result<Option<Value>, String> {
        self.steps = 0;
        self.depth = 0;
        self.line_stack.clear();
        let base = self.stack.len();
        self.stack.extend_from_slice(args);
        let r = self.call_value(f, base, args.len());
        let out = match r {
            Ok(n) => Ok(if n > 0 { Some(self.stack[base]) } else { None }),
            Err(LErr::Val(v)) => Err(match v {
                Value::Str(s) => String::from_utf8_lossy(self.heap.str(s)).into_owned(),
                Value::Num(n) => String::from_utf8_lossy(&lstr::fmt_num(n)).into_owned(),
                _ => String::from("Lua error: value is nil!"),
            }),
            Err(LErr::Fatal(m)) => Err(m),
        };
        self.stack.truncate(base);
        out
    }

    // ---------------------------------------------------------------- errors

    pub fn where_(&self, level: usize) -> String {
        let (chunk, line) = if level <= 1 {
            (self.cur_chunk, self.line)
        } else {
            match self.line_stack.len().checked_sub(level - 1) {
                Some(i) => self.line_stack[i],
                None => return String::new(),
            }
        };
        let name = self
            .chunks
            .get(chunk as usize)
            .and_then(|c| c.as_ref())
            .map(|c| c.ast.name)
            .unwrap_or("?");
        format!("[string \"{}\"]:{}: ", name, line)
    }

    pub fn err_str(&mut self, msg: &str) -> LErr {
        let s = self.heap.intern(msg.as_bytes());
        LErr::Val(Value::Str(s))
    }

    /// Runtime error with position prefix.
    pub fn rt_err(&mut self, msg: &str) -> LErr {
        let full = format!("{}{}", self.where_(1), msg);
        self.err_str(&full)
    }

    fn describe(&self, e: &Expr, fr: &Frame) -> Option<String> {
        let name = |k: K| String::from_utf8_lossy(&fr.ast.strings[k as usize]).into_owned();
        match e {
            Expr::Global(k) => Some(format!("global '{}'", name(*k))),
            Expr::Local(s) => Some(format!(
                "local '{}'",
                name(fr.proto.local_names[*s as usize])
            )),
            Expr::Upval(i) => Some(format!(
                "upvalue '{}'",
                name(fr.proto.upval_names[*i as usize])
            )),
            Expr::Field(_, k) => Some(format!("field '{}'", name(*k))),
            Expr::Method(_, k, _) => Some(format!("method '{}'", name(*k))),
            Expr::Str(_) | Expr::Num(_) => None,
            _ => None,
        }
    }

    fn op_err(&mut self, what: &str, v: Value, d: Option<String>) -> LErr {
        let m = match d {
            Some(d) => format!("attempt to {} {} (a {} value)", what, d, type_name(v)),
            None => format!("attempt to {} a {} value", what, type_name(v)),
        };
        self.rt_err(&m)
    }

    #[inline]
    fn tick(&mut self) -> Result<(), LErr> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return Err(LErr::Fatal(format!(
                "{}formula exceeded its execution budget (infinite loop?)",
                self.where_(1)
            )));
        }
        if self.heap.oom {
            self.heap.oom = false;
            return Err(self.rt_err("not enough memory"));
        }
        Ok(())
    }

    // ---------------------------------------------------------------- helpers

    pub fn tostr_val(&mut self, v: Value) -> Result<StrId, LErr> {
        Ok(match v {
            Value::Str(s) => s,
            Value::Num(n) => {
                let b = lstr::fmt_num(n);
                self.heap.intern(&b)
            }
            _ => {
                if let Some(h) = self.get_metamethod(v, self.names.tostring) {
                    let r = self.call1(h, &[v])?;
                    return match r {
                        Value::Str(s) => Ok(s),
                        Value::Num(_) => self.tostr_val(r),
                        _ => Err(self.rt_err("'__tostring' must return a string")),
                    };
                }
                let s = match v {
                    Value::Nil => String::from("nil"),
                    Value::Bool(b) => String::from(if b { "true" } else { "false" }),
                    Value::Table(t) => format!(
                        "table: 0x{:08x}",
                        0x1000_0000u32.wrapping_add(t.wrapping_mul(64))
                    ),
                    Value::Func(f) => format!(
                        "function: 0x{:08x}",
                        0x2000_0000u32.wrapping_add(f.wrapping_mul(64))
                    ),
                    Value::Native(f) => format!("function: builtin#{}", f),
                    _ => String::from("userdata"),
                };
                self.heap.intern(s.as_bytes())
            }
        })
    }

    pub fn to_number(&self, v: Value) -> Option<f64> {
        match v {
            Value::Num(n) => Some(n),
            Value::Str(s) => super::lexer::str_to_number(self.heap.str(s)),
            _ => None,
        }
    }

    pub fn get_metamethod(&self, v: Value, name: StrId) -> Option<Value> {
        let mt = match v {
            Value::Table(t) => self.heap.tab(t).meta?,
            Value::Str(_) => return None,
            _ => return None,
        };
        let h = self.heap.tab(mt).map.get(Value::Str(name));
        if h.is_nil() {
            None
        } else {
            Some(h)
        }
    }

    /// Call `f` with `args` and return its first result.
    pub fn call1(&mut self, f: Value, args: &[Value]) -> Result<Value, LErr> {
        let base = self.stack.len();
        self.stack.extend_from_slice(args);
        let n = self.call_value(f, base, args.len())?;
        let v = if n > 0 { self.stack[base] } else { Value::Nil };
        self.stack.truncate(base);
        Ok(v)
    }

    // ---------------------------------------------------------------- indexing

    pub fn index(&mut self, o: Value, k: Value) -> Result<Value, LErr> {
        let mut o = o;
        for _ in 0..100 {
            let h = match o {
                Value::Table(t) => {
                    let tab = self.heap.tab(t);
                    let v = tab.get(k);
                    if !v.is_nil() {
                        return Ok(v);
                    }
                    let Some(m) = tab.meta else {
                        return Ok(Value::Nil);
                    };
                    let h = self.heap.tab(m).map.get(Value::Str(self.names.index));
                    if h.is_nil() {
                        return Ok(Value::Nil);
                    }
                    h
                }
                Value::Str(_) => Value::Table(self.string_lib),
                _ => return Err(self.op_err("index", o, None)),
            };
            match h {
                Value::Func(_) | Value::Native(_) => return self.call1(h, &[o, k]),
                _ => o = h,
            }
        }
        Err(self.rt_err("loop in gettable"))
    }

    pub fn rawset(&mut self, t: TabId, k: Value, v: Value) -> Result<(), LErr> {
        match k {
            Value::Nil => return Err(self.rt_err("table index is nil")),
            Value::Num(n) if n.is_nan() => return Err(self.rt_err("table index is NaN")),
            _ => {}
        }
        self.heap.tab_mut(t).set(k, v);
        Ok(())
    }

    pub fn setindex(&mut self, o: Value, k: Value, v: Value) -> Result<(), LErr> {
        let mut o = o;
        for _ in 0..100 {
            match o {
                Value::Table(t) => {
                    let tab = self.heap.tab(t);
                    let Some(m) = tab.meta else {
                        return self.rawset(t, k, v);
                    };
                    if !tab.get(k).is_nil() {
                        return self.rawset(t, k, v);
                    }
                    let h = self.heap.tab(m).map.get(Value::Str(self.names.newindex));
                    match h {
                        Value::Nil => return self.rawset(t, k, v),
                        Value::Func(_) | Value::Native(_) => {
                            let base = self.stack.len();
                            self.stack.extend_from_slice(&[h, o, k, v]);
                            let f = self.stack.remove(base);
                            self.call_value(f, base, 3)?;
                            self.stack.truncate(base);
                            return Ok(());
                        }
                        _ => o = h,
                    }
                }
                _ => return Err(self.op_err("index", o, None)),
            }
        }
        Err(self.rt_err("loop in settable"))
    }

    // ---------------------------------------------------------------- operators

    fn arith_mm(&mut self, op: BinOp) -> StrId {
        match op {
            BinOp::Add => self.names.add,
            BinOp::Sub => self.names.sub,
            BinOp::Mul => self.names.mul,
            BinOp::Div => self.names.div,
            BinOp::Mod => self.names.mod_,
            _ => self.names.pow,
        }
    }

    pub fn arith(
        &mut self,
        op: BinOp,
        a: Value,
        b: Value,
        d: Option<(&Expr, &Expr, &Frame)>,
    ) -> Result<Value, LErr> {
        if let (Some(x), Some(y)) = (self.to_number(a), self.to_number(b)) {
            return Ok(Value::Num(num_arith(op, x, y)));
        }
        let ev = self.arith_mm(op);
        if let Some(h) = self
            .get_metamethod(a, ev)
            .or_else(|| self.get_metamethod(b, ev))
        {
            return self.call1(h, &[a, b]);
        }
        let (bad, de) = if self.to_number(a).is_none() {
            (a, d.map(|x| (x.0, x.2)))
        } else {
            (b, d.map(|x| (x.1, x.2)))
        };
        let desc = de.and_then(|(e, fr)| self.describe(e, fr));
        Err(self.op_err("perform arithmetic on", bad, desc))
    }

    pub fn less_than(&mut self, a: Value, b: Value, le: bool) -> Result<bool, LErr> {
        match (a, b) {
            (Value::Num(x), Value::Num(y)) => return Ok(if le { x <= y } else { x < y }),
            (Value::Str(x), Value::Str(y)) => {
                let o = self.heap.str(x).cmp(self.heap.str(y));
                return Ok(if le {
                    o != core::cmp::Ordering::Greater
                } else {
                    o == core::cmp::Ordering::Less
                });
            }
            _ => {}
        }
        if type_name(a) == type_name(b) {
            let ev = if le { self.names.le } else { self.names.lt };
            if let Some(h) = self
                .get_metamethod(a, ev)
                .or_else(|| self.get_metamethod(b, ev))
            {
                return Ok(self.call1(h, &[a, b])?.truthy());
            }
            if le {
                let lt = self.names.lt;
                if let Some(h) = self
                    .get_metamethod(a, lt)
                    .or_else(|| self.get_metamethod(b, lt))
                {
                    return Ok(!self.call1(h, &[b, a])?.truthy());
                }
            }
        }
        let (ta, tb) = (type_name(a), type_name(b));
        let m = if ta == tb {
            format!("attempt to compare two {} values", ta)
        } else {
            format!("attempt to compare {} with {}", ta, tb)
        };
        Err(self.rt_err(&m))
    }

    pub fn equals(&mut self, a: Value, b: Value) -> Result<bool, LErr> {
        if a.raw_eq(b) {
            return Ok(true);
        }
        if let (Value::Table(_), Value::Table(_)) = (a, b) {
            let ev = self.names.eq;
            if let (Some(h1), Some(h2)) = (self.get_metamethod(a, ev), self.get_metamethod(b, ev)) {
                if h1.raw_eq(h2) {
                    return Ok(self.call1(h1, &[a, b])?.truthy());
                }
            }
        }
        Ok(false)
    }

    pub fn concat(
        &mut self,
        a: Value,
        b: Value,
        d: Option<(&Expr, &Expr, &Frame)>,
    ) -> Result<Value, LErr> {
        let ok = |v: Value| matches!(v, Value::Str(_) | Value::Num(_));
        if ok(a) && ok(b) {
            let sa = self.tostr_val(a)?;
            let sb = self.tostr_val(b)?;
            let x = self.heap.str(sa);
            let y = self.heap.str(sb);
            if x.len() + y.len() > lstr::MAX_STR {
                return Err(self.rt_err("string length overflow"));
            }
            let mut buf = Vec::with_capacity(x.len() + y.len());
            buf.extend_from_slice(x);
            buf.extend_from_slice(y);
            return Ok(Value::Str(self.heap.intern(&buf)));
        }
        let ev = self.names.concat;
        if let Some(h) = self
            .get_metamethod(a, ev)
            .or_else(|| self.get_metamethod(b, ev))
        {
            return self.call1(h, &[a, b]);
        }
        let (bad, de) = if !ok(a) {
            (a, d.map(|x| (x.0, x.2)))
        } else {
            (b, d.map(|x| (x.1, x.2)))
        };
        let desc = de.and_then(|(e, fr)| self.describe(e, fr));
        Err(self.op_err("concatenate", bad, desc))
    }

    pub fn len_of(&mut self, v: Value, d: Option<String>) -> Result<Value, LErr> {
        match v {
            Value::Str(s) => Ok(Value::Num(self.heap.str(s).len() as f64)),
            Value::Table(t) => Ok(Value::Num(self.heap.tab(t).len() as f64)),
            _ => {
                if let Some(h) = self.get_metamethod(v, self.names.len) {
                    return self.call1(h, &[v]);
                }
                Err(self.op_err("get length of", v, d))
            }
        }
    }

    // ---------------------------------------------------------------- calls

    /// Calls `f` with the `nargs` values at `stack[base..]`; leaves results at `stack[base..]`
    /// and returns how many there are.
    pub fn call_value(&mut self, f: Value, base: usize, nargs: usize) -> Result<usize, LErr> {
        self.tick()?;
        match f {
            Value::Func(fid) => self.call_lua(fid, base, nargs),
            Value::Native(id) => {
                if self.depth >= MAX_DEPTH {
                    return Err(self.rt_err("stack overflow"));
                }
                self.depth += 1;
                let saved = self.cur_native;
                self.cur_native = id;
                let r = (stdlib::NATIVES[id as usize].f)(self, base, nargs);
                self.cur_native = saved;
                self.depth -= 1;
                let n = r?;
                Ok(n)
            }
            _ => {
                if let Some(h) = self.get_metamethod(f, self.names.call) {
                    self.stack.insert(base, f);
                    return self.call_value(h, base, nargs + 1);
                }
                Err(self.op_err("call", f, None))
            }
        }
    }

    fn call_lua(&mut self, fid: FnId, base: usize, nargs: usize) -> Result<usize, LErr> {
        if self.depth >= MAX_DEPTH {
            return Err(self.rt_err("stack overflow"));
        }
        let (chunk, pidx, env) = {
            let c = self.heap.closure(fid);
            (c.chunk, c.proto, c.env)
        };
        let Some(lc) = self.chunks.get(chunk as usize).and_then(|c| c.as_ref()) else {
            return Err(self.rt_err("attempt to call a function from an unloaded formula"));
        };
        let ast = lc.ast.clone();
        let strs = lc.strs.clone();
        let proto = &ast.protos[pidx as usize];
        let np = proto.nparams as usize;
        let varargs = if proto.is_vararg && nargs > np {
            self.stack[base + np..base + nargs].to_vec()
        } else {
            Vec::new()
        };
        self.stack.truncate(base + nargs.min(np));
        self.stack.resize(base + proto.nslots as usize, Value::Nil);
        for i in 0..np {
            if proto.captured[i] {
                let c = self.heap.new_cell(self.stack[base + i]);
                self.stack[base + i] = Value::Cell(c);
            }
        }
        let fr = Frame {
            ast: &ast,
            proto,
            strs: &strs,
            base,
            fnid: fid,
            chunk,
            env,
            varargs,
        };
        self.line_stack.push((self.cur_chunk, self.line));
        self.cur_chunk = chunk;
        self.depth += 1;
        let r = self.exec_block(&proto.body, &fr);
        self.depth -= 1;
        let (c, l) = self.line_stack.pop().unwrap_or((0, 0));
        self.cur_chunk = c;
        self.line = l;
        match r? {
            Flow::Return(st, n) => {
                self.stack.copy_within(st..st + n, base);
                self.stack.truncate(base + n);
                Ok(n)
            }
            _ => {
                self.stack.truncate(base);
                Ok(0)
            }
        }
    }

    // ---------------------------------------------------------------- statements

    fn exec_block(&mut self, b: &[Stmt], fr: &Frame) -> Result<Flow, LErr> {
        for s in b {
            let f = self.exec(s, fr)?;
            if !matches!(f, Flow::Normal) {
                return Ok(f);
            }
        }
        Ok(Flow::Normal)
    }

    #[inline]
    fn set_local(&mut self, fr: &Frame, slot: u16, v: Value) {
        let i = fr.base + slot as usize;
        match self.stack[i] {
            Value::Cell(c) => self.heap.set_cell(c, v),
            _ => self.stack[i] = v,
        }
    }

    /// Declares (initialises) a local: a fresh cell if the slot is captured.
    #[inline]
    fn decl_local(&mut self, fr: &Frame, slot: u16, v: Value) {
        let i = fr.base + slot as usize;
        if fr.proto.captured[slot as usize] {
            let c = self.heap.new_cell(v);
            self.stack[i] = Value::Cell(c);
        } else {
            self.stack[i] = v;
        }
    }

    fn assign(&mut self, t: &Expr, v: Value, fr: &Frame) -> Result<(), LErr> {
        match t {
            Expr::Local(s) => {
                self.set_local(fr, *s, v);
                Ok(())
            }
            Expr::Upval(i) => {
                let c = self.heap.closure(fr.fnid).upvals[*i as usize];
                self.heap.set_cell(c, v);
                Ok(())
            }
            Expr::Global(k) => {
                self.setindex(Value::Table(fr.env), Value::Str(fr.strs[*k as usize]), v)
            }
            Expr::Field(o, k) => {
                let ov = self.eval(o, fr)?;
                self.set_checked(ov, Value::Str(fr.strs[*k as usize]), v, o, fr)
            }
            Expr::Index(o, k) => {
                let ov = self.eval(o, fr)?;
                let kv = self.eval(k, fr)?;
                self.set_checked(ov, kv, v, o, fr)
            }
            _ => Err(self.rt_err("cannot assign")),
        }
    }

    fn set_checked(
        &mut self,
        o: Value,
        k: Value,
        v: Value,
        oe: &Expr,
        fr: &Frame,
    ) -> Result<(), LErr> {
        if !matches!(o, Value::Table(_)) {
            let d = self.describe(oe, fr);
            return Err(self.op_err("index", o, d));
        }
        self.setindex(o, k, v)
    }

    /// Pushes the values of `es` (last one expanded) and returns how many were pushed.
    fn push_explist(&mut self, es: &[Expr], fr: &Frame) -> Result<usize, LErr> {
        let mut n = 0;
        for (i, e) in es.iter().enumerate() {
            if i + 1 == es.len() && e.is_multi() {
                n += self.push_multi(e, fr)?;
            } else {
                let v = self.eval(e, fr)?;
                self.stack.push(v);
                n += 1;
            }
        }
        Ok(n)
    }

    /// Pushes all results of a multi-valued expression.
    fn push_multi(&mut self, e: &Expr, fr: &Frame) -> Result<usize, LErr> {
        match e {
            Expr::Call(..) | Expr::Method(..) => self.eval_call(e, fr),
            Expr::Vararg => {
                self.stack.extend_from_slice(&fr.varargs);
                Ok(fr.varargs.len())
            }
            _ => {
                let v = self.eval(e, fr)?;
                self.stack.push(v);
                Ok(1)
            }
        }
    }

    fn adjust(&mut self, st: usize, have: usize, want: usize) {
        self.stack.truncate(st + have.min(want));
        self.stack.resize(st + want, Value::Nil);
    }

    fn exec(&mut self, s: &Stmt, fr: &Frame) -> Result<Flow, LErr> {
        self.line = s.line;
        self.tick()?;
        match &s.kind {
            StmtKind::Local { slots, exprs } => self.st_local(slots, exprs, fr),
            StmtKind::LocalFunction { slot, proto } => {
                self.decl_local(fr, *slot, Value::Nil);
                let f = self.make_closure(*proto, fr);
                self.set_local(fr, *slot, f);
                Ok(Flow::Normal)
            }
            StmtKind::Assign { targets, exprs } => self.st_assign(targets, exprs, fr),
            StmtKind::Call(e) => self.st_call(e, fr),
            StmtKind::Do(b) => self.exec_block(b, fr),
            StmtKind::While(c, b) => self.st_while(c, b, fr),
            StmtKind::Repeat(b, c) => self.st_repeat(b, c, fr),
            StmtKind::If(arms, els) => self.st_if(arms, els, fr),
            StmtKind::NumFor {
                slot,
                start,
                limit,
                step,
                body,
            } => self.st_numfor(slot, start, limit, step, body, fr),
            StmtKind::GenFor { slots, exprs, body } => self.st_genfor(slots, exprs, body, fr),
            StmtKind::Return(es) => self.st_return(es, fr),
            StmtKind::Break => Ok(Flow::Break),
        }
    }

    #[inline(never)]
    fn st_local(&mut self, slots: &[u16], exprs: &[Expr], fr: &Frame) -> Result<Flow, LErr> {
        if slots.len() == 1 && exprs.len() == 1 && !exprs[0].is_multi() {
            let v = self.eval(&exprs[0], fr)?;
            self.decl_local(fr, slots[0], v);
            return Ok(Flow::Normal);
        }
        let st = self.stack.len();
        let n = self.push_explist(exprs, fr)?;
        self.adjust(st, n, slots.len());
        for (i, &slot) in slots.iter().enumerate() {
            let v = self.stack[st + i];
            self.decl_local(fr, slot, v);
        }
        self.stack.truncate(st);
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn st_assign(&mut self, targets: &[Expr], exprs: &[Expr], fr: &Frame) -> Result<Flow, LErr> {
        if targets.len() == 1 && exprs.len() == 1 {
            let t = &targets[0];
            match t {
                Expr::Field(o, k) => {
                    let ov = self.eval(o, fr)?;
                    let v = self.eval(&exprs[0], fr)?;
                    self.set_checked(ov, Value::Str(fr.strs[*k as usize]), v, o, fr)?;
                }
                Expr::Index(o, k) => {
                    let ov = self.eval(o, fr)?;
                    let kv = self.eval(k, fr)?;
                    let v = self.eval(&exprs[0], fr)?;
                    self.set_checked(ov, kv, v, o, fr)?;
                }
                _ => {
                    let v = self.eval(&exprs[0], fr)?;
                    self.assign(t, v, fr)?;
                }
            }
            return Ok(Flow::Normal);
        }
        // evaluate target prefixes first, then values, then assign right to left
        let mut pre: Vec<(Value, Value)> = Vec::with_capacity(targets.len());
        for t in targets {
            match t {
                Expr::Field(o, k) => {
                    let ov = self.eval(o, fr)?;
                    if !matches!(ov, Value::Table(_)) {
                        let d = self.describe(o, fr);
                        return Err(self.op_err("index", ov, d));
                    }
                    pre.push((ov, Value::Str(fr.strs[*k as usize])));
                }
                Expr::Index(o, k) => {
                    let ov = self.eval(o, fr)?;
                    if !matches!(ov, Value::Table(_)) {
                        let d = self.describe(o, fr);
                        return Err(self.op_err("index", ov, d));
                    }
                    let kv = self.eval(k, fr)?;
                    pre.push((ov, kv));
                }
                _ => pre.push((Value::Nil, Value::Nil)),
            }
        }
        let st = self.stack.len();
        let n = self.push_explist(exprs, fr)?;
        self.adjust(st, n, targets.len());
        for i in (0..targets.len()).rev() {
            let v = self.stack[st + i];
            match &targets[i] {
                Expr::Field(..) | Expr::Index(..) => self.setindex(pre[i].0, pre[i].1, v)?,
                t => self.assign(t, v, fr)?,
            }
        }
        self.stack.truncate(st);
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn st_call(&mut self, e: &Expr, fr: &Frame) -> Result<Flow, LErr> {
        let st = self.stack.len();
        self.eval_call(e, fr)?;
        self.stack.truncate(st);
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn st_while(&mut self, c: &Expr, b: &[Stmt], fr: &Frame) -> Result<Flow, LErr> {
        while self.eval(c, fr)?.truthy() {
            match self.exec_block(b, fr)? {
                Flow::Normal => {}
                Flow::Break => break,
                r => return Ok(r),
            }
            self.tick()?;
        }
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn st_if(
        &mut self,
        arms: &[(Expr, Block)],
        els: &Option<Block>,
        fr: &Frame,
    ) -> Result<Flow, LErr> {
        for (c, b) in arms {
            if self.eval(c, fr)?.truthy() {
                return self.exec_block(b, fr);
            }
        }
        if let Some(b) = els {
            return self.exec_block(b, fr);
        }
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn st_numfor(
        &mut self,
        slot: &u16,
        start: &Expr,
        limit: &Expr,
        step: &Option<Expr>,
        body: &[Stmt],
        fr: &Frame,
    ) -> Result<Flow, LErr> {
        let a = self.eval(start, fr)?;
        let Some(a) = self.to_number(a) else {
            return Err(self.rt_err("'for' initial value must be a number"));
        };
        let l = self.eval(limit, fr)?;
        let Some(l) = self.to_number(l) else {
            return Err(self.rt_err("'for' limit must be a number"));
        };
        let st = match step {
            Some(e) => {
                let v = self.eval(e, fr)?;
                match self.to_number(v) {
                    Some(x) => x,
                    None => return Err(self.rt_err("'for' step must be a number")),
                }
            }
            None => 1.0,
        };
        let mut i = a;
        loop {
            if st > 0.0 {
                if !(i <= l) {
                    break;
                }
            } else if !(l <= i) {
                break;
            }
            self.decl_local(fr, *slot, Value::Num(i));
            match self.exec_block(body, fr)? {
                Flow::Normal => {}
                Flow::Break => break,
                r => return Ok(r),
            }
            self.tick()?;
            i += st;
        }
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn st_genfor(
        &mut self,
        slots: &[u16],
        exprs: &[Expr],
        body: &[Stmt],
        fr: &Frame,
    ) -> Result<Flow, LErr> {
        let st = self.stack.len();
        let n = self.push_explist(exprs, fr)?;
        self.adjust(st, n, 3);
        let f = self.stack[st];
        let s = self.stack[st + 1];
        let mut ctl = self.stack[st + 2];
        self.stack.truncate(st);
        loop {
            // fast paths for pairs / ipairs
            let fast = match (f, s) {
                (Value::Native(id), Value::Table(t)) if id == stdlib::NATIVE_NEXT => {
                    match stdlib::table_next(self, t, ctl)? {
                        Some(kv) => Some(kv),
                        None => break,
                    }
                }
                (Value::Native(id), Value::Table(t)) if id == stdlib::NATIVE_IPAIRS_AUX => {
                    let i = match ctl {
                        Value::Num(n) => n + 1.0,
                        _ => 1.0,
                    };
                    let v = self.heap.tab(t).get(Value::Num(i));
                    if v.is_nil() {
                        break;
                    }
                    Some((Value::Num(i), v))
                }
                _ => None,
            };
            match fast {
                Some((k, v)) => {
                    ctl = k;
                    for (j, &slot) in slots.iter().enumerate() {
                        let x = match j {
                            0 => k,
                            1 => v,
                            _ => Value::Nil,
                        };
                        self.decl_local(fr, slot, x);
                    }
                }
                None => {
                    let base = self.stack.len();
                    self.stack.push(s);
                    self.stack.push(ctl);
                    let n = self.call_value(f, base, 2)?;
                    self.adjust(base, n, slots.len().max(1));
                    let first = self.stack[base];
                    if first.is_nil() {
                        self.stack.truncate(base);
                        break;
                    }
                    ctl = first;
                    for (j, &slot) in slots.iter().enumerate() {
                        let x = self.stack[base + j];
                        self.decl_local(fr, slot, x);
                    }
                    self.stack.truncate(base);
                }
            }
            match self.exec_block(body, fr)? {
                Flow::Normal => {}
                Flow::Break => break,
                r => return Ok(r),
            }
            self.tick()?;
        }
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn st_return(&mut self, es: &[Expr], fr: &Frame) -> Result<Flow, LErr> {
        let st = self.stack.len();
        // tail-ish: a single call returns all its results
        let n = self.push_explist(es, fr)?;
        if n > MAX_RESULTS {
            return Err(self.rt_err("too many results"));
        }
        Ok(Flow::Return(st, n))
    }

    #[inline(never)]
    fn st_repeat(&mut self, b: &[Stmt], c: &Expr, fr: &Frame) -> Result<Flow, LErr> {
        loop {
            match self.exec_block(b, fr)? {
                Flow::Normal => {}
                Flow::Break => break,
                r => return Ok(r),
            }
            if self.eval(c, fr)?.truthy() {
                break;
            }
            self.tick()?;
        }
        Ok(Flow::Normal)
    }

    // ---------------------------------------------------------------- expressions

    fn make_closure(&mut self, p: u32, fr: &Frame) -> Value {
        let proto = &fr.ast.protos[p as usize];
        let mut upvals = Vec::with_capacity(proto.upvals.len());
        for d in &proto.upvals {
            let c = match *d {
                UpvalDesc::ParentLocal(s) => {
                    let i = fr.base + s as usize;
                    match self.stack[i] {
                        Value::Cell(c) => c,
                        v => {
                            let c = self.heap.new_cell(v);
                            self.stack[i] = Value::Cell(c);
                            c
                        }
                    }
                }
                UpvalDesc::ParentUpval(u) => self.heap.closure(fr.fnid).upvals[u as usize],
            };
            upvals.push(c);
        }
        Value::Func(self.heap.new_closure(Closure {
            chunk: fr.chunk,
            proto: p,
            upvals,
            env: fr.env,
        }))
    }

    /// Evaluates a call expression, pushing all its results; returns their count.
    fn eval_call(&mut self, e: &Expr, fr: &Frame) -> Result<usize, LErr> {
        match e {
            Expr::Call(fe, args) => {
                let f = self.eval(fe, fr)?;
                let base = self.stack.len();
                let n = self.push_explist(args, fr)?;
                if !matches!(f, Value::Func(_) | Value::Native(_))
                    && self.get_metamethod(f, self.names.call).is_none()
                {
                    let d = self.describe(fe, fr);
                    return Err(self.op_err("call", f, d));
                }
                let line = self.line;
                let r = self.call_value(f, base, n);
                self.line = line;
                r
            }
            Expr::Method(oe, k, args) => {
                let o = self.eval(oe, fr)?;
                if !matches!(o, Value::Table(_) | Value::Str(_)) {
                    let d = self.describe(oe, fr);
                    return Err(self.op_err("index", o, d));
                }
                let f = self.index(o, Value::Str(fr.strs[*k as usize]))?;
                let base = self.stack.len();
                self.stack.push(o);
                let n = self.push_explist(args, fr)?;
                if !matches!(f, Value::Func(_) | Value::Native(_))
                    && self.get_metamethod(f, self.names.call).is_none()
                {
                    let d = self.describe(e, fr);
                    return Err(self.op_err("call", f, d));
                }
                let line = self.line;
                let r = self.call_value(f, base, n + 1);
                self.line = line;
                r
            }
            _ => {
                let v = self.eval(e, fr)?;
                self.stack.push(v);
                Ok(1)
            }
        }
    }

    fn eval(&mut self, e: &Expr, fr: &Frame) -> Result<Value, LErr> {
        Ok(match e {
            Expr::Nil => Value::Nil,
            Expr::True => Value::Bool(true),
            Expr::False => Value::Bool(false),
            Expr::Num(n) => Value::Num(*n),
            Expr::Str(k) => Value::Str(fr.strs[*k as usize]),
            Expr::Vararg => fr.varargs.first().copied().unwrap_or(Value::Nil),
            Expr::Local(s) => match self.stack[fr.base + *s as usize] {
                Value::Cell(c) => self.heap.cell(c),
                v => v,
            },
            Expr::Upval(i) => {
                let c = self.heap.closure(fr.fnid).upvals[*i as usize];
                self.heap.cell(c)
            }
            Expr::Global(k) => self.ev_global(k, fr)?,
            Expr::Field(o, k) => self.ev_field(o, k, fr)?,
            Expr::Index(o, k) => self.ev_index(o, k, fr)?,
            Expr::Call(..) | Expr::Method(..) => self.ev_call(e, fr)?,
            Expr::Function(p) => self.make_closure(*p, fr),
            Expr::And(a, b) => {
                let x = self.eval(a, fr)?;
                if x.truthy() {
                    self.eval(b, fr)?
                } else {
                    x
                }
            }
            Expr::Or(a, b) => {
                let x = self.eval(a, fr)?;
                if x.truthy() {
                    x
                } else {
                    self.eval(b, fr)?
                }
            }
            Expr::Bin(op, a, b) => self.ev_bin(op, a, b, fr)?,
            Expr::Un(op, a) => self.ev_un(op, a, fr)?,
            Expr::Table(items) => self.eval_table(items, fr)?,
            Expr::Paren(e) => self.eval(e, fr)?,
        })
    }

    #[inline(never)]
    fn ev_global(&mut self, k: &K, fr: &Frame) -> Result<Value, LErr> {
        Ok({
            let key = Value::Str(fr.strs[*k as usize]);
            let env = self.heap.tab(fr.env);
            let v = env.map.get(key);
            if !v.is_nil() || env.meta.is_none() {
                v
            } else {
                self.index(Value::Table(fr.env), key)?
            }
        })
    }

    #[inline(never)]
    fn ev_field(&mut self, o: &Expr, k: &K, fr: &Frame) -> Result<Value, LErr> {
        Ok({
            let ov = self.eval(o, fr)?;
            let key = Value::Str(fr.strs[*k as usize]);
            match ov {
                Value::Table(t) => {
                    let tab = self.heap.tab(t);
                    let v = tab.map.get(key);
                    if !v.is_nil() || tab.meta.is_none() {
                        v
                    } else {
                        self.index(ov, key)?
                    }
                }
                Value::Str(_) => self.index(ov, key)?,
                _ => {
                    let d = self.describe(o, fr);
                    return Err(self.op_err("index", ov, d));
                }
            }
        })
    }

    #[inline(never)]
    fn ev_index(&mut self, o: &Expr, k: &Expr, fr: &Frame) -> Result<Value, LErr> {
        Ok({
            let ov = self.eval(o, fr)?;
            let kv = self.eval(k, fr)?;
            match ov {
                Value::Table(t) => {
                    let tab = self.heap.tab(t);
                    let v = tab.get(kv);
                    if !v.is_nil() || tab.meta.is_none() {
                        v
                    } else {
                        self.index(ov, kv)?
                    }
                }
                Value::Str(_) => self.index(ov, kv)?,
                _ => {
                    let d = self.describe(o, fr);
                    return Err(self.op_err("index", ov, d));
                }
            }
        })
    }

    #[inline(never)]
    fn ev_call(&mut self, e: &Expr, fr: &Frame) -> Result<Value, LErr> {
        Ok({
            let base = self.stack.len();
            let n = self.eval_call(e, fr)?;
            let v = if n > 0 { self.stack[base] } else { Value::Nil };
            self.stack.truncate(base);
            v
        })
    }

    #[inline(never)]
    fn ev_bin(&mut self, op: &BinOp, a: &Expr, b: &Expr, fr: &Frame) -> Result<Value, LErr> {
        Ok({
            let x = self.eval(a, fr)?;
            let y = self.eval(b, fr)?;
            match op {
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Pow => {
                    if let (Value::Num(p), Value::Num(q)) = (x, y) {
                        Value::Num(num_arith(*op, p, q))
                    } else {
                        self.arith(*op, x, y, Some((a, b, fr)))?
                    }
                }
                BinOp::Concat => self.concat(x, y, Some((a, b, fr)))?,
                BinOp::Eq => Value::Bool(self.equals(x, y)?),
                BinOp::Ne => Value::Bool(!self.equals(x, y)?),
                BinOp::Lt => Value::Bool(self.less_than(x, y, false)?),
                BinOp::Le => Value::Bool(self.less_than(x, y, true)?),
                BinOp::Gt => Value::Bool(self.less_than(y, x, false)?),
                BinOp::Ge => Value::Bool(self.less_than(y, x, true)?),
            }
        })
    }

    #[inline(never)]
    fn ev_un(&mut self, op: &UnOp, a: &Expr, fr: &Frame) -> Result<Value, LErr> {
        Ok({
            let x = self.eval(a, fr)?;
            match op {
                UnOp::Not => Value::Bool(!x.truthy()),
                UnOp::Neg => match x {
                    Value::Num(n) => Value::Num(-n),
                    _ => {
                        if let Some(n) = self.to_number(x) {
                            Value::Num(-n)
                        } else if let Some(h) = self.get_metamethod(x, self.names.unm) {
                            self.call1(h, &[x, x])?
                        } else {
                            let d = self.describe(a, fr);
                            return Err(self.op_err("perform arithmetic on", x, d));
                        }
                    }
                },
                UnOp::Len => {
                    let d = if matches!(x, Value::Str(_) | Value::Table(_)) {
                        None
                    } else {
                        self.describe(a, fr)
                    };
                    self.len_of(x, d)?
                }
            }
        })
    }

    fn eval_table(&mut self, items: &[TItem], fr: &Frame) -> Result<Value, LErr> {
        let t = self.heap.new_table();
        let mut pos: Vec<Value> = Vec::new();
        for (i, it) in items.iter().enumerate() {
            match it {
                TItem::Pos(e) => {
                    if i + 1 == items.len() && e.is_multi() {
                        let st = self.stack.len();
                        let n = self.push_multi(e, fr)?;
                        pos.extend_from_slice(&self.stack[st..st + n]);
                        self.stack.truncate(st);
                    } else {
                        let v = self.eval(e, fr)?;
                        pos.push(v);
                    }
                }
                TItem::Named(k, e) => {
                    let v = self.eval(e, fr)?;
                    self.heap
                        .tab_mut(t)
                        .set(Value::Str(fr.strs[*k as usize]), v);
                }
                TItem::Keyed(k, e) => {
                    let kv = self.eval(k, fr)?;
                    let v = self.eval(e, fr)?;
                    self.rawset(t, kv, v)?;
                }
            }
        }
        if !pos.is_empty() {
            while matches!(pos.last(), Some(Value::Nil)) {
                pos.pop();
            }
            let tab = self.heap.tab_mut(t);
            if tab.arr.is_empty() && tab.map.keys.is_empty() {
                tab.arr = pos;
            } else {
                for (i, v) in pos.into_iter().enumerate() {
                    tab.set(Value::Num((i + 1) as f64), v);
                }
            }
        }
        Ok(Value::Table(t))
    }
}

#[inline]
pub fn num_arith(op: BinOp, x: f64, y: f64) -> f64 {
    match op {
        BinOp::Add => x + y,
        BinOp::Sub => x - y,
        BinOp::Mul => x * y,
        BinOp::Div => x / y,
        BinOp::Mod => x - (x / y).floor() * y,
        _ => lstr::lua_pow(x, y),
    }
}
