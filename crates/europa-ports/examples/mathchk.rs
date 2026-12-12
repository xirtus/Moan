use europa_ports::dsp::simdmath as m;
fn main() {
    let d = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let f: Vec<f32> = d.chunks(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    let mut bad = [0usize; 5];
    for r in f.chunks(6) {
        let x = r[0];
        let ours = [m::exp(x), m::log(x), m::sin(x), m::cos(x), m::pow_scalar_base(x.abs(), -0.37)];
        for k in 0..5 {
            let a = ours[k]; let b = r[k + 1];
            if a.to_bits() != b.to_bits() && !(a.is_nan() && b.is_nan()) {
                if bad[k] < 3 { eprintln!("fn{k} x={x:e} ours={a:e} ref={b:e}"); }
                bad[k] += 1;
            }
        }
    }
    println!("mismatches exp/log/sin/cos/pow: {:?} of {}", bad, f.len() / 6);
}
