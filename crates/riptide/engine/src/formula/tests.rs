// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the formula modulator. Several cases port Surge XT's `UnitTestsLUA.cpp`
//! (GPL-3.0-or-later, (c) Surge Synth Team); the fixture test runs every formula from the
//! factory / third-party patch libraries and formula modulator presets.
use super::fixtures::FIXTURES;
use super::*;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

const INIT_FORMULA: &str = "function init(state)
    -- This function is called when each Formula modulator is created (voice on, etc.)
    -- and allows you to adjust the state with pre-calculated values.
    return state
end

function process(state)
    -- This is the per-block 'process()' function.
    -- You must set the output value for the state and return it.
    -- See the tutorial patches for more info.

    state.output = state.phase * 2 - 1

    return state
end";

fn voice_inputs(key: i32, voice: i64) -> FormulaInputs {
    FormulaInputs {
        del: 0.0,
        a: 0.2,
        h: 0.1,
        dec: 0.4,
        s: 0.7,
        r: 0.3,
        rate: 0.5,
        amp: 1.0,
        phase: 0.25,
        deform: 0.3,
        tempo: 120.0,
        songpos: 0.0,
        is_playing: true,
        is_voice: true,
        lfo_id: 1,
        key,
        channel: 0,
        velocity: 100,
        releasevelocity: 64,
        voice_order_at_create: voice,
        tunedkey: key as f32,
        polylimit: 16,
        macrovalues: [0.5, 0.25, 0.75, 0.1, 0.9, 0.0, 1.0, 0.33],
        pbrange_up: 2.0,
        pbrange_dn: 2.0,
        modwheel: 0.2,
        highest_key: 72.0,
        lowest_key: 48.0,
        latest_key: key as f32,
        samplerate: 48000.0,
        ..Default::default()
    }
}

/// Runs `blocks` process calls, advancing the phase by `dphase` per block like the LFO does.
/// Returns (phase, outputs) per block.
fn run(
    ev: &mut FormulaEvaluator,
    inputs: &mut FormulaInputs,
    blocks: usize,
    dphase: f32,
    release_at: Option<usize>,
) -> Vec<(f32, [f32; 16])> {
    let mut res = Vec::new();
    let mut phase = 0.0f32;
    let mut iphase = 0;
    for b in 0..blocks {
        if Some(b) == release_at {
            inputs.released = true;
        }
        inputs.songpos = b as f64 * 0.01;
        let mut out = [0.0; 16];
        ev.value_at(iphase, phase, inputs, &mut out);
        res.push((phase, out));
        phase += dphase;
        if phase >= 1.0 {
            phase -= 1.0;
            iphase += 1;
        }
    }
    res
}

fn run_formula(host: &Arc<FormulaHost>, src: &str, deform: f32) -> Vec<(f32, [f32; 16])> {
    let p = FormulaProgram::compile_in(src, host).expect("compiles");
    let mut inputs = voice_inputs(60, 1);
    inputs.deform = deform;
    let mut ev = FormulaEvaluator::new();
    ev.prepare(Some(p), &inputs, false);
    assert!(ev.error.is_none(), "{:?}", ev.error);
    let r = run(&mut ev, &mut inputs, 5 * 32, 0.0321, None);
    assert!(ev.error.is_none(), "{:?}", ev.error);
    r
}

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-5 * (1.0 + a.abs().max(b.abs()))
}

#[test]
fn default_formula() {
    let host = FormulaHost::new();
    for (ph, o) in run_formula(&host, INIT_FORMULA, 0.0) {
        assert!(approx(o[0], ph * 2.0 - 1.0), "{} {}", ph, o[0]);
    }
    // through the default host too
    let p = FormulaProgram::compile(INIT_FORMULA).unwrap();
    assert!(p.has_process());
    let mut ev = FormulaEvaluator::new();
    let mut inp = voice_inputs(60, 1);
    ev.prepare(Some(p), &inp, false);
    let mut out = [0.0; 16];
    ev.value_at(0, 0.75, &inp, &mut out);
    assert!(approx(out[0], 0.5));
    assert_eq!(ev.active_outputs, 1);
    assert!(ev.use_envelope && ev.use_amplitude && !ev.retrigger_aeg && !ev.retrigger_feg);
    inp.released = true;
    ev.value_at(3, 0.25, &inp, &mut out);
    assert!(approx(out[0], -0.5));
}

#[test]
fn no_program_outputs_zero() {
    let mut ev = FormulaEvaluator::new();
    let inp = voice_inputs(60, 1);
    ev.prepare(None, &inp, false);
    let mut out = [1.0; 16];
    ev.value_at(0, 0.5, &inp, &mut out);
    assert_eq!(out, [0.0; 16]);
}

