//! stdin: mono f32le 48 kHz. stdout: dry phrase then three stereo Relay settings.
use moan_symp::instantiate_block_effect;
use std::io::{self, Read, Write};

fn main() -> io::Result<()> {
    let mut raw = Vec::new();
    io::stdin().read_to_end(&mut raw)?;
    let mut input: Vec<_> = raw
        .chunks_exact(4)
        .map(|bytes| f32::from_le_bytes(bytes.try_into().unwrap()))
        .collect();
    input.resize(input.len() + 24000, 0.);
    let mut writer = io::BufWriter::new(io::stdout().lock());
    for patch in [None, Some(0), Some(1), Some(2)] {
        let mut l = input.clone();
        let mut r = input.clone();
        if let Some(index) = patch {
            let mut effect = instantiate_block_effect("org.symp.fx.relay", 48000., index).unwrap();
            for ((x, a), b) in input
                .chunks(128)
                .zip(l.chunks_mut(128))
                .zip(r.chunks_mut(128))
            {
                effect.process(x, x, a, b);
            }
        }
        let rms = (l.iter().chain(&r).map(|x| x * x).sum::<f32>() / (2. * l.len() as f32)).sqrt();
        let peak = l.iter().chain(&r).map(|x| x.abs()).fold(0., f32::max);
        eprintln!("{patch:?}: RMS {rms}, peak {peak}");
        let gain = (0.08 / rms.max(1e-6)).min(0.85 / peak.max(1e-6));
        for (&x, &y) in l.iter().zip(&r) {
            writer.write_all(&(x * gain).to_le_bytes())?;
            writer.write_all(&(y * gain).to_le_bytes())?;
        }
    }
    Ok(())
}
