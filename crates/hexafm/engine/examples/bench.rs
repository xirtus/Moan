use symp_hexafm::HexaFm;
use symp_model::{SympEvent, SympEventKind, SympInstrument};
fn main() {
    let mut s = HexaFm::new(48000.0);
    for e in 0..3u32 {
        s.reset();
        s.load_preset(10);
        s.set_param(symp_hexafm::pid::ENGINE, e as f32);
        let ev: Vec<_> = (0..16).map(|i| SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: 40 + i * 3, velocity: 0.9 } }).collect();
        let mut l = vec![0f32; 512]; let mut r = vec![0f32; 512];
        s.process(&ev, &mut l, &mut r);
        let t = std::time::Instant::now();
        let blocks = 48000 * 10 / 512;
        for _ in 0..blocks { s.process(&[], &mut l, &mut r); }
        let el = t.elapsed().as_secs_f64();
        println!("engine {e}: 16 voices, 10 s audio in {:.3} s ({:.1}x realtime), voices={}", el, 10.0 / el, s.active_voices());
    }
}
