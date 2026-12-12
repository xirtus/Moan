// SPDX-License-Identifier: GPL-3.0-or-later
//! Formula modulator: Riptide's native replacement for Surge XT's Lua formula LFO
//! (`dsp/modulators/FormulaModulationHelper.cpp`, `LuaSupport.cpp`, `src/lua/formula_prelude.lua`;
//! Surge XT, GPL-3.0-or-later, (c) Surge Synth Team). Surge patches carry Lua source with
//! `init(state)` / `process(state)`; Riptide runs that source with its own small interpreter for
//! the Lua 5.1 / LuaJIT dialect those patches use (see `interp.rs`).
//!
//! Interface (stable; the engine's LFO calls only this):
//! - [`FormulaProgram::compile`] once per patch load (not on the audio thread).
//! - [`FormulaEvaluator::prepare`] at LFO attack (runs `init`).
//! - [`FormulaEvaluator::value_at`] once per block (runs `process`).
//!
//! Like Surge, all formulas share one interpreter state per thread kind (audio / display) inside
//! a [`FormulaHost`]: the `shared` table, the RNG and identical sources' top-level locals are
//! common to every formula and voice in that host. [`FormulaProgram::compile`] uses a
//! process-wide default host; [`FormulaProgram::compile_in`] lets an engine keep one per synth
//! instance. Each evaluator's `state` table persists between `process()` calls, per voice.
mod ast;
mod heap;
mod interp;
mod lexer;
mod lstr;
mod parser;
mod spin;
mod stdlib;

#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod tests;

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};
use heap::{TabId, Value};
use interp::Runtime;
use spin::SpinLock;
use symp_riptide_core::util::limitpm1;

/// Surge `max_formula_outputs` (= `max_lfo_indices`).
pub const MAX_FORMULA_OUTPUTS: usize = 16;

/// Surge `BLOCK_SIZE` as reported to scripts (`state.block_size`).
pub const FORMULA_BLOCK_SIZE: f64 = 32.0;

pub(crate) const PRELUDE: &str = include_str!("prelude.lua");

/// Everything Surge copies into the Lua `state` table before `init` / `process`.
/// `Default` matches Surge's `EvaluatorState` initialisers (key 60, MPE bend range 24, ...).
#[derive(Clone, Debug)]
pub struct FormulaInputs {
    pub released: bool,
    /// LFO envelope params, normalised 0..1 (`value_to_normalized`).
    pub del: f32,
    pub a: f32,
    pub h: f32,
    pub dec: f32,
    pub s: f32,
    pub r: f32,
    pub rate: f32,
    pub amp: f32,
    pub phase: f32,
    pub deform: f32,
    pub tempo: f32,
    pub songpos: f64,
    pub is_playing: bool,
    pub is_voice: bool,
    pub lfo_id: i32,
    pub mpeenabled: bool,
    pub key: i32,
    pub channel: i32,
    pub velocity: i32,
    pub releasevelocity: i32,
    pub mpebendrange: i32,
    pub voice_order_at_create: i64,
    pub polyat: f32,
    pub mpebend: f32,
    pub mpetimbre: f32,
    pub mpepressure: f32,
    pub tunedkey: f32,
    pub polylimit: i32,
    pub scenemode: i32,
    pub polymode: i32,
    pub splitpoint: i32,
    pub macrovalues: [f32; 8],
    pub pitchbend: f32,
    pub pbrange_up: f32,
    pub pbrange_dn: f32,
    pub aftertouch: f32,
    pub modwheel: f32,
    pub breath: f32,
    pub expression: f32,
    pub sustain: f32,
    pub lowest_key: f32,
    pub highest_key: f32,
    pub latest_key: f32,
    /// Engine sample rate (`state.samplerate`). 0 (unset) is reported as 48000.
    pub samplerate: f32,
    /// Surge `storage->activeVoiceCount`; scripts see `voice_count = active_voice_count + 1`.
    pub active_voice_count: i32,
}