#[test]
fn surge_basic_formula_evaluation() {
    let host = FormulaHost::new();
    for (ph, o) in run_formula(
        &host,
        "function process(state)\n state.output = state.phase\n return state\nend",
        0.0,
    ) {
        assert!(approx(o[0], ph));
    }
    for (ph, o) in run_formula(&host, "function process(state)\n state.output = math.sin( state.phase * 3.14159 * 2 )\n return state\nend", 0.0) {
        assert!(approx(o[0], (ph as f64 * 3.14159 * 2.0).sin() as f32));
    }
    let deform_src = "function process(state)
    p = state.phase
    d = state.deform
    r = math.pow( p, 3 * d + 1) * 2 - 1
    state.output = r
    return state
end";
    for id in 0..=10 {
        let def = id as f32 / 10.0;
        let pe = 3.0 * def + 1.0;
        for (ph, o) in run_formula(&host, deform_src, def) {
            assert!(approx(o[0], ph.powf(pe) * 2.0 - 1.0));
        }
    }
    let vec_src = "function process(state)
    p = state.phase
    r = { }
    r[1] = p < 0.5 and 1 or -1
    r[2] = p < 0.5 and -1 or 1
    r[3] = 0.72;
    state.output = r
    return state
end";
    for (ph, o) in run_formula(&host, vec_src, 0.0) {
        let s1 = if ph < 0.5 { 1.0 } else { -1.0 };
        assert_eq!(o[0], s1);
        assert_eq!(o[1], -s1);
        assert!(approx(o[2], 0.72));
    }
}

#[test]
fn surge_init_and_clamping() {
    let host = FormulaHost::new();
    let src = "function init(state)\n state.av = 0.762\n return state\nend\nfunction process(state)\n state.output = state.av\n return state\nend";
    for (_, o) in run_formula(&host, src, 0.0) {
        assert!(approx(o[0], 0.762));
    }
    let src = "function process(state)\n state.output = state.phase * 3 - 1.5\n return state\nend";
    for (_, o) in run_formula(&host, src, 0.0) {
        assert!((-1.0..=1.0).contains(&o[0]));
    }
    let src = "function init(state)\n state.clamp_output = false\n return state\nend\nfunction process(state)\n state.output = state.phase * 3 - 1.5\n return state\nend";
    let mut oob = 0;
    for (_, o) in run_formula(&host, src, 0.0) {
        if o[0] > 1.0 || o[0] < -1.0 {
            oob += 1;
        }
        assert!((-1.5..=1.5).contains(&o[0]));
    }
    assert!(oob > 0);
}

#[test]
fn surge_nan_clamper() {
    let host = FormulaHost::new();
    let src = "function init(state)\n state.depth = 0\n return state\nend\nfunction process(state)\n state.output = (state.phase * 2 - 1) / state.depth\n return state\nend";
    let p = FormulaProgram::compile_in(src, &host).unwrap();
    let mut ev = FormulaEvaluator::new();
    let inp = voice_inputs(60, 1);
    ev.prepare(Some(p), &inp, false);
    let mut out = [0.0; 16];
    ev.value_at(0, 0.3, &inp, &mut out);
    assert_eq!(out[0], 0.0);
    assert!(!ev.is_finite);
}

#[test]
fn surge_bitops() {
    let host = FormulaHost::new();
    for (_, o) in run_formula(
        &host,
        "function process(state)\n state.output = bit.tobit(0xffffffff)\n return state\nend",
        0.0,
    ) {
        assert_eq!(o[0], -1.0);
    }
}

#[test]
fn surge_shared_table() {
    // persists across runs
    let host = FormulaHost::new();
    let src = "function init(state)
    state.clamp_output = false
    if shared.count == nil then
        shared.count = 0
    end
    return state
end

function process(state)
    state.output = shared.count
    shared.count = shared.count + 1
    return state
end";
    let first = run_formula(&host, src, 0.0);
    let second = run_formula(&host, src, 0.0);
    for (i, (_, o)) in second.iter().enumerate() {
        assert_eq!(o[0], (first.len() + i) as f32);
    }

    // namespaced by lfo_id across different formulas
    let host = FormulaHost::new();
    let a = "function init(state)
    shared[state.lfo_id] = shared[state.lfo_id] or {}
    shared[state.lfo_id].val = 0.25
    return state
end
function process(state)
    state.output = shared[state.lfo_id].val
    return state
end";
    let b = "function init(state)
    shared[state.lfo_id] = shared[state.lfo_id] or {}
    if shared[state.lfo_id].val == nil then
        shared[state.lfo_id].val = 0.75
    end
    return state
end
function process(state)
    state.output = shared[state.lfo_id].val
    return state
end";
    let pa = FormulaProgram::compile_in(a, &host).unwrap();
    let pb = FormulaProgram::compile_in(b, &host).unwrap();
    let mut ia = voice_inputs(60, 1);
    ia.lfo_id = 1;
    let mut ib = voice_inputs(60, 2);
    ib.lfo_id = 2;
    let mut ea = FormulaEvaluator::new();
    let mut eb = FormulaEvaluator::new();
    ea.prepare(Some(pa), &ia, false);
    eb.prepare(Some(pb), &ib, false);
    for (_, o) in run(&mut ea, &mut ia, 10, 0.03, None) {
        assert_eq!(o[0], 0.25);
    }
    for (_, o) in run(&mut eb, &mut ib, 10, 0.03, None) {
        assert_eq!(o[0], 0.75);
    }

    // wiped by request_shared_wipe
    let host = FormulaHost::new();
    let a = "-- Script A\nfunction init(state)\n shared.val = 0.25\n return state\nend\nfunction process(state)\n state.output = shared.val\n return state\nend";
    let b = "-- Script B\nfunction init(state)\n if shared.val == nil then\n shared.val = 0.75\n end\n return state\nend\nfunction process(state)\n state.output = shared.val\n return state\nend";
    for (_, o) in run_formula(&host, a, 0.0) {
        assert_eq!(o[0], 0.25);
    }
    host.request_shared_wipe();
    for (_, o) in run_formula(&host, b, 0.0) {
        assert_eq!(o[0], 0.75);
    }
}

