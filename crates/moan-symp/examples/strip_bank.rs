//! Generate the factory bank from original SYMP performances. No external recordings.
//! Run in release mode with stdout redirected to the mono 24 kHz signed PCM bank.
use moan_symp::{instantiate_instrument, SympEvent, SympEventKind::*};
use std::io::{self, Write};
fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for id in [
        "gossamer",
        "choir",
        "sparrow",
        "tangent",
        "kink",
        "boardwalk",
    ] {
        for note in [48, 60, 72] {
            let mut inst = instantiate_instrument(&format!("org.symp.{id}"), 48000.).unwrap();
            let mut pcm = Vec::new();
            for i in 0..375 {
                let events = [SympEvent {
                    sample_offset: 0,
                    kind: NoteOn {
                        note,
                        velocity: 0.84,
                    },
                }];
                let (mut l, mut r) = ([0.; 256], [0.; 256]);
                inst.process(if i == 0 { &events } else { &[] }, &mut l, &mut r);
                pcm.extend(l.iter().zip(r).map(|(a, b)| (a + b) * 0.5));
            }
            let peak = pcm.iter().fold(0f32, |v, s| v.max(s.abs()));
            eprintln!("{id} {note} {peak}");
            assert!(peak > 0.0005);
            // Windowed sinc lowpass at 10 kHz before decimation.
            for i in (0..pcm.len()).step_by(2) {
                let mut x = 0.;
                for j in -24..=24 {
                    let a = j as f32 * std::f32::consts::PI;
                    let w = if j == 0 {
                        10. / 24.
                    } else {
                        (a * 10. / 24.).sin() / a
                    };
                    x += pcm.get((i as i32 + j) as usize).copied().unwrap_or(0.)
                        * w
                        * (0.5 + 0.5 * (a / 24.).cos());
                }
                out.write_all(&((x * 30000. / peak) as i16).to_le_bytes())?;
            }
        }
    }
    Ok(())
}