impl Default for FormulaInputs {
    fn default() -> Self {
        FormulaInputs {
            released: false,
            del: 0.0,
            a: 0.0,
            h: 0.0,
            dec: 0.0,
            s: 0.0,
            r: 0.0,
            rate: 0.0,
            amp: 0.0,
            phase: 0.0,
            deform: 0.0,
            tempo: 120.0,
            songpos: 0.0,
            is_playing: false,
            is_voice: false,
            lfo_id: 0,
            mpeenabled: false,
            key: 60,
            channel: 0,
            velocity: 0,
            releasevelocity: 0,
            mpebendrange: 24,
            voice_order_at_create: 1,
            polyat: 0.0,
            mpebend: 0.0,
            mpetimbre: 0.0,
            mpepressure: 0.0,
            tunedkey: 0.0,
            polylimit: 1,
            scenemode: 0,
            polymode: 0,
            splitpoint: 0,
            macrovalues: [0.0; 8],
            pitchbend: 0.0,
            pbrange_up: 0.0,
            pbrange_dn: 0.0,
            aftertouch: 0.0,
            modwheel: 0.0,
            breath: 0.0,
            expression: 0.0,
            sustain: 0.0,
            lowest_key: 0.0,
            highest_key: 0.0,
            latest_key: 0.0,
            samplerate: 48000.0,
            active_voice_count: 0,
        }
    }
}

/// Dynamic slider labels a display-thread `init` may set (`state.labels`).
#[derive(Clone, Debug, Default)]
pub struct FormulaLabels {
    pub amplitude: String,
    pub deform: String,
    pub phase: String,
    pub rate: String,
}

// ----------------------------------------------------------------------------- host

struct Entry {
    source: String,
    chunk: u32,
    /// `process` / `init` (nil if the script didn't define them), already sandboxed.
    process: Value,
    init: Value,
    roots: [usize; 2],
    refs: usize,
    /// Surge `knownBadFunctions`: future `prepare`s are invalid.
    known_bad: bool,
    /// Surge swaps a failing `process` for `surge_reserved_formula_error_stub` (returns 0).
    poisoned: bool,
}

struct HostState {
    rt: Option<Runtime>,
    entries: Vec<Option<Entry>>,
}

impl HostState {
    const fn new() -> Self {
        HostState {
            rt: None,
            entries: Vec::new(),
        }
    }
}

/// The interpreter states formulas run in (Surge `Formula::GlobalData`): one for the audio
/// thread, one for UI display rendering.
pub struct FormulaHost {
    states: [SpinLock<HostState>; 2],
    wipe: [AtomicBool; 2],
}

impl core::fmt::Debug for FormulaHost {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("FormulaHost")
    }
}

static DEFAULT_HOST: SpinLock<Option<Arc<FormulaHost>>> = SpinLock::new(None);

const AUDIO: usize = 0;
const DISPLAY: usize = 1;

impl FormulaHost {
    pub fn new() -> Arc<Self> {
        Arc::new(FormulaHost {
            states: [
                SpinLock::new(HostState::new()),
                SpinLock::new(HostState::new()),
            ],
            wipe: [AtomicBool::new(false), AtomicBool::new(false)],
        })
    }

    /// The process-wide host [`FormulaProgram::compile`] uses.
    pub fn default_host() -> Arc<Self> {
        let mut g = DEFAULT_HOST.lock();
        match &*g {
            Some(h) => h.clone(),
            None => {
                let h = FormulaHost::new();
                *g = Some(h.clone());
                h
            }
        }
    }

    /// Surge `requestSharedDataWipe` (on patch load): clears the `shared` table of both states
    /// right before the next `init` runs in each.
    pub fn request_shared_wipe(&self) {
        self.wipe[AUDIO].store(true, Ordering::Relaxed);
        self.wipe[DISPLAY].store(true, Ordering::Relaxed);
    }
}

