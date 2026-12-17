//! Resolve MIDI parts against the scanned PMS Suite. Only the stable program
//! name is stored in the project's instrument label, never a path from MIDI.
use crate::{
    hosted_plugins::{self, Format, PluginInfo},
    model::{Insert, PluginSlot, Track, TrackKind},
};
#[path = "pms_stage.rs"]
pub mod stage;
pub const SUITE: &str = "org.xirtus.pms.suite";
const RACK: &str = "org.xirtus.vril";
// PMS 100-program release, same order as suite::CATALOG. Verified against
// the actual plug-in by local_suite_catalog below.
const NAMES: [&str; 100] = [
    "Solo Violin",
    "Solo Viola",
    "Solo Cello",
    "Solo Double Bass",
    "Violin Section",
    "Viola Section",
    "Cello Section",
    "Bass Section",
    "Bb Trumpet",
    "C Trumpet",
    "Piccolo Trumpet",
    "Bb Flugelhorn",
    "Eb Flugelhorn",
    "Alto Trombone",
    "Tenor Trombone",
    "Tenor-Bass Trombone",
    "Bass Trombone",
    "Contrabass Trombone",
    "French Horn in F",
    "French Horn in Bb",
    "Euphonium",
    "Tuba in Eb",
    "Bass Tuba",
    "Bb Clarinet",
    "Eb Clarinet",
    "Bass Clarinet",
    "Soprano Sax",
    "Alto Sax",
    "Tenor Sax",
    "Baritone Sax",
    "Oboe",
    "English Horn",
    "Bassoon",
    "Contrabassoon",
    "Concert Flute",
    "Piccolo",
    "Alto Flute",
    "Bass Flute",
    "Borealis Flute",
    "P-Bass",
    "J-Bass",
    "MM Bass",
    "Fretless Bass",
    "Upright Bass",
    "Violin Bass",
    "6-String Bass",
    "Concert Harp",
    "Celtic Harp",
    "Classical Guitar",
    "Fingerpicked Guitar",
    "Concert Grand",
    "Felt Upright",
    "Honky-Tonk",
    "Fortepiano",
    "Tine Electric Piano",
    "Reed Electric Piano",
    "Studio Maple Kit",
    "Rock Birch Kit",
    "Metal Kit",
    "Jazz Bop Kit",
    "Extreme Kit",
    "Concert Accordion",
    "Tango Bandoneon",
    "Chromatic Harmonica",
    "Pump Reed Organ",
    "Tonewheel Organ",
    "Cathedral Pipe Organ",
    "Rosewood Marimba",
    "Motor Vibraphone",
    "Concert Celesta",
    "Tubular Bells",
    "Steelpan Drums",
    "Acoustic Bongos",
    "Acoustic Congas",
    "Yidaki Didgeridoo",
    "Mago Flared Didgeridoo",
    "Acid Resonant Didgeridoo",
    "Steel-String Acoustic Guitar",
    "12-String Acoustic Guitar",
    "5-String Bluegrass Banjo",
    "Bluegrass Mandolin",
    "Concert Sitar",
    "Japanese 13-String Koto",
    "Chinese 21-String Guzheng",
    "Middle-Eastern Oud",
    "Great Highland Bagpipes",
    "Japanese Shakuhachi",
    "Andean Pan Flute",
    "Chinese Erhu",
    "Indian Tabla",
    "West African Djembe",
    "Pianet T (Orion)",
    "French Harpsichord",
    "Funk Clavinet D6",
    "Orchestral Timpani",
    "Concert Xylophone",
    "Orchestral Glockenspiel",
    "African Kalimba",
    "Handpan / Hang Drum",
    "Dream Electric Piano",
];
fn resolve(name: &str, gm: Option<u8>, drums: bool) -> Option<usize> {
    let name = name.trim();
    let exact = NAMES.iter().position(|s| s.eq_ignore_ascii_case(name));
    if drums {
        return Some(exact.filter(|n| (56..=60).contains(n)).unwrap_or(56));
    }
    if exact.is_some() {
        return exact;
    }
    let words = name
        .to_ascii_lowercase()
        .replace(|c: char| !c.is_ascii_alphanumeric(), " ");
    let words = format!(" {words} ");
    // Whole words avoid mistaking bassoon, drum machine or synth bass for guitar.
    for (key, n) in [
        ("electric piano", 54),
        ("rhodes", 54),
        ("wurlitzer", 55),
        ("upright bass", 43),
        ("fretless", 42),
        ("double bass", 3),
        ("tenor sax", 28),
        ("alto sax", 27),
        ("bass clarinet", 25),
        ("bassoon", 32),
        ("trombone", 14),
        ("trumpet", 8),
        ("flute", 34),
        ("clarinet", 23),
        ("violin", 0),
        ("cello", 2),
        ("steel guitar", 77),
        ("acoustic guitar", 77),
        ("nylon guitar", 48),
        ("classical guitar", 48),
        ("accordion", 61),
        ("didgeridoo", 74),
        ("drums", 56),
        ("drum kit", 56),
    ] {
        if words.contains(&format!(" {key} ")) {
            return Some(n);
        }
    }
    if let Some(program) = gm.filter(|v| *v != 0) {
        return Some(match program {
            1 => 51,
            2 => 50,
            3 => 52,
            4 => 54,
            5 => 55,
            6 => 92,
            7 => 93,
            8 => 69,
            9 => 96,
            11 => 68,
            12 => 67,
            13 => 95,
            14 => 70,
            16..=18 => 65,
            19 => 66,
            20 => 64,
            21 => 61,
            22 => 63,
            23 => 62,
            24 => 48,
            25 => 77,
            32 => 43,
            33 => 39,
            34 => 40,
            35 => 42,
            36 | 37 => 41,
            40 => 0,
            41 => 1,
            42 => 2,
            43 => 3,
            46 => 46,
            47 => 94,
            48 | 49 => 4,
            56 => 8,
            57 => 14,
            58 => 21,
            59 => 8,
            60 => 18,
            61 => 8,
            64 => 26,
            65 => 27,
            66 => 28,
            67 => 29,
            68 => 30,
            69 => 31,
            70 => 32,
            71 => 23,
            72 => 35,
            73 => 34,
            75 => 87,
            77 => 86,
            104 => 81,
            105 => 79,
            107 => 82,
            109 => 85,
            114 => 71,
            _ => return None,
        });
    }
    if words.contains(" synth ") || words.contains(" electric guitar ") {
        return None;
    }
    if words.contains(" guitar ") {
        return Some(48);
    }
    if words.contains(" bass ") {
        return Some(39);
    }
    if words.contains(" piano ") || gm == Some(0) || name.is_empty() {
        return Some(50);
    }
    None
}

