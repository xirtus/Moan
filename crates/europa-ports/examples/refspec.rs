//! Render a module from a test spec (same format as the C++ reference harness) to raw f32.
//! usage: refspec <spec.txt> <out.f32>
//! The spec names the upstream class (e.g. `module VCO`) and optionally `plugin Fundamental`.
use europa_ports::{rack::ProcessArgs, rack::ModuleIo, registry};
use std::io::Write;

struct Gen { kind: String, a: f64, b: f64, c: f64, port: usize, chans: usize, spread: f64 }

fn frac(x: f64) -> f64 { x - x.floor() }
fn gen(g: &Gen, t: f64, ch: usize) -> f64 {
    let off = g.spread * ch as f64;
    match g.kind.as_str() {
        "const" => g.a + off,
        "sine" => g.c + off + g.b * (2.0 * std::f64::consts::PI * g.a * t).sin(),
        "square" => g.c + off + if frac(g.a * t) < 0.5 { g.b } else { -g.b },
        "saw" => g.c + off + g.b * (2.0 * frac(g.a * t) - 1.0),
        "ramp" => g.a + off + (g.b - g.a) * (t / g.c).min(1.0),
        "gate" => if t >= g.a && t < g.b { g.c + off } else { 0.0 },
        "clock" => if frac(g.a * t) < g.b { g.c } else { 0.0 },
        "pgate" => if frac(g.a * t + g.spread * ch as f64) < g.b { g.c } else { 0.0 },
        _ => 0.0,
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let spec = std::fs::read_to_string(&a[1]).unwrap();
    let (mut module, mut plugin, mut sr, mut frames) = (String::new(), "Fundamental".to_string(), 48000.0f64, 48000usize);
    let mut params = vec![];
    let mut gens: Vec<Gen> = vec![];
    let mut outs: Vec<(i64, usize)> = vec![];
    let mut data = String::new();
    let mut psets: Vec<(usize, usize, f32)> = vec![];
    for line in spec.lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        if w.is_empty() { continue; }
        let f = |i: usize| w.get(i).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
        match w[0] {
            "module" => module = w[1].to_string(),
            "plugin" => plugin = w[1].to_string(),
            "sr" => sr = f(1),
            "frames" => frames = f(1) as usize,
            "param" => params.push((f(1) as usize, f(2) as f32)),
            "input" => gens.push(Gen { port: f(1) as usize, kind: w[2].to_string(), a: f(3), b: f(4), c: f(5), chans: 1, spread: 0.0 }),
            "poly" => { for g in gens.iter_mut().filter(|g| g.port == f(1) as usize) { g.chans = f(2) as usize; g.spread = f(3); } }
            "output" => outs.push((f(1) as i64, if w.len() > 2 { f(2) as usize } else { 1 })),
            "light" => outs.push((-1 - f(1) as i64, 1)),
            "data" => data = line.trim_start()[4..].to_string(),
            "pset" => psets.push((f(1) as usize, f(2) as usize, f(3) as f32)),
            _ => {}
        }
    }
    let e = registry::by_origin(&plugin, &module).unwrap_or_else(|| panic!("no port of {plugin}/{module}"));
    let mut m = (e.make)();
    let mut io = ModuleIo::new(m.spec());
    for (i, v) in params { io.params[i] = v; }
    m.on_sample_rate_change(sr as f32);
    for g in &gens { io.inputs[g.port].channels = g.chans as u8; }
    for (o, _) in &outs { if *o >= 0 { io.outputs[*o as usize].channels = 1; } }
    if !data.trim().is_empty() {
        let j: serde_json::Value = serde_json::from_str(data.trim()).expect("bad data json");
        m.data_from_json(&mut io, &j);
    }
    let mut args = ProcessArgs::new(sr as f32);
    let mut out = std::io::BufWriter::new(std::fs::File::create(&a[2]).unwrap());
    for n in 0..frames {
        let t = n as f64 / sr;
        for g in &gens { for c in 0..g.chans { io.inputs[g.port].voltages[c] = gen(g, t, c) as f32; } }
        for &(f, i, v) in &psets { if f == n { io.params[i] = v; } }
        args.frame = n as i64;
        m.process(&mut io, &args);
        for (o, ch) in &outs { for c in 0..*ch {
            let v = if *o >= 0 { io.outputs[*o as usize].voltages[c] } else { io.lights[(-1 - *o) as usize] };
            out.write_all(&v.to_le_bytes()).unwrap();
        } }
    }
}