/// Builds the sandbox environment Surge gives `process` / `init`
/// (`LuaSupport::setSurgeFunctionEnvironment`): `print`, `surge`, `shared`, whitelisted base
/// functions, private copies of `math` / `string` / `table` / `bit`, and every `math` entry
/// flattened into the environment (so `sin`, `floor`, `clamp`, `pi` work unqualified).
fn make_sandbox(rt: &mut Runtime) -> TabId {
    let env = rt.heap.new_table();
    let g = rt.globals;
    let set = |rt: &mut Runtime, k: &str, v: Value| {
        let k = rt.heap.intern(k.as_bytes());
        rt.heap.tab_mut(env).set(Value::Str(k), v);
    };
    set(rt, "print", Value::Native(stdlib::NATIVE_PRINT));
    let gget = |rt: &mut Runtime, k: &str| -> Value {
        let k = rt.heap.intern(k.as_bytes());
        rt.heap.tab(g).get(Value::Str(k))
    };
    for name in ["surge", "shared"] {
        let v = gget(rt, name);
        set(rt, name, v);
    }
    for name in [
        "pairs",
        "ipairs",
        "unpack",
        "next",
        "type",
        "tostring",
        "tonumber",
        "setmetatable",
        "pcall",
        "xpcall",
        "error",
    ] {
        let v = gget(rt, name);
        if !v.is_nil() {
            set(rt, name, v);
        }
    }
    let entries = |rt: &Runtime, t: TabId| -> Vec<(Value, Value)> {
        let tab = rt.heap.tab(t);
        let mut v: Vec<(Value, Value)> = tab
            .arr
            .iter()
            .enumerate()
            .filter(|(_, x)| !x.is_nil())
            .map(|(i, x)| (Value::Num((i + 1) as f64), *x))
            .collect();
        v.extend(
            tab.map
                .keys
                .iter()
                .zip(tab.map.vals.iter())
                .filter(|(k, x)| !k.is_nil() && !x.is_nil())
                .map(|(k, x)| (*k, *x)),
        );
        v
    };
    for lib in ["math", "string", "table", "bit"] {
        if let Value::Table(src) = gget(rt, lib) {
            let copy = rt.heap.new_table();
            for (k, v) in entries(rt, src) {
                rt.heap.tab_mut(copy).set(k, v);
            }
            set(rt, lib, Value::Table(copy));
        }
    }
    if let Value::Table(m) = gget(rt, "math") {
        for (k, v) in entries(rt, m) {
            rt.heap.tab_mut(env).set(k, v);
        }
    }
    env
}

const LOAD_FAIL: &str = "Unable to determine process() or init() function!";

fn load_entry(rt: &mut Runtime, source: &str, ast: &Arc<ast::ChunkAst>) -> Result<Entry, String> {
    let (chunk, _) = rt
        .load_chunk(ast.clone())
        .map_err(|e| alloc::format!("{}\nLua evaluation error: {}", LOAD_FAIL, e))?;
    let g = rt.globals;
    let (kp, ki) = (Value::Str(rt.names.process), Value::Str(rt.names.init));
    let fetch = |rt: &mut Runtime, k: Value| -> Value {
        let v = rt.heap.tab(g).get(k);
        rt.heap.tab_mut(g).set(k, Value::Nil);
        match v {
            Value::Func(_) | Value::Native(_) => v,
            _ => Value::Nil,
        }
    };
    let process = fetch(rt, kp);
    let init = fetch(rt, ki);
    if process.is_nil() && init.is_nil() {
        rt.unload_chunk(chunk);
        return Err(String::from(LOAD_FAIL));
    }
    for f in [process, init] {
        if let Value::Func(id) = f {
            let env = make_sandbox(rt);
            if let Some(c) = rt.heap.fns[id as usize].as_mut() {
                c.env = env;
            }
        }
    }
    let roots = [rt.add_root(process), rt.add_root(init)];
    Ok(Entry {
        source: String::from(source),
        chunk,
        process,
        init,
        roots,
        refs: 1,
        known_bad: false,
        poisoned: false,
    })
}

// ----------------------------------------------------------------------------- program

/// Parsed formula source, shared by every LFO instance using it.
pub struct FormulaProgram {
    pub source: String,
    host: Arc<FormulaHost>,
    entry: [usize; 2],
}

impl core::fmt::Debug for FormulaProgram {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("FormulaProgram")
            .field("source", &self.source)
            .finish()
    }
}

impl FormulaProgram {
    /// Parse `code` and load it into the default host (runs its top-level code, binds
    /// `process` / `init`). Errors are Surge's "Unable to determine process() or init()".
    pub fn compile(code: &str) -> Result<Arc<FormulaProgram>, String> {
        Self::compile_in(code, &FormulaHost::default_host())
    }