fn available(t: &Track) -> bool {
    matches!(t.kind, TrackKind::Instrument | TrackKind::Drummer)
        && t.midi_port.is_none()
        && t.hosted_instrument.is_none()
        && t.drums.is_none()
        && t.symp.is_none()
        && t.epiano.is_none()
        && t.sampler.is_none()
        && t.modular.is_none()
        && t.vibe_forge.is_none()
        && t.soundfont.is_none()
}

fn attach(t: &mut Track, n: usize, info: PluginInfo, rack: Option<PluginInfo>) {
    let mut slot = PluginSlot::from_info(info);
    slot.params.push((0, n as f32 / (NAMES.len() - 1) as f32));
    t.hosted_instrument = Some(slot);
    t.instrument = Some(NAMES[n]);
    if let Some(vril) = rack {
        if t.inserts.len() < prowave_engine::MAX_INSERTS
            && !t
                .inserts
                .iter()
                .any(|i| hosted_plugins::info(i.hosted).is_some_and(|p| p.id == RACK))
        {
            let mut fx = Insert::new_hosted(hosted_plugins::add(&vril, None));
            hosted_plugins::defer_instrument_rack(fx.hosted);
            fx.bypass = true;
            t.inserts.push(fx);
        }
    }
}

/// Select a suite program without replacing the part name or an edited rack.
pub fn menu(ui: &mut egui::Ui, project: &mut crate::model::Project, ti: usize, info: &PluginInfo) {
    let groups = [
        ("Strings", 0..8),
        ("Brass", 8..23),
        ("Reeds", 23..34),
        ("Flutes", 34..39),
        ("Basses", 39..46),
        ("Harps and guitars", 46..50),
        ("Pianos", 50..56),
        ("Drum kits", 56..61),
        ("Free reeds", 61..65),
        ("Organs", 65..67),
        ("Mallets and percussion", 67..74),
        ("Didgeridoos", 74..77),
        ("World strings", 77..85),
        ("World winds and percussion", 85..91),
        ("Historical instruments", 91..99),
        ("Dream piano", 99..100),
    ];
    ui.menu_button("PMS instruments", |ui| {
        for (family, range) in groups {
            ui.menu_button(family, |ui| {
                for i in range {
                    let chosen = project.tracks[ti].instrument == Some(NAMES[i]);
                    if ui.selectable_label(chosen, NAMES[i]).clicked() {
                        let name = project.tracks[ti].name.clone();
                        crate::inspector::assign_hosted_instrument(project, ti, info.clone());
                        let part = &mut project.tracks[ti];
                        part.name = name;
                        attach(
                            part,
                            i,
                            info.clone(),
                            hosted_plugins::find(Format::Clap, RACK),
                        );
                        stage::open(ui.ctx());
                        ui.close();
                    }
                }
            });
        }
    });
}