/// Runs a chunk in a fresh runtime and returns `tostring` of its first result.
fn eval_chunk(src: &str) -> Result<String, String> {
    let ast = parser::parse(src, "lua-script")?;
    let mut rt = Runtime::new();
    let (_, v) = rt.load_chunk(Arc::new(ast))?;
    let v = v.unwrap_or(Value::Nil);
    let s = rt
        .tostr_val(v)
        .map_err(|_| String::from("tostring failed"))?;
    Ok(String::from_utf8_lossy(rt.heap.str(s)).into_owned())
}

fn ev(src: &str) -> String {
    match eval_chunk(src) {
        Ok(s) => s,
        Err(e) => panic!("{}\n--- in:\n{}", e, src),
    }
}

#[test]
fn surge_prelude_selftest() {
    // Surge's src/lua/formula_prelude_test.lua, run in the global environment.
    let src = r#"
    a = surge.mod.ClockDivider:new()
    if (a.numerator ~= 1 and a.denominator ~= 1) then error("Incorrect constructor of Clock a", 2) end
    b = surge.mod.ClockDivider:new { numerator = 3 }
    c = surge.mod.ClockDivider:new { numerator = 5, denominator = 2 }
    dphase = 1.5 / 13
    iphase = 0
    phase = 0.0
    tick = {}
    tick["a"] = 0
    tick["b"] = 0
    tick["c"] = 0
    while (iphase < 3) do
        a:tick(iphase, phase)
        b:tick(iphase, phase)
        c:tick(iphase, phase)
        tick["a"] = tick["a"] + (a.newbeat and 1 or 0)
        tick["b"] = tick["b"] + (b.newbeat and 1 or 0)
        tick["c"] = tick["c"] + (c.newbeat and 1 or 0)
        phase = phase + dphase
        if (phase > 1) then
            phase = phase - 1
            iphase = iphase + 1
        end
    end
    en = surge.mod.AHDEnvelope:new { a = 0.2, h = 0.3, d = 0.1 }
    assert(en:at(0) == 0, "Bad Start Envelope")
    assert(math.abs(en:at(0.05) - 0.25) < 0.001, "Bad Climb")
    assert(en:at(0.25) == 1, "Bad Hold")
    assert(math.abs(en:at(0.525) - 0.75) < 0.001, "Bad Drop")
    return tick.a .. "," .. tick.b .. "," .. tick.c .. "," .. math.clamp(5, 0, 1) .. "," .. math.gcd(12, 18)
    "#;
    assert_eq!(ev(src), "3,9,8,1,6");
}