    /// As [`compile`](Self::compile), into a specific host.
    pub fn compile_in(code: &str, host: &Arc<FormulaHost>) -> Result<Arc<FormulaProgram>, String> {
        let ast = parser::parse(code, "lua-script")
            .map_err(|e| alloc::format!("{}\nLua syntax error: {}", LOAD_FAIL, e))?;
        let ast = Arc::new(ast);
        let mut entry = [usize::MAX; 2];
        for kind in [AUDIO, DISPLAY] {
            let mut hs = host.states[kind].lock();
            let hs = &mut *hs;
            let rt = hs.rt.get_or_insert_with(Runtime::new);
            // Surge caches compiled functions by source hash: identical sources share them.
            if let Some(i) = hs
                .entries
                .iter()
                .position(|e| e.as_ref().is_some_and(|e| e.source == code))
            {
                if let Some(e) = hs.entries[i].as_mut() {
                    e.refs += 1;
                }
                entry[kind] = i;
                continue;
            }
            match load_entry(rt, code, &ast) {
                Ok(e) => {
                    let i = match hs.entries.iter().position(|e| e.is_none()) {
                        Some(i) => {
                            hs.entries[i] = Some(e);
                            i
                        }
                        None => {
                            hs.entries.push(Some(e));
                            hs.entries.len() - 1
                        }
                    };
                    entry[kind] = i;
                }
                Err(err) => {
                    if kind == DISPLAY {
                        release_entry(host, AUDIO, entry[AUDIO]);
                    }
                    return Err(err);
                }
            }
            rt.maybe_collect();
        }
        Ok(Arc::new(FormulaProgram {
            source: String::from(code),
            host: host.clone(),
            entry,
        }))
    }

    /// Whether the script defines `process` (the formula produces output).
    pub fn has_process(&self) -> bool {
        let hs = self.host.states[AUDIO].lock();
        hs.entries
            .get(self.entry[AUDIO])
            .and_then(|e| e.as_ref())
            .is_some_and(|e| !e.process.is_nil())
    }
}

fn release_entry(host: &FormulaHost, kind: usize, idx: usize) {
    let mut hs = host.states[kind].lock();
    let hs = &mut *hs;
    let Some(Some(e)) = hs.entries.get_mut(idx) else {
        return;
    };
    e.refs -= 1;
    if e.refs > 0 {
        return;
    }
    let (chunk, roots) = (e.chunk, e.roots);
    hs.entries[idx] = None;
    if let Some(rt) = hs.rt.as_mut() {
        rt.remove_root(roots[0]);
        rt.remove_root(roots[1]);
        rt.unload_chunk(chunk);
    }
}

impl Drop for FormulaProgram {
    fn drop(&mut self) {
        for kind in [AUDIO, DISPLAY] {
            release_entry(&self.host, kind, self.entry[kind]);
        }
    }
}

// ----------------------------------------------------------------------------- evaluator

/// Per-LFO-instance evaluator (Surge `Formula::EvaluatorState`).
#[derive(Debug, Default)]
pub struct FormulaEvaluator {
    pub program: Option<Arc<FormulaProgram>>,
    pub use_envelope: bool,
    pub use_amplitude: bool,
    pub use_rate: bool,
    pub retrigger_aeg: bool,
    pub retrigger_feg: bool,
    pub active_outputs: usize,
    /// Last runtime error (Surge `raisedError` / `error`); the caller takes it.
    pub error: Option<String>,
    /// False if the last `process()` produced a non-finite output (Surge `isFinite`).
    pub is_finite: bool,
    /// Display evaluators: labels from `state.labels` after `init`.
    pub labels: Option<FormulaLabels>,
    valid: bool,
    is_display: bool,
    /// Registry slot holding this evaluator's `state` table.
    state_root: Option<usize>,
}

fn set_f(rt: &mut Runtime, t: TabId, k: heap::StrId, v: f64) {
    rt.heap.tab_mut(t).set(Value::Str(k), Value::Num(v));
}

fn set_b(rt: &mut Runtime, t: TabId, k: heap::StrId, v: bool) {
    rt.heap.tab_mut(t).set(Value::Str(k), Value::Bool(v));
}