pub fn imported(t: &mut Track, name: &str) {
    if !available(t) {
        return;
    }
    if name.starts_with("org.symp.") && t.kind == TrackKind::Instrument {
        if let Some(entry) =
            moan_symp::find_entry(name).filter(|e| e.kind == moan_symp::SympKind::Instrument)
        {
            if let Some(mut inst) = moan_symp::instantiate_instrument(entry.id, 48000.) {
                if inst.preset_count() > 0 {
                    inst.load_preset(0);
                }
                let params = inst
                    .param_specs()
                    .iter()
                    .map(|spec| inst.get_param(spec.id))
                    .collect();
                t.symp = Some(crate::model::SympTrackUse {
                    id: entry.id.to_owned(),
                    preset: 0,
                    params,
                });
                t.category = Some(entry.category);
            }
        }
        return;
    }
    let Some(n) = resolve(name, t.midi_program, t.kind == TrackKind::Drummer) else {
        return;
    };
    if let Some(info) = hosted_plugins::find(Format::Clap, SUITE) {
        attach(t, n, info, hosted_plugins::find(Format::Clap, RACK))
    }
}

pub fn restore(t: &mut Track) {
    if !available(t) {
        return;
    }
    if let Some(label) = t.instrument {
        // A saved choice should also preserve a deliberately removed VRIL insert.
        if let Some(n) = NAMES.iter().position(|&s| s == label) {
            if let Some(info) = hosted_plugins::find(Format::Clap, SUITE) {
                attach(t, n, info, None);
                for fx in &t.inserts {
                    if fx.bypass && fx.hosted != 0 {
                        hosted_plugins::defer_instrument_rack(fx.hosted);
                    }
                }
            }
        }
    } else if t.regions.iter().any(|r| !r.notes.is_empty()) {
        imported(t, &t.name.clone())
    }
}
pub fn detach(t: &mut Track) {
    if t.hosted_instrument
        .as_ref()
        .is_some_and(|slot| slot.info.id == SUITE)
        && t.instrument.is_some_and(|s| NAMES.contains(&s))
    {
        t.instrument = None;
    }
    t.hosted_instrument = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn midi_selection() {
        for (i, s) in NAMES.iter().enumerate() {
            assert_eq!(resolve(s, None, (56..=60).contains(&i)), Some(i), "{s}");
        }
        let mut track = Track::new("Synth", TrackKind::Instrument);
        imported(&mut track, "org.symp.spool");
        assert_eq!(track.symp.as_ref().unwrap().id, "org.symp.spool");
        assert_eq!(resolve("Track 1", Some(0), false), Some(50));
        assert_eq!(resolve("Guitar", Some(25), false), Some(77));
        assert_eq!(resolve("Bassoon", None, false), Some(32));
        assert_eq!(resolve("Track", Some(0), true), Some(56));
        assert_eq!(resolve("Synth Bass", Some(38), false), None);
        assert_eq!(resolve("Solo", Some(66), false), Some(28));
    }
    #[test]
    #[ignore = "requires both local CLAP builds and showcase"]
    fn local_suite_catalog() {
        let scan = |key: &str, id: &str| {
            prowave_plugin_host::scan_file(
                Format::Clap,
                std::path::Path::new(&std::env::var_os(key).unwrap()),
            )
            .unwrap()
            .into_iter()
            .find(|p| p.id == id)
            .unwrap()
        };
        let info = scan("PMS_CLAP_PATH", SUITE);
        let vril = scan("VRIL_CLAP_PATH", RACK);
        let inst = prowave_plugin_host::load(&info, 48000., prowave_engine::PLUGIN_BLOCK).unwrap();
        hosted_plugins::test_catalog(vec![info.clone(), vril.clone()]);
        let mut racks = std::collections::HashSet::new();
        for (n, name) in NAMES.iter().enumerate() {
            let mut t = Track::new(*name, TrackKind::Instrument);
            attach(&mut t, n, info.clone(), Some(vril.clone()));
            let (i, v) = t.hosted_instrument.as_ref().unwrap().params[0];
            inst.set_param(i, v);
            assert!(
                inst.param_text(i).ends_with(name),
                "{name} vs {}",
                inst.param_text(i)
            );
            assert!(t.inserts[0].bypass && racks.insert(t.inserts[0].hosted));
            assert!(!available(&t));
            detach(&mut t);
            assert!(available(&t));
        }
        let bytes = std::fs::read(std::env::var_os("SHOWCASE_MIDI").unwrap()).unwrap();
        let file = crate::midi_file::parse(&bytes).unwrap();
        let programs: Vec<_> = file
            .tracks
            .iter()
            .map(|t| resolve(&t.name, t.program, t.channel == 9).unwrap())
            .collect();
        assert_eq!(programs, [56, 39, 54, 48, 28]);
        let mut p = crate::model::Project::empty();
        p.tracks.clear();
        assert_eq!(crate::midi_file::import(&mut p, &file), 5);
        for t in &p.tracks {
            assert!(t.hosted_instrument.is_some());
            assert_eq!(t.inserts.len(), 1);
            assert!(t.inserts[0].bypass);
        }
        p.tracks[2].inserts.clear();
        p.tracks[2].name = "A new title".into();
        let (doc, _) = crate::project_io::to_doc(&p);
        let (loaded, _) =
            crate::project_io::from_doc(&doc, std::path::Path::new("."), &egui::Context::default());
        for (a, b) in p.tracks.iter().zip(&loaded.tracks) {
            assert_eq!(a.hosted_instrument, b.hosted_instrument);
            assert_eq!(a.inserts.len(), b.inserts.len());
        }
        // Use the same bridge and first-block parameter queue as playback.
        use prowave_engine::{BlockInstrument, PLUGIN_BLOCK};
        let mut voices = Vec::new();
        for track in &loaded.tracks {
            let slot = track.hosted_instrument.as_ref().unwrap();
            let mut bridge =
                crate::engine_sync::instantiate_hosted_instrument(slot, 48000.).unwrap();
            let (mut l, mut r) = ([0.; PLUGIN_BLOCK], [0.; PLUGIN_BLOCK]);
            let note = &track.regions[0].notes[0];
            bridge.note_on(note.pitch, note.vel);
            let mut audio = Vec::new();
            for _ in 0..80 {
                bridge.render_block(&mut l, &mut r);
                audio.extend_from_slice(&l);
                audio.extend_from_slice(&r);
            }
            bridge.note_off(note.pitch);
            assert!(
                audio.iter().all(|v| v.is_finite()) && audio.iter().any(|v| v.abs() > 1e-5),
                "{}",
                track.name
            );
            assert!(!voices.contains(&audio));
            voices.push(audio);
        }
        let rack = loaded.tracks[0].inserts[0].hosted;
        assert!(hosted_plugins::dormant(rack));
        drop(hosted_plugins::fx(rack, true, 48000.));
        assert!(hosted_plugins::dormant(rack));
        let _active = hosted_plugins::fx(rack, false, 48000.);
        let plug = hosted_plugins::instance(rack).unwrap();
        let i = plug
            .params()
            .iter()
            .position(|p| p.name == "Insert Only")
            .unwrap();
        assert_eq!(plug.param(i), 1.);
        assert!(hosted_plugins::dormant(loaded.tracks[1].inserts[0].hosted));
        hosted_plugins::test_catalog(vec![]);
        let symp = std::fs::read(std::env::var_os("SYMP_MIDI").unwrap()).unwrap();
        let song = crate::midi_file::parse(&symp).unwrap();
        let mut q = crate::model::Project::empty();
        q.tracks.clear();
        assert_eq!(crate::midi_file::import(&mut q, &song), 8);
        assert!(q
            .tracks
            .iter()
            .all(|t| t.symp.as_ref().is_some_and(|s| s.id == t.name)));
    }
}