#[test]
fn lua_semantics() {
    assert_eq!(ev("return 1 + 2 * 3 ^ 2"), "19");
    assert_eq!(ev("return -2 ^ 2"), "-4");
    assert_eq!(ev("return 7 % 3, -7 % 3"), "1");
    assert_eq!(ev("return -7 % 3"), "2");
    assert_eq!(ev("return 5.5 % -2"), "-0.5");
    assert_eq!(ev("return 1 / 3"), "0.33333333333333");
    assert_eq!(ev("return 1e15"), "1e+15");
    assert_eq!(ev("return 2^53"), "9.007199254741e+15");
    assert_eq!(ev("return 100000000000000"), "1e+14");
    assert_eq!(ev("return 12345678901234"), "12345678901234");
    assert_eq!(ev("return 0.1"), "0.1");
    assert_eq!(ev("return -0.0"), "-0");
    assert_eq!(ev("return 1/0"), "inf");
    assert_eq!(ev("return 'a' .. 1 .. 2.5"), "a12.5");
    assert_eq!(ev("return '10' + 5"), "15");
    assert_eq!(ev("return 0x10 + 0xA"), "26");
    assert_eq!(ev("return #'hello' + #{1, 2, 3}"), "8");
    assert_eq!(ev("return 1 < 2 and 'yes' or 'no'"), "yes");
    assert_eq!(ev("return nil or false"), "false");
    assert_eq!(ev("return not nil"), "true");
    assert_eq!(ev("return 'abc' < 'abd'"), "true");
    assert_eq!(ev("local t = {} t[1.0] = 'x' return t[1]"), "x");
    assert_eq!(
        ev("local a, b, c = (function() return 1, 2, 3 end)() return a + b + c"),
        "6"
    );
    assert_eq!(
        ev("local a, b = ((function() return 1, 2 end)()) return tostring(b)"),
        "nil"
    );
    assert_eq!(
        ev("local t = {(function() return 1, 2, 3 end)()} return #t"),
        "3"
    );
    assert_eq!(
        ev("local t = {(function() return 1, 2, 3 end)(), 9} return #t"),
        "2"
    );
    assert_eq!(
        ev("local function f(...) return select('#', ...) end return f(1, nil, 3)"),
        "3"
    );
    assert_eq!(
        ev("local function f(...) local a, b = ... return b end return f(4, 5)"),
        "5"
    );
    assert_eq!(
        ev("local s = 0 for i = 10, 1, -2 do s = s + i end return s"),
        "30"
    );
    assert_eq!(ev("local s = 0 for i = 1, 3 do for j = 1, 3 do if j == 2 then break end s = s + j end end return s"), "3");
    assert_eq!(
        ev("local i = 0 repeat local k = i i = i + 1 until k >= 4 return i"),
        "5"
    );
    assert_eq!(
        ev("local i = 0 while true do i = i + 1 if i > 6 then break end end return i"),
        "7"
    );
    assert_eq!(ev("local t = {} for i = 1, 3 do t[i] = function() return i end end return t[1]() + t[3]()"), "4");
    assert_eq!(
        ev("local function counter() local n = 0 return function() n = n + 1 return n end end local c = counter() c() c() local d = counter() return c() * 10 + d()"),
        "31"
    );
    assert_eq!(ev("local function fib(n) if n < 2 then return n end return fib(n-1) + fib(n-2) end return fib(15)"), "610");
    assert_eq!(ev("local t = {a = 1, b = 2, 10, 20} local s = 0 for k, v in pairs(t) do s = s + v end return s"), "33");
    assert_eq!(ev("local t = {5, 6, 7, nil, 9} local s = 0 for i, v in ipairs(t) do s = s + i end return s"), "6");
    assert_eq!(ev("local t = {} t.x = 1 t.y = 2 t.x = nil local n = 0 for k in pairs(t) do n = n + 1 end return n"), "1");
    assert_eq!(ev("local a, b = 1, 2 a, b = b, a return a .. b"), "21");
    assert_eq!(
        ev("local t = {1, 2} local i = 1 i, t[i] = i + 1, 20 return t[1] .. ',' .. tostring(t[2])"),
        "20,2"
    );
    assert_eq!(
        ev("return type(nil) .. type(1) .. type('') .. type({}) .. type(print)"),
        "nilnumberstringtablefunction"
    );
    assert_eq!(ev("return tonumber('  0x1F  ') + tonumber('1e2') + (tonumber('z') or 0) + tonumber('ff', 16)"), "386");
    assert_eq!(
        ev("return math.floor(-3.5) .. math.ceil(-3.5) .. math.max(1, 5, 3) .. math.min(4, 2)"),
        "-4-352"
    );
    assert_eq!(
        ev("return math.log(8, 2) .. ' ' .. math.log10(1000) .. ' ' .. math.fmod(7, 3)"),
        "3 3 1"
    );
    assert_eq!(
        ev("local a, b = math.modf(3.7) return a .. ' ' .. string.format('%.1f', b)"),
        "3 0.7"
    );
    assert_eq!(
        ev("local m, e = math.frexp(8) return m .. ' ' .. e"),
        "0.5 4"
    );
    assert_eq!(ev("return math.huge > 1e308, -math.huge"), "true");
    assert_eq!(ev("return bit.band(0xff, 0x0f) .. bit.bor(1, 2, 4) .. bit.bxor(5, 3) .. bit.lshift(1, 4) .. bit.rshift(-1, 28) .. bit.arshift(-16, 2)"), "15761615-4");
    assert_eq!(
        ev("return bit.tohex(255) .. bit.tohex(-1, -4) .. bit.bnot(0)"),
        "000000ffFFFF-1"
    );
    assert_eq!(
        ev("return bit.tobit(2^32 + 5) .. ' ' .. bit.rol(1, 33)"),
        "5 2"
    );
}