fn bool_or_number(rt: &Runtime, t: TabId, k: heap::StrId, def: bool) -> bool {
    match rt.heap.tab(t).get(Value::Str(k)) {
        Value::Bool(b) => b,
        Value::Num(n) => n != 0.0,
        Value::Str(s) => match lexer::str_to_number(rt.heap.str(s)) {
            Some(n) => n != 0.0,
            None => def,
        },
        _ => def,
    }
}

fn macros_table(rt: &mut Runtime, m: &[f32; 8]) -> Value {
    let t = rt.heap.new_table();
    rt.heap.tab_mut(t).arr = m.iter().map(|&x| Value::Num(x as f64)).collect();
    Value::Table(t)
}

impl FormulaEvaluator {
    pub fn new() -> Self {
        FormulaEvaluator {
            program: None,
            use_envelope: true,
            use_amplitude: true,
            use_rate: true,
            retrigger_aeg: false,
            retrigger_feg: false,
            active_outputs: 1,
            error: None,
            is_finite: true,
            labels: None,
            valid: false,
            is_display: false,
            state_root: None,
        }
    }

    /// True once `prepare` succeeded and no error has invalidated the evaluator.
    pub fn is_valid(&self) -> bool {
        self.valid
    }

    fn release_state(&mut self) {
        if let (Some(r), Some(p)) = (self.state_root.take(), self.program.as_ref()) {
            let kind = self.is_display as usize;
            let mut hs = p.host.states[kind].lock();
            if let Some(rt) = hs.rt.as_mut() {
                rt.remove_root(r);
            }
        }
    }

    /// Surge `prepareForEvaluation`: bind the program and run its `init(state)`.
    pub fn prepare(
        &mut self,
        program: Option<Arc<FormulaProgram>>,
        inputs: &FormulaInputs,
        is_display: bool,
    ) {
        self.release_state();
        self.program = program;
        self.is_display = is_display;
        self.valid = false;
        self.use_envelope = true;
        self.use_amplitude = true;
        self.use_rate = true;
        self.active_outputs = 1;
        self.is_finite = true;
        self.error = None;
        if is_display {
            self.labels = None;
        }
        let Some(p) = self.program.clone() else {
            return;
        };
        let kind = is_display as usize;
        let mut guard = p.host.states[kind].lock();
        let hs = &mut *guard;
        let Some(rt) = hs.rt.as_mut() else { return };
        if p.host.wipe[kind].swap(false, Ordering::Relaxed) {
            let sh = rt.shared;
            let t = rt.heap.tab_mut(sh);
            t.arr.clear();
            t.map = heap::LMap::default();
        }
        let Some(Some(entry)) = hs.entries.get_mut(p.entry[kind]) else {
            return;
        };
        // Surge: valid iff the (possibly error-stubbed) process global is a function
        let valid = !entry.process.is_nil() && !entry.known_bad;
        if valid {
            let n = &rt.names;
            let (k_macros, k_subs, k_sr, k_bs) =
                (n.macros, n.subscriptions, n.samplerate, n.block_size);
            let state = rt.heap.new_table();
            let subs = rt.heap.new_table();
            let subm = rt.heap.new_table();
            rt.heap
                .tab_mut(subs)
                .set(Value::Str(k_macros), Value::Table(subm));
            rt.heap
                .tab_mut(state)
                .set(Value::Str(k_subs), Value::Table(subs));
            let sr = if inputs.samplerate > 0.0 {
                inputs.samplerate as f64
            } else {
                48000.0
            };
            set_f(rt, state, k_sr, sr);
            set_f(rt, state, k_bs, FORMULA_BLOCK_SIZE);
            let mut state_v = Value::Table(state);
            let mut ok = true;
            if !entry.init.is_nil() {
                fill_init_fields(rt, state, inputs, is_display);
                match rt.call_top(entry.init, &[Value::Table(state)]) {
                    Ok(Some(Value::Table(t))) => state_v = Value::Table(t),
                    Ok(r) => {
                        ok = false;
                        state_v = r.unwrap_or(Value::Nil);
                        self.error = Some(String::from(
                            "The init() function must return a table.\nThis usually means that you didn't close the init() \
                             function with 'return state' before the 'end' statement.",
                        ));
                        entry.known_bad = true;
                    }
                    Err(e) => {
                        ok = false;
                        state_v = Value::Nil;
                        self.error =
                            Some(alloc::format!("Failed to evaluate init() function!\n{}", e));
                        entry.known_bad = true;
                    }
                }
            }
            self.state_root = Some(rt.add_root(state_v));
            self.valid = ok;
            if let Value::Table(st) = state_v {
                let n = &rt.names;
                let (ka, ke, kr, kl) = (n.use_amplitude, n.use_envelope, n.use_rate, n.labels);
                self.use_amplitude = bool_or_number(rt, st, ka, true);
                self.use_envelope = bool_or_number(rt, st, ke, true);
                self.use_rate = bool_or_number(rt, st, kr, true);
                if is_display {
                    if let Value::Table(lt) = rt.heap.tab(st).get(Value::Str(kl)) {
                        let mut labels = FormulaLabels::default();
                        for (name, dest) in [
                            ("amplitude", &mut labels.amplitude),
                            ("deform", &mut labels.deform),
                            ("phase", &mut labels.phase),
                            ("rate", &mut labels.rate),
                        ] {
                            let k = rt.heap.intern(name.as_bytes());
                            let v = rt.heap.tab(lt).get(Value::Str(k));
                            if matches!(v, Value::Str(_) | Value::Num(_)) {
                                if let Ok(s) = rt.tostr_val(v) {
                                    *dest = String::from_utf8_lossy(rt.heap.str(s)).into_owned();
                                }
                            }
                        }
                        self.labels = Some(labels);
                    }
                }
            }
        }
        if is_display {
            stdlib::random_seed(&mut rt.rng, 8675309.0);
        }
        rt.maybe_collect();
    }

