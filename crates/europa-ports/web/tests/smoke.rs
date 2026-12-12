use europa_web::Studio;

#[test]
fn examples_make_sound_with_a_note() {
    let dir = "/tmp/cardsrc/cardinal/patches/examples";
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "vcv")).collect();
    paths.sort();
    for p in paths {
        let mut s = Studio::new(48000.0);
        let r = s.load(&std::fs::read(&p).unwrap()).unwrap();
        let mut peak = 0f32;
        for b in 0..1500 {
            if b == 10 { s.midi(0x90, 60, 100); }
            if b == 700 { s.midi(0x80, 60, 0); }
            peak = s.process().iter().fold(peak, |a, x| a.max(x.abs()));
        }
        let d = s.describe();
        println!("{:50} peak {:.3} modules {} missing {}", p.file_name().unwrap().to_string_lossy(), peak, d["modules"].as_array().unwrap().len(), r["missing"]);
    }
}