#[test]
fn lua_strings_and_tables() {
    assert_eq!(ev("return ('hello'):sub(2, 4) .. ('hello'):sub(-3) .. ('x'):rep(3) .. ('AbC'):lower() .. ('AbC'):upper()"), "elllloxxxabcABC");
    assert_eq!(
        ev("return ('hello'):byte(1) + #string.char(72, 105)"),
        "106"
    );
    assert_eq!(ev("return string.format('%d ms', 12.7) .. '|' .. string.format('%.2f s', 1.005) .. '|' .. string.format('%5.1f|%-4d|%03d', 3.14159, 7, 5)"), "12 ms|1.00 s|  3.1|7   |005");
    assert_eq!(
        ev("return string.format('%g %g %g %e', 0.0001, 1e20, 123456, 1234.5)"),
        "0.0001 1e+20 123456 1.234500e+03"
    );
    assert_eq!(
        ev("return string.format('%s=%q %x %X %5s %%', 'k', 'a\"b', 255, 255, 'ab')"),
        "k=\"a\\\"b\" ff FF    ab %"
    );
    assert_eq!(ev("return ('123A456B789C*0#D'):find('*')"), "13");
    assert_eq!(ev("return ('123A456B789C*0#D'):find('#', 1, true)"), "15");
    assert_eq!(ev("return ('hello world'):find('o w')"), "5");
    assert_eq!(
        ev("local a, b = ('hello world'):find('w%a+') return a .. '-' .. b"),
        "7-11"
    );
    assert_eq!(
        ev("return ('key = value'):match('^(%w+)%s*=%s*(%w+)$')"),
        "key"
    );
    assert_eq!(
        ev("local k, v = ('key = value'):match('(%w+)%s*=%s*(%w+)') return v"),
        "value"
    );
    assert_eq!(ev("return (('hello world'):gsub('o', '0'))"), "hell0 w0rld");
    assert_eq!(
        ev("local s, n = ('abc'):gsub('%w', '%0%0') return s .. n"),
        "aabbcc3"
    );
    assert_eq!(
        ev("return (('$x and $y'):gsub('%$(%w+)', {x = 'X', y = 1}))"),
        "X and 1"
    );
    assert_eq!(
        ev("return (('a,b,,c'):gsub('[^,]+', function(w) return w:upper() end))"),
        "A,B,,C"
    );
    assert_eq!(ev("local t = {} for w in ('one two three'):gmatch('%a+') do t[#t + 1] = w end return table.concat(t, '+')"), "one+two+three");
    assert_eq!(ev("return ('f(a(b)c)d'):match('%b()')"), "(a(b)c)");
    assert_eq!(ev("return ('THE (quick) fox'):find('%f[%a]%a+', 5)"), "6");
    assert_eq!(ev("local t = {} table.insert(t, 'a') table.insert(t, 'c') table.insert(t, 2, 'b') return table.concat(t)"), "abc");
    assert_eq!(ev("local t = {1, 2, 3} local r = table.remove(t, 1) return r .. table.concat(t, ',') .. #t"), "12,32");
    assert_eq!(ev("local t = {1, 2, 3} table.remove(t) return #t"), "2");
    assert_eq!(
        ev("local t = {5, 2, 8, 1, 9, 3, 7, 4, 6, 0} table.sort(t) return table.concat(t)"),
        "0123456789"
    );
    assert_eq!(ev("local t = {5, 2, 8, 1, 9} table.sort(t, function(a, b) return a > b end) return table.concat(t)"), "98521");
    assert_eq!(
        ev("local t = {} for i = 1, 200 do t[i] = (i * 7919) % 211 end table.sort(t) for i = 2, 200 do assert(t[i-1] <= t[i]) end return t[1] .. ' ' .. t[200]"),
        "1 210"
    );
    assert_eq!(ev("local t = {{k = 3}, {k = 1}, {k = 2}} table.sort(t, function(a, b) return a.k < b.k end) return t[1].k .. t[2].k .. t[3].k"), "123");
    assert_eq!(ev("return unpack({1, 2, 3})"), "1");
    assert_eq!(ev("return select(2, unpack({1, 2, 3}))"), "2");
    assert_eq!(ev("return select(-1, 1, 2, 3)"), "3");
}

#[test]
fn lua_metatables_and_errors() {
    let src = "local V = {} V.__index = V
    function V.new(x, y) return setmetatable({x = x, y = y}, V) end
    function V.__add(a, b) return V.new(a.x + b.x, a.y + b.y) end
    function V.__eq(a, b) return a.x == b.x and a.y == b.y end
    function V.__lt(a, b) return a.x < b.x end
    function V.__tostring(v) return '(' .. v.x .. ',' .. v.y .. ')' end
    function V:len2() return self.x * self.x + self.y * self.y end
    local a = V.new(1, 2) + V.new(3, 4)
    local calls = setmetatable({}, {__call = function(self, k) return k * 2 end})
    local log = {}
    local p = setmetatable({}, {__newindex = function(t, k, v) rawset(t, k, v * 10) end})
    p.z = 3
    return tostring(a) .. a:len2() .. tostring(V.new(1,1) == V.new(1,1)) .. tostring(V.new(1,0) < V.new(2,0)) .. calls(21) .. p.z";
    assert_eq!(ev(src), "(4,6)52truetrue4230");
    assert_eq!(
        ev("local ok, e = pcall(function() error('boom') end) return tostring(ok) .. ' ' .. e"),
        "false [string \"lua-script\"]:1: boom"
    );
    assert_eq!(
        ev("local ok, e = pcall(function() error({code = 5}) end) return e.code"),
        "5"
    );
    assert_eq!(
        ev("local ok, e = pcall(function() local x = nil return x.y end) return e"),
        "[string \"lua-script\"]:1: attempt to index local 'x' (a nil value)"
    );
    assert_eq!(
        ev("local ok, e = pcall(function() return undefined_fn() end) return e"),
        "[string \"lua-script\"]:1: attempt to call global 'undefined_fn' (a nil value)"
    );
    assert_eq!(
        ev("local ok, e = pcall(function() local t = {} return t.a + 1 end) return e"),
        "[string \"lua-script\"]:1: attempt to perform arithmetic on field 'a' (a nil value)"
    );
    assert_eq!(
        ev("local ok, e = pcall(function() return {} < {} end) return e"),
        "[string \"lua-script\"]:1: attempt to compare two table values"
    );
    assert_eq!(
        ev("local ok, e = pcall(function() return 1 < 'x' end) return e"),
        "[string \"lua-script\"]:1: attempt to compare number with string"
    );
    assert_eq!(
        ev("local ok, e = pcall(math.floor, 'x') return e"),
        "[string \"lua-script\"]:1: bad argument #1 to 'floor' (number expected, got string)"
    );
    assert_eq!(
        ev("return xpcall(function() error('x', 0) end, function(m) return 'handled ' .. m end)"),
        "false"
    );
    assert_eq!(ev("local a, b = xpcall(function() error('x', 0) end, function(m) return 'handled ' .. m end) return b"), "handled x");
    // runaway recursion is a Lua error, not a Rust stack overflow
    let e = eval_chunk("local function f(n) return f(n + 1) + 1 end return f(1)").unwrap_err();
    assert!(e.contains("stack overflow"), "{}", e);
    // syntax errors
    let e = parser::parse("function process(state) state.output = end", "lua-script").unwrap_err();
    assert!(e.starts_with("[string \"lua-script\"]:1:"), "{}", e);
    assert!(parser::parse("x = = 1", "lua-script").is_err());
    assert!(parser::parse("for i = 1 do end", "lua-script").is_err());
    assert!(parser::parse("break", "lua-script").is_err());
    assert!(parser::parse(
        "local s = [[\nlong\nstring]] --[==[ comment ]==] return s",
        "lua-script"
    )
    .is_ok());
    assert!(parser::parse(&"(".repeat(500), "lua-script").is_err());
}