    /// Surge `Formula::valueAt`: run `process(state)` and fill `out`.
    pub fn value_at(
        &mut self,
        phase_int: i32,
        phase_frac: f32,
        inputs: &FormulaInputs,
        out: &mut [f32; MAX_FORMULA_OUTPUTS],
    ) {
        *out = [0.0; MAX_FORMULA_OUTPUTS];
        self.active_outputs = 1;
        if !self.valid {
            return;
        }
        let (Some(p), Some(root)) = (self.program.clone(), self.state_root) else {
            return;
        };
        let kind = self.is_display as usize;
        let mut guard = p.host.states[kind].lock();
        let hs = &mut *guard;
        let Some(rt) = hs.rt.as_mut() else { return };
        let Some(Some(entry)) = hs.entries.get_mut(p.entry[kind]) else {
            return;
        };
        if entry.poisoned {
            // the error stub returns 0: a plain number result
            self.is_finite = true;
            return;
        }
        let Value::Table(state) = rt.roots[root] else {
            self.valid = false;
            return;
        };
        fill_process_fields(rt, state, phase_int, phase_frac, inputs, self.is_display);
        let res = rt.call_top(entry.process, &[Value::Table(state)]);
        self.is_finite = true;
        let mut finite = true;
        let mut check = |x: f64| -> f32 {
            let f = x as f32;
            if f.is_finite() {
                f
            } else {
                finite = false;
                0.0
            }
        };
        match res {
            Ok(Some(Value::Num(r))) => {
                out[0] = check(r);
            }
            Ok(Some(Value::Table(st))) => {
                rt.set_root(root, Value::Table(st));
                let n = &rt.names;
                let ko = n.output;
                let outv = rt.heap.tab(st).get(Value::Str(ko));
                match outv {
                    Value::Num(x) => out[0] = check(x),
                    Value::Str(s) if lexer::str_to_number(rt.heap.str(s)).is_some() => {
                        out[0] = check(lexer::str_to_number(rt.heap.str(s)).unwrap_or(0.0));
                    }
                    Value::Table(ot) => {
                        let tab = rt.heap.tab(ot);
                        let mut pairs: Vec<(Value, Value)> = tab
                            .arr
                            .iter()
                            .enumerate()
                            .filter(|(_, v)| !v.is_nil())
                            .map(|(i, v)| (Value::Num((i + 1) as f64), *v))
                            .collect();
                        pairs.extend(
                            tab.map
                                .keys
                                .iter()
                                .zip(tab.map.vals.iter())
                                .filter(|(k, v)| !k.is_nil() && !v.is_nil())
                                .map(|(k, v)| (*k, *v)),
                        );
                        let mut len: i64 = 0;
                        for (k, v) in pairs {
                            let mut idx: i64 = match rt.to_number(k) {
                                Some(x) => x as i64,
                                None => -1,
                            };
                            if idx <= 0 || idx > MAX_FORMULA_OUTPUTS as i64 {
                                let mut m = alloc::format!(
                                    "Error with vector output!\nThe vector output must be a table with maximum size {}. Your table contained ",
                                    MAX_FORMULA_OUTPUTS
                                );
                                if idx == -1 {
                                    m.push_str("a non-integer index!");
                                }
                                if idx > MAX_FORMULA_OUTPUTS as i64 {
                                    m.push_str("an index larger than the maximum table size!");
                                }
                                self.error = Some(m);
                                entry.known_bad = true;
                                self.valid = false;
                                idx = 0;
                            }
                            if idx > 0 {
                                out[idx as usize - 1] = check(rt.to_number(v).unwrap_or(0.0));
                            }
                            len = len.max(idx - 1);
                        }
                        self.active_outputs = (len + 1) as usize;
                    }
                    _ => {
                        self.error = Some(String::from(
                            "You must define the 'output' field in the returned table as a number or a float array!",
                        ));
                        entry.known_bad = true;
                        self.valid = false;
                    }
                }
                let n = &rt.names;
                let (ka, ke, kra, krf, kc) = (
                    n.use_amplitude,
                    n.use_envelope,
                    n.retrigger_aeg,
                    n.retrigger_feg,
                    n.clamp_output,
                );
                self.use_amplitude = bool_or_number(rt, st, ka, true);
                self.use_envelope = bool_or_number(rt, st, ke, true);
                self.retrigger_aeg = bool_or_number(rt, st, kra, false);
                self.retrigger_feg = bool_or_number(rt, st, krf, false);
                if bool_or_number(rt, st, kc, true) {
                    for o in out.iter_mut().take(8) {
                        *o = limitpm1(*o);
                    }
                }
            }
            Ok(_) => {
                self.error = Some(String::from(
                    "Return of your Lua function must be a number or a table!",
                ));
                self.valid = false;
                entry.poisoned = true;
            }
            Err(e) => {
                self.error = Some(alloc::format!(
                    "Failed to evaluate the process() function!\n{}",
                    e
                ));
                self.valid = false;
                entry.poisoned = true;
            }
        }
        self.is_finite = finite;
        rt.maybe_collect();
    }
}

