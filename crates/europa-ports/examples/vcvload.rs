//! Load .vcv patches, report coverage, optionally render N seconds to a raw f32 stereo file.
use europa_ports::host::HostBlock;
use europa_ports::import::load_vcv;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let secs: f32 = std::env::var("RENDER").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    for path in &args {
        let bytes = std::fs::read(path).unwrap();
        match load_vcv(&bytes, 48000.0) {
            Err(e) => println!("{path}: ERROR {e}"),
            Ok(mut p) => {
                let r = &p.report;
                let miss: Vec<String> = r.missing.iter().map(|((a, b), n)| format!("{a}/{b}x{n}")).collect();
                println!("{}: loaded {} missing {} cables dropped {} [{}]", path.rsplit('/').next().unwrap(), r.modules_loaded, r.missing.values().sum::<usize>(), r.cables_dropped, miss.join(" "));
                if secs > 0.0 {
                    let mut host = HostBlock::new(2, 256, 48000.0);
                    let blocks = (secs * 48000.0 / 256.0) as usize;
                    let mut out = Vec::new();
                    let mut peak = 0f32;
                    let note: Option<u8> = std::env::var("NOTE").ok().and_then(|s| s.parse().ok());
                    for b in 0..blocks {
                        host.midi_in.clear();
                        if let Some(n) = note {
                            if b == 0 { host.midi_in.push(europa_ports::host::MidiEvent { frame: 0, data: [0x90, n, 100], len: 3 }); }
                            if b == blocks / 2 { host.midi_in.push(europa_ports::host::MidiEvent { frame: 0, data: [0x80, n, 0], len: 3 }); }
                        }
                        for c in host.audio_out.iter_mut() { c.iter_mut().for_each(|v| *v = 0.0); }
                        p.engine.process_block(&mut host);
                        for k in 0..256 { for c in 0..2 { let v = host.audio_out[c][k]; peak = peak.max(v.abs()); out.extend_from_slice(&v.to_le_bytes()); } }
                    }
                    std::fs::write(format!("{path}.f32"), out).unwrap();
                    println!("   rendered {secs}s peak {peak}");
                }
            }
        }
    }
}