#[test]
fn luajit_random_is_deterministic() {
    let a = ev("math.randomseed(42) local s = '' for i = 1, 5 do s = s .. math.random(1, 100) .. ',' end return s");
    let b = ev("math.randomseed(42) local s = '' for i = 1, 5 do s = s .. math.random(1, 100) .. ',' end return s");
    assert_eq!(a, b);
    let c = ev("math.randomseed(43) local s = '' for i = 1, 5 do s = s .. math.random(1, 100) .. ',' end return s");
    assert_ne!(a, c);
    let r = ev("local lo, hi = 1, 0 for i = 1, 10000 do local x = math.random() lo = math.min(lo, x) hi = math.max(hi, x) end return lo < 0.001 and hi > 0.999 and hi < 1");
    assert_eq!(r, "true");
    let r = ev("for i = 1, 10000 do local x = math.random(3, 7) assert(x >= 3 and x <= 7 and x == math.floor(x)) end return 'ok'");
    assert_eq!(r, "ok");
}

#[test]
fn compile_errors() {
    let e = FormulaProgram::compile_in(
        "function process(state) state.output = end",
        &FormulaHost::new(),
    )
    .unwrap_err();
    assert!(
        e.starts_with("Unable to determine process() or init() function!\nLua syntax error:"),
        "{}",
        e
    );
    let e = FormulaProgram::compile_in("x = 1", &FormulaHost::new()).unwrap_err();
    assert_eq!(e, "Unable to determine process() or init() function!");
    let e = FormulaProgram::compile_in(
        "error('top')\nfunction process(s) return s end",
        &FormulaHost::new(),
    )
    .unwrap_err();
    assert!(
        e.contains("Lua evaluation error:") && e.contains("top"),
        "{}",
        e
    );
}

#[test]
fn runtime_errors_produce_zeros() {
    let host = FormulaHost::new();
    let src = "function process(state)
    if state.phase > 0.5 then
        local t = nil
        state.output = t.x
    else
        state.output = 0.5
    end
    return state
end";
    let p = FormulaProgram::compile_in(src, &host).unwrap();
    let inp = voice_inputs(60, 1);
    let mut e1 = FormulaEvaluator::new();
    let mut e2 = FormulaEvaluator::new();
    e1.prepare(Some(p.clone()), &inp, false);
    e2.prepare(Some(p.clone()), &inp, false);
    let mut out = [0.0; 16];
    e1.value_at(0, 0.25, &inp, &mut out);
    assert_eq!(out[0], 0.5);
    e2.value_at(0, 0.25, &inp, &mut out);
    assert_eq!(out[0], 0.5);
    e1.value_at(0, 0.75, &inp, &mut out);
    assert_eq!(out, [0.0; 16]);
    let err = e1.error.take().expect("error set");
    assert!(err.starts_with("Failed to evaluate the process() function!\n[string \"lua-script\"]:4: attempt to index local 't'"), "{}", err);
    assert!(!e1.is_valid());
    // Surge swaps the failing function for a stub returning 0, so other voices go quiet too
    e2.value_at(0, 0.25, &inp, &mut out);
    assert_eq!(out[0], 0.0);
    // bad return type
    let p = FormulaProgram::compile_in("function process(state) return 'x' end", &host).unwrap();
    let mut e3 = FormulaEvaluator::new();
    e3.prepare(Some(p), &inp, false);
    e3.value_at(0, 0.25, &inp, &mut out);
    assert_eq!(
        e3.error.as_deref(),
        Some("Return of your Lua function must be a number or a table!")
    );
    // init not returning a table
    let p = FormulaProgram::compile_in(
        "function init(state) end\nfunction process(state) state.output = 1 return state end",
        &host,
    )
    .unwrap();
    let mut e4 = FormulaEvaluator::new();
    e4.prepare(Some(p), &inp, false);
    assert!(e4
        .error
        .as_deref()
        .unwrap_or("")
        .starts_with("The init() function must return a table."));
    e4.value_at(0, 0.25, &inp, &mut out);
    assert_eq!(out[0], 0.0);
    // a number return is used directly
    let p = FormulaProgram::compile_in("function process(state) return 0.25 end", &host).unwrap();
    let mut e5 = FormulaEvaluator::new();
    e5.prepare(Some(p), &inp, false);
    e5.value_at(0, 0.25, &inp, &mut out);
    assert_eq!(out[0], 0.25);
    // vector index out of range
    let p = FormulaProgram::compile_in(
        "function process(state) state.output = {[20] = 1, 0.5} return state end",
        &host,
    )
    .unwrap();
    let mut e6 = FormulaEvaluator::new();
    e6.prepare(Some(p), &inp, false);
    e6.value_at(0, 0.25, &inp, &mut out);
    assert!(e6
        .error
        .as_deref()
        .unwrap_or("")
        .contains("an index larger than the maximum table size!"));
    assert_eq!(out[0], 0.5);
}

