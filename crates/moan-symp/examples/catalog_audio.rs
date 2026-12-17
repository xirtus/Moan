//! Deterministic default-patch audition, including the same gestures at two block sizes.
use moan_symp::{effects, instantiate_block_effect, instantiate_block_instrument, instruments};

fn audition(id: &str, instrument: bool, sr: f32, block: usize) -> Vec<f32> {
    let mut inst = instrument.then(|| instantiate_block_instrument(id, sr, 0, &[]).unwrap());
    let mut fx = (!instrument).then(|| instantiate_block_effect(id, sr, 0).unwrap());
    let mut samples = Vec::new();
    let span = (sr as usize / 5 / 256) * 256;
    let mut l = vec![0.0; block];
    let mut r = l.clone();
    for t in (0..span * 5).step_by(block) {
        l.fill(0.0);
        r.fill(0.0);
        if let Some(s) = &mut inst {
            if t % span == 0 {
                let k = t / span;
                let keys = [36, 60, 72];
                if (1..=3).contains(&k) {
                    s.note_off(keys[k - 1]);
                }
                if k < 3 {
                    s.note_on(keys[k], [100, 55, 115][k]);
                }
            }
            s.render_block(&mut l, &mut r);
        } else {
            let input: Vec<_> = (t..t + block)
                .map(|n| {
                    if n < 3 * span {
                        let p = std::f32::consts::TAU * n as f32 / sr;
                        0.15 * (p * 220.0).sin() + 0.09 * (p * 3321.0).sin()
                    } else {
                        0.0
                    }
                })
                .collect();
            fx.as_mut().unwrap().process(&input, &input, &mut l, &mut r);
        }
        for (&a, &b) in l.iter().zip(&r) {
            samples.extend([a, b]);
        }
    }
    samples
}

fn main() {
    let requested: Vec<_> = std::env::args().skip(1).collect();
    println!("id,kind,sample_rate,peak,rms,block_delta_rms,nonfinite");
    for e in instruments().chain(effects()) {
        if !requested.is_empty() && !requested.iter().any(|id| id == e.id) {
            continue;
        }
        let inst = e.kind == moan_symp::SympKind::Instrument;
        for rate in [44100.0, 48000.0, 96000.0] {
            let a = audition(e.id, inst, rate, 128);
            let b = audition(e.id, inst, rate, 256);
            let bad = a.iter().chain(&b).filter(|x| !x.is_finite()).count();
            let peak = a.iter().fold(0.0_f32, |p, x| p.max(x.abs()));
            let rms = |energy: f64| (energy / a.len() as f64).sqrt();
            let power = a.iter().map(|&x| f64::from(x).powi(2)).sum();
            let diff = a
                .iter()
                .zip(&b)
                .map(|(x, y)| f64::from(x - y).powi(2))
                .sum();
            println!(
                "{},{:?},{rate},{peak:.7},{:.7},{:.7},{bad}",
                e.id,
                e.kind,
                rms(power),
                rms(diff)
            );
        }
    }
}
