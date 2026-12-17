//! Build with the companion PMS library. Check the actual Suite MIDI path
//! against direct writes, including stepping and input quantisation.
use pms_education::suite::{Suite, CATALOG};
fn main() {
    let (mut total, mut changed) = (0, 0);
    for def in CATALOG.iter().take(100) {
        let mut s = Suite::new(def.id, 48000., 2026).unwrap();
        let controls = s.engine().controls();
        for (i, c) in controls.iter().enumerate() {
            let initial = s.engine().get_control(c.id).unwrap();
            let mut moved = false;
            for v in [1965u16, 14418] {
                assert!(s.engine_mut().set_control(c.id, v as f64 / 16383.));
                let expected = s.engine().get_control(c.id).unwrap();
                assert!(s.engine_mut().set_control(c.id, initial));
                for (cc, n) in [
                    (99, 0),
                    (98, i as u8),
                    (6, (v >> 7) as u8),
                    (38, (v & 127) as u8),
                ] {
                    s.midi(&[0xb0, cc, n]);
                }
                let actual = s.engine().get_control(c.id).unwrap();
                assert!(
                    (actual - expected).abs() < 0.00001,
                    "{} {} {actual} {expected}",
                    def.id,
                    c.id
                );
                moved |= (actual - initial).abs() > 0.00001;
                assert!(s.engine_mut().set_control(c.id, initial));
            }
            println!("{}\t{}\t{}\t{}", def.id, i, c.id, initial);
            total += 1;
            if moved {
                changed += 1;
            } else {
                eprintln!("Unchanged {} {}", def.id, c.id);
            }
        }
    }
    eprintln!("{total} routed, {changed} changed");
}