#[test]
fn runaway_loop_is_stopped() {
    let host = FormulaHost::new();
    let p = FormulaProgram::compile_in(
        "function process(state) while true do end return state end",
        &host,
    )
    .unwrap();
    let inp = voice_inputs(60, 1);
    let mut e = FormulaEvaluator::new();
    e.prepare(Some(p), &inp, false);
    let mut out = [0.0; 16];
    e.value_at(0, 0.25, &inp, &mut out);
    assert!(
        e.error
            .as_deref()
            .unwrap_or("")
            .contains("execution budget"),
        "{:?}",
        e.error
    );
    assert_eq!(out, [0.0; 16]);
}

#[test]
fn flags_and_vector_outputs() {
    let host = FormulaHost::new();
    let src = "function init(state)
    state.use_envelope = false
    state.use_amplitude = 0
    return state
end
function process(state)
    state.retrigger_AEG = state.phase > 0.5
    state.retrigger_FEG = 1
    state.output = {1, 2, 3, [5] = -2}
    state.clamp_output = state.intphase > 0
    return state
end";
    let p = FormulaProgram::compile_in(src, &host).unwrap();
    let inp = voice_inputs(60, 1);
    let mut e = FormulaEvaluator::new();
    e.prepare(Some(p), &inp, false);
    assert!(!e.use_envelope && !e.use_amplitude);
    let mut out = [0.0; 16];
    e.value_at(0, 0.75, &inp, &mut out);
    assert_eq!(e.active_outputs, 5);
    assert_eq!(&out[..6], &[1.0, 2.0, 3.0, 0.0, -2.0, 0.0]);
    assert!(e.retrigger_aeg && e.retrigger_feg && !e.use_envelope);
    e.value_at(1, 0.25, &inp, &mut out);
    assert_eq!(&out[..5], &[1.0, 1.0, 1.0, 0.0, -1.0]);
    assert!(!e.retrigger_aeg);
}

#[test]
fn state_persists_per_voice() {
    let host = FormulaHost::new();
    let src = "function init(state)
    state.count = state.key
    return state
end
function process(state)
    state.count = state.count + 1
    state.clamp_output = false
    state.output = state.count
    return state
end";
    let p = FormulaProgram::compile_in(src, &host).unwrap();
    let mut i1 = voice_inputs(10, 1);
    let mut i2 = voice_inputs(20, 2);
    let mut e1 = FormulaEvaluator::new();
    let mut e2 = FormulaEvaluator::new();
    e1.prepare(Some(p.clone()), &i1, false);
    e2.prepare(Some(p), &i2, false);
    let r1 = run(&mut e1, &mut i1, 5, 0.1, None);
    let r2 = run(&mut e2, &mut i2, 3, 0.1, None);
    assert_eq!(r1[4].1[0], 15.0);
    assert_eq!(r2[2].1[0], 23.0);
    // re-prepare resets the state
    e1.prepare(e1.program.clone(), &i1, false);
    let r1 = run(&mut e1, &mut i1, 1, 0.1, None);
    assert_eq!(r1[0].1[0], 11.0);
}

#[test]
fn garbage_is_collected() {
    let host = FormulaHost::new();
    let src = "function process(state)
    local junk = {}
    for i = 1, 20 do junk[i] = {i, tostring(i) .. state.phase} end
    state.keep = junk[3]
    state.output = #junk / 40
    return state
end";
    let p = FormulaProgram::compile_in(src, &host).unwrap();
    let mut inp = voice_inputs(60, 1);
    let mut e = FormulaEvaluator::new();
    e.prepare(Some(p.clone()), &inp, false);
    let r = run(&mut e, &mut inp, 3000, 0.0123, None);
    assert!(r.iter().all(|(_, o)| o[0] == 0.5));
    let hs = host.states[AUDIO].lock();
    let rt = hs.rt.as_ref().unwrap();
    let live_tabs = rt.heap.tabs.iter().filter(|t| t.is_some()).count();
    assert!(live_tabs < 3000, "tables not collected: {}", live_tabs);
}