impl Drop for FormulaEvaluator {
    fn drop(&mut self) {
        self.release_state();
    }
}

fn fill_init_fields(rt: &mut Runtime, st: TabId, i: &FormulaInputs, is_display: bool) {
    let n = &rt.names;
    let nums = [
        (n.delay, i.del as f64),
        (n.attack, i.a as f64),
        (n.hold, i.h as f64),
        (n.decay, i.dec as f64),
        (n.sustain, i.s as f64),
        (n.release, i.r as f64),
        (n.rate, i.rate as f64),
        (n.startphase, i.phase as f64),
        (n.deform, i.deform as f64),
        (n.amplitude, i.amp as f64),
        (n.tempo, i.tempo as f64),
        (n.songpos, i.songpos),
        (n.pb_range_up, i.pbrange_up as f64),
        (n.pb_range_dn, i.pbrange_dn as f64),
        (n.mpe_bendrange, i.mpebendrange as f64),
    ];
    let voice = [
        (n.channel, i.channel as f64),
        (n.key, i.key as f64),
        (n.velocity, i.velocity as f64),
        (n.voice_id, i.voice_order_at_create as f64),
        (n.tuned_key, i.tunedkey as f64),
    ];
    let ints = [
        (n.voice_count, (i.active_voice_count + 1) as f64),
        (n.poly_limit, i.polylimit as f64),
        (n.scene_mode, i.scenemode as f64),
        (n.play_mode, i.polymode as f64),
        (n.split_point, i.splitpoint as f64),
        (n.lfo_id, i.lfo_id as f64),
    ];
    let bools = [
        (n.is_playing, i.is_playing),
        (n.mpe_enabled, i.mpeenabled),
        (n.is_voice, i.is_voice),
        (n.is_rendering_to_ui, is_display),
        (n.clamp_output, true),
        (n.use_amplitude, true),
        (n.use_envelope, true),
        (n.use_rate, true),
        (n.retrigger_aeg, false),
        (n.retrigger_feg, false),
    ];
    let (k_released, k_macros) = (n.released, n.macros);
    for (k, v) in nums {
        set_f(rt, st, k, v);
    }
    if i.is_voice {
        for (k, v) in voice {
            set_f(rt, st, k, v);
        }
        set_b(rt, st, k_released, i.released);
    }
    for (k, v) in ints {
        set_f(rt, st, k, v);
    }
    for (k, v) in bools {
        set_b(rt, st, k, v);
    }
    let m = macros_table(rt, &i.macrovalues);
    rt.heap.tab_mut(st).set(Value::Str(k_macros), m);
}

