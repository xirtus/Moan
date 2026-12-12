use std::io::Write;
fn main() {
    let sr: f32 = std::env::args().nth(1).map(|s| s.parse().unwrap()).unwrap_or(44_100.0);
    let bank = symp_freyja::tables::WtBank::new(sr);
    let mut f = std::fs::File::create(std::env::args().nth(2).unwrap()).unwrap();
    for wt in 0..160 { for sub in 0..33 { for v in bank.get(wt, sub) { f.write_all(&v.to_le_bytes()).unwrap(); } } }
}
