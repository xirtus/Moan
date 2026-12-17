/// Upstream instrument and hardware references for the SYMP rack.
#[derive(Clone, Copy, Debug)]
pub struct InstrumentReference {
    pub upstream: &'static str,
    pub hardware: &'static str,
    pub aliases: &'static str,
    pub manual_url: &'static str,
}

pub fn instrument_reference(id: &str) -> Option<&'static InstrumentReference> {
    REFERENCES
        .iter()
        .find_map(|(key, reference)| (*key == id).then_some(reference))
}

pub(super) const REFERENCES: &[(&str, InstrumentReference)] = &[
    (
        "org.symp.ba55",
        InstrumentReference {
            upstream: "BA-55",
            hardware: "Erica Synths DB-01",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/ba-55-vst/",
        },
    ),
    (
        "org.symp.matratze",
        InstrumentReference {
            upstream: "MATRATZE",
            hardware: "Moog Matriarch",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/matratze/",
        },
    ),
    (
        "org.symp.holzweg",
        InstrumentReference {
            upstream: "HOLZWEG",
            hardware: "Moog Labyrinth",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/holzweg/",
        },
    ),
    (
        "org.symp.reeves",
        InstrumentReference {
            upstream: "REEVES",
            hardware: "Sequential Prophet Rev2",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/reeves/",
        },
    ),
    (
        "org.symp.f1ve",
        InstrumentReference {
            upstream: "F1VE",
            hardware: "Sequential Take 5",
            aliases: "FAKE5",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/fake5/",
        },
    ),
    (
        "org.symp.pipapo",
        InstrumentReference {
            upstream: "PIPAPO",
            hardware: "Novation Peak",
            aliases: "PEEK",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/pipapo/",
        },
    ),
    (
        "org.symp.holymoly",
        InstrumentReference {
            upstream: "HOLYMOLY",
            hardware: "DSI Poly Evolver",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/holymoly/",
        },
    ),
    (
        "org.symp.treegone",
        InstrumentReference {
            upstream: "TREEGONE",
            hardware: "Sequential Trigon-6",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/treegone/",
        },
    ),
    (
        "org.symp.hartermist",
        InstrumentReference {
            upstream: "HARTERMIST",
            hardware: "Dreadbox Artemis",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/hartermist/",
        },
    ),
    (
        "org.symp.herrin",
        InstrumentReference {
            upstream: "HERRIN",
            hardware: "UDO DMNO",
            aliases: "ULIS-DMNA",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/ulis-dmna/",
        },
    ),
    (
        "org.symp.fr4nky",
        InstrumentReference {
            upstream: "FR4NKY",
            hardware: "",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/fr4nky/",
        },
    ),
    (
        "org.symp.fikhst",
        InstrumentReference {
            upstream: "FIKH-ST",
            hardware: "Forge TME VHIKK X",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/fikh-st/",
        },
    ),
    (
        "org.symp.dr34mless",
        InstrumentReference {
            upstream: "DR34MLESS",
            hardware: "",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/dr34mless/",
        },
    ),
    (
        "org.symp.schultz",
        InstrumentReference {
            upstream: "SCHULTZ",
            hardware: "Waldorf Pulse",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/schultz/",
        },
    ),
    (
        "org.symp.problem12",
        InstrumentReference {
            upstream: "PROBLEM 12",
            hardware: "Sequential Prophet 12",
            aliases: "PROBLEM-12",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/problem-12/",
        },
    ),
    (
        "org.symp.unfassbar",
        InstrumentReference {
            upstream: "UNFASSBAR M",
            hardware: "Waldorf M",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/unfassbar-m/",
        },
    ),
    (
        "org.symp.kirre",
        InstrumentReference {
            upstream: "KIRRE",
            hardware: "Waldorf Kyra",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/kirre/",
        },
    ),
    (
        "org.symp.franzbaer",
        InstrumentReference {
            upstream: "MF FRANZBÄR",
            hardware: "MFB Tanzbär",
            aliases: "Franzbaer Tanzbar",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/mf-franzb-r/",
        },
    ),
    (
        "org.symp.drumfruit",
        InstrumentReference {
            upstream: "DRUMFRUIT INSECT",
            hardware: "Arturia DrumBrute Impact",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/drumfruit/",
        },
    ),
    (
        "org.symp.hexenkessel",
        InstrumentReference {
            upstream: "HEXENKESSEL",
            hardware: "Erica Synths HexDrums",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/hexenkessel/",
        },
    ),
    (
        "org.symp.hd0815",
        InstrumentReference {
            upstream: "HD-0815",
            hardware: "Erica Synths Pērkons HD-01",
            aliases: "Perkons",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/hd-0815/",
        },
    ),
    (
        "org.symp.dampf",
        InstrumentReference {
            upstream: "DAMPF",
            hardware: "Moog DFAM / Behringer EDGE",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/dampf/",
        },
    ),
    (
        "org.symp.pilsner23",
        InstrumentReference {
            upstream: "PILSNER-23",
            hardware: "SOMA Pulsar-23",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/pilsner-23/",
        },
    ),
    (
        "org.symp.t000r",
        InstrumentReference {
            upstream: "T000R!",
            hardware: "Roland TR-1000",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/t000r/",
        },
    ),
    (
        "org.symp.herzrasen",
        InstrumentReference {
            upstream: "HERZRASEN",
            hardware: "Elektron Analog Rytm MKII",
            aliases: "",
            manual_url: "https://swtdr34mz-afk.github.io/manuals/herzrasen/",
        },
    ),
];
