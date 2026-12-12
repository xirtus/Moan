//! Renders one voice through the raw note path and writes i32 blocks to stdout,
//! mirroring the reference harness used to verify the port against Dexed.
use std::io::Write;
use symp_hexafm::{cart, core::EngineKind, lfo::Lfo, note::{Controllers, Dx7Note}, tables::{SrCtx, Tables, N}};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let voice: usize = a[2].parse().unwrap();
    let eng: u32 = a[3].parse().unwrap();
    let note: i32 = a[4].parse().unwrap();
    let vel: i32 = a[5].parse().unwrap();
    let blocks: usize = a[6].parse().unwrap();
    let ku: usize = a[7].parse().unwrap();
    let wheel: i32 = a[8].parse().unwrap();
    let p = cart::unpack(&d[6 + voice * 128..6 + voice * 128 + 128]);
    let t = Tables::new();
    let ctx = SrCtx::new(48000.0);
    let mut c = Controllers::default();
    c.modwheel_cc = wheel;
    c.refresh();
    let mut lfo = Lfo::default();
    lfo.reset(&p[137..143], &ctx);
    lfo.keydown();
    let mut n = Dx7Note::default();
    n.init(&p, note, vel, &ctx);
    if p[136] != 0 {
        n.osc_sync();
    }
    let mut b = [[0i32; N]; 3];
    let mut out = std::io::stdout().lock();
    for blk in 0..blocks {
        if blk == ku {
            n.keyup();
        }
        b[0] = [0; N];
        let lv = lfo.getsample(&t);
        let ld = lfo.getdelay();
        n.compute(EngineKind::from_index(eng), &t, &ctx, &mut b, lv, ld, &c);
        for s in b[0] {
            out.write_all(&s.to_le_bytes()).unwrap();
        }
    }
}
