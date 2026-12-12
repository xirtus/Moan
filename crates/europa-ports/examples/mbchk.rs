fn main() {
    let r = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let a: Vec<f32> = r.chunks(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    let b = europa_ports::dsp::minblep::rack_min_blep_impulse(16, 16);
    let mut m = 0f32; let mut mi = 0;
    for i in 0..512 { let d = (a[i] - b[i]).abs(); if d > m { m = d; mi = i; } }
    println!("max diff {m:e} at {mi}: ref {} rs {}", a[mi], b[mi]);
    for i in [0, 1, 2, 100, 200, 255, 256, 300, 511] { println!("{i}: {} {}", a[i], b[i]); }
}
