use symp_mutable::{elements::rms, Patch, Voice};
fn main() {
    for (name, p) in [
        ("strike", Patch::default()),
        ("bow", Patch { exciter_envelope_shape: 0.9, exciter_bow_level: 1.0, exciter_strike_level: 0.0, resonator_geometry: 0.27, ..Patch::default() }),
        ("blow", Patch { exciter_envelope_shape: 0.9, exciter_blow_level: 1.0, exciter_strike_level: 0.0, ..Patch::default() }),
    ] {
        let mut v = Voice::new(48_000.0, 1);
        let (mut l, mut r) = (vec![0.0f32; 48_000], vec![0.0f32; 48_000]);
        v.render(&p, 57.0, 0.8, true, &mut l, &mut r);
        let peak = l.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        println!("{name:7} peak {peak:.3} rms {:.4}", rms(&l));
    }
}
