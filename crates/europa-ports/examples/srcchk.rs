use europa_ports::dsp::src_sinc::{SincMono, SrcData};
fn main() {
    let r = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut p = 0usize;
    let mut s = SincMono::new();
    let mut t = 0i64;
    let (mut bad, mut tot, mut maxd) = (0, 0, 0f32);
    for blk in 0..3000 {
        let mut input = [0f32; 16];
        for i in 0..16 {
            let k = t + i as i64;
            input[i] = if k < 40 { 5.0 } else { ((k as f32) * 0.05).sin() * 3.0 };
        }
        let mut out = [0f32; 16];
        let mut d = SrcData { data_in: &input, data_out: &mut out, src_ratio: 4f64.powf((blk as f64 * 0.01).sin() * 0.3), end_of_input: false, input_frames_used: 0, output_frames_gen: 0 };
        s.process(&mut d);
        let used = i64::from_le_bytes(r[p..p + 8].try_into().unwrap());
        let gen = i64::from_le_bytes(r[p + 8..p + 16].try_into().unwrap()) as usize;
        p += 16;
        if used as usize != d.input_frames_used || gen != d.output_frames_gen { println!("blk {blk}: used {used}/{} gen {gen}/{}", d.input_frames_used, d.output_frames_gen); return; }
        for i in 0..gen {
            let v = f32::from_le_bytes(r[p..p + 4].try_into().unwrap());
            p += 4;
            tot += 1;
            if v.to_bits() != out[i].to_bits() { bad += 1; maxd = maxd.max((v - out[i]).abs()); }
        }
        t += used;
    }
    println!("mismatch {bad}/{tot} max {maxd:e}");
}