#[test]
fn program_drop_unloads() {
    let host = FormulaHost::new();
    let p = FormulaProgram::compile_in(INIT_FORMULA, &host).unwrap();
    let q = FormulaProgram::compile_in(INIT_FORMULA, &host).unwrap();
    assert_eq!(p.entry, q.entry);
    drop(p);
    assert!(host.states[AUDIO].lock().entries[q.entry[AUDIO]].is_some());
    let idx = q.entry[AUDIO];
    drop(q);
    assert!(host.states[AUDIO].lock().entries[idx].is_none());
}

#[test]
fn display_labels_and_rng_seed() {
    let host = FormulaHost::new();
    let src = "function init(state)
    state.labels = { phase = 'Mode: ' .. 2, rate = 'Speed' }
    return state
end
function process(state)
    state.output = math.random()
    return state
end";
    let p = FormulaProgram::compile_in(src, &host).unwrap();
    let inp = voice_inputs(60, 1);
    let mut e = FormulaEvaluator::new();
    e.prepare(Some(p.clone()), &inp, true);
    let l = e.labels.clone().expect("labels");
    assert_eq!(l.phase, "Mode: 2");
    assert_eq!(l.rate, "Speed");
    let mut out = [0.0; 16];
    e.value_at(0, 0.0, &inp, &mut out);
    let first = out[0];
    // display prepare reseeds the RNG, so the display curve is repeatable
    e.prepare(Some(p), &inp, true);
    e.value_at(0, 0.0, &inp, &mut out);
    assert_eq!(out[0], first);
}

/// Every formula from the patch libraries: compile, init, and run process() blocks as a voice
/// (with a release partway) and as a display evaluator; outputs must stay finite and no
/// errors may be raised.
#[test]
fn all_patch_formulas_run() {
    let mut failures: Vec<String> = Vec::new();
    let mut passed = 0;
    for (name, patches, src) in FIXTURES {
        let host = FormulaHost::new();
        let p = match FormulaProgram::compile_in(src, &host) {
            Ok(p) => p,
            Err(e) => {
                failures.push(format!("{} ({:?}): compile: {}", name, patches, e));
                continue;
            }
        };
        let mut ok = true;
        // a few voices, overlapping, with different keys
        let mut evs: Vec<(FormulaEvaluator, FormulaInputs)> = Vec::new();
        for v in 0..3 {
            let mut inp = voice_inputs(48 + 7 * v, v as i64 + 1);
            inp.lfo_id = 1 + v;
            inp.active_voice_count = v;
            let mut e = FormulaEvaluator::new();
            e.prepare(Some(p.clone()), &inp, false);
            if let Some(err) = e.error.take() {
                failures.push(format!("{} ({:?}): init: {}", name, patches, err));
                ok = false;
            }
            evs.push((e, inp));
        }
        let mut phase = [0.0f32; 3];
        let mut iphase = [0i32; 3];
        'blocks: for b in 0..600 {
            for (v, (e, inp)) in evs.iter_mut().enumerate() {
                inp.released = b >= 400;
                inp.songpos = b as f64 * 0.0213;
                inp.macrovalues[0] = (b as f32 * 0.01).sin() * 0.5 + 0.5;
                let mut out = [0.0; 16];
                e.value_at(iphase[v], phase[v], inp, &mut out);
                if let Some(err) = e.error.take() {
                    failures.push(format!(
                        "{} ({:?}): process block {}: {}",
                        name, patches, b, err
                    ));
                    ok = false;
                    break 'blocks;
                }
                if out.iter().any(|x| !x.is_finite()) || !e.is_finite {
                    failures.push(format!(
                        "{} ({:?}): non-finite output at block {}",
                        name, patches, b
                    ));
                    ok = false;
                    break 'blocks;
                }
                phase[v] += 0.0137 * (v as f32 + 1.0);
                if phase[v] >= 1.0 {
                    phase[v] -= 1.0;
                    iphase[v] += 1;
                }
            }
        }
        // display evaluator (draws the curve in the UI): like LFOAndStepDisplay::populateLFOMS,
        // voice LFOs (index < 6) render as a voice with velocity 100, scene LFOs as non-voice.
        let scene_lfo = patches[0]
            .rsplit("LFO ")
            .next()
            .and_then(|x| x.trim_end_matches(')').parse::<i32>().ok())
            .is_some_and(|i| i >= 6);
        let mut inp = FormulaInputs {
            is_voice: !scene_lfo,
            velocity: if scene_lfo { 0 } else { 100 },
            ..Default::default()
        };
        let mut d = FormulaEvaluator::new();
        d.prepare(Some(p.clone()), &inp, true);
        let res = run(&mut d, &mut inp, 100, 0.02, Some(70));
        if let Some(err) = d.error.take() {
            failures.push(format!("{} ({:?}): display: {}", name, patches, err));
            ok = false;
        }
        if res.iter().any(|(_, o)| o.iter().any(|x| !x.is_finite())) {
            failures.push(format!("{} ({:?}): display non-finite", name, patches));
            ok = false;
        }
        if ok {
            passed += 1;
        }
    }
    extern crate std;
    std::println!("formula fixtures: {} / {} pass", passed, FIXTURES.len());
    for f in &failures {
        std::println!("FAIL {}", f);
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
    let _ = vec![0; 0];
    let _ = String::new().to_string();
}
