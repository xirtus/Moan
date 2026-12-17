//! Write interleaved 48 kHz stereo f32le to stdout. Seven three-second phrases.
use moan_symp::{instantiate_instrument, SympEvent, SympEventKind::*};
use std::io::{self, Write};
fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for id in [
        "flywheel",
        "boardwalk",
        "arcade",
        "gossamer",
        "kink",
        "sparrow",
        "tangent",
    ] {
        let mut synth = instantiate_instrument(&format!("org.symp.{id}"), 48000.).unwrap();
        let mut events = Vec::new();
        for (t, chord) in [
            (0, [48, 55, 63, 70]),
            (36000, [44, 55, 60, 67]),
            (72000, [46, 53, 62, 68]),
        ] {
            for (i, note) in chord.into_iter().enumerate() {
                events.push(SympEvent {
                    sample_offset: t + i as u32 * 800,
                    kind: NoteOn {
                        note,
                        velocity: 0.74,
                    },
                });
                events.push(SympEvent {
                    sample_offset: t + 33000,
                    kind: NoteOff { note },
                });
            }
        }
        events.sort_by_key(|e| e.sample_offset);
        let mut l = vec![0.; 144000];
        let mut r = l.clone();
        synth.process(&events, &mut l, &mut r);
        for (i, (a, b)) in l.into_iter().zip(r).enumerate() {
            let g = ((143999 - i) as f32 / 4800.).min(1.) * 0.7;
            out.write_all(&(a * g).to_le_bytes())?;
            out.write_all(&(b * g).to_le_bytes())?;
        }
    }
    Ok(())
}