fn fill_process_fields(
    rt: &mut Runtime,
    st: TabId,
    phase_int: i32,
    phase_frac: f32,
    i: &FormulaInputs,
    is_display: bool,
) {
    let n = &rt.names;
    let nums = [
        (n.intphase, phase_int as f64),
        (n.cycle, phase_int as f64),
        (n.delay, i.del as f64),
        (n.decay, i.dec as f64),
        (n.attack, i.a as f64),
        (n.hold, i.h as f64),
        (n.sustain, i.s as f64),
        (n.release, i.r as f64),
        (n.rate, i.rate as f64),
        (n.startphase, i.phase as f64),
        (n.amplitude, i.amp as f64),
        (n.deform, i.deform as f64),
        (n.phase, phase_frac as f64),
        (n.tempo, i.tempo as f64),
        (n.songpos, i.songpos),
        (n.pb, i.pitchbend as f64),
        (n.pb_range_up, i.pbrange_up as f64),
        (n.pb_range_dn, i.pbrange_dn as f64),
        (n.chan_at, i.aftertouch as f64),
        (n.cc_mw, i.modwheel as f64),
        (n.cc_breath, i.breath as f64),
        (n.cc_expr, i.expression as f64),
        (n.cc_sus, i.sustain as f64),
        (n.lowest_key, i.lowest_key as f64),
        (n.highest_key, i.highest_key as f64),
        (n.latest_key, i.latest_key as f64),
        (n.mpe_bendrange, i.mpebendrange as f64),
        (n.voice_count, (i.active_voice_count + 1) as f64),
        (n.poly_limit, i.polylimit as f64),
        (n.scene_mode, i.scenemode as f64),
        (n.play_mode, i.polymode as f64),
        (n.split_point, i.splitpoint as f64),
        (n.lfo_id, i.lfo_id as f64),
    ];
    let bools = [
        (n.is_playing, i.is_playing),
        (n.is_rendering_to_ui, is_display),
        (n.mpe_enabled, i.mpeenabled),
        (n.retrigger_aeg, false),
        (n.retrigger_feg, false),
    ];
    let voice_nums = [
        (n.key, i.key as f64),
        (n.velocity, i.velocity as f64),
        (n.rel_velocity, i.releasevelocity as f64),
        (n.channel, i.channel as f64),
        (n.tuned_key, i.tunedkey as f64),
        (n.poly_at, i.polyat as f64),
        (n.mpe_bend, i.mpebend as f64),
        (n.mpe_timbre, i.mpetimbre as f64),
        (n.mpe_pressure, i.mpepressure as f64),
        (n.voice_id, i.voice_order_at_create as f64),
    ];
    let (k_is_voice, k_released, k_macros) = (n.is_voice, n.released, n.macros);
    for (k, v) in nums {
        set_f(rt, st, k, v);
    }
    for (k, v) in bools {
        set_b(rt, st, k, v);
    }
    if i.is_voice {
        for (k, v) in voice_nums {
            set_f(rt, st, k, v);
        }
        set_b(rt, st, k_is_voice, true);
        set_b(rt, st, k_released, i.released);
    } else {
        set_b(rt, st, k_is_voice, false);
    }
    let m = macros_table(rt, &i.macrovalues);
    rt.heap.tab_mut(st).set(Value::Str(k_macros), m);
}
