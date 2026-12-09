// SPDX-License-Identifier: GPL-3.0-only
//! Clean-room harmonic & chord intelligence engine for Moan Studio MCP.
//!
//! Provides pure-Rust music theory primitives, minimal-motion voice leading,
//! curated functional chord progressions, playable 6-string standard-tuning
//! guitar fretboard voicings, and melody reharmonization.

use serde::{Deserialize, Serialize};

/// Standard 6-string guitar tuning in MIDI note numbers: E2, A2, D3, G3, B3, E4.
pub const STANDARD_GUITAR_TUNING: [u8; 6] = [40, 45, 50, 55, 59, 64];

/// Chromatic pitch-class names using sharp spelling (`0 = C` .. `11 = B`).
pub const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Returns the canonical pitch-class name for `pc % 12`.
#[inline]
pub fn note_name(pc: u8) -> &'static str {
    NOTE_NAMES[(pc % 12) as usize]
}

/// Parses a pitch-class string (e.g. `"C"`, `"F#"`, `"Bb"`, `"eb"`) into `0..=11`.
pub fn parse_note_name(input: &str) -> Option<u8> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut chars = trimmed.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let base: i8 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let accidental: i8 = match rest {
        "" => 0,
        "#" | "♯" => 1,
        "b" | "B" | "♭" => -1,
        "##" | "x" => 2,
        "bb" => -2,
        _ => return None,
    };
    Some((base + accidental).rem_euclid(12) as u8)
}

/// Supported chord qualities for harmonic analysis, voice leading, and fretboard voicing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChordQuality {
    Major,
    Minor,
    Dom7,
    Maj7,
    Min7,
    Min9,
    Maj9,
    Dim7,
    HalfDim7,
    Sus2,
    Sus4,
    Add9,
    Alt7,
}

impl ChordQuality {
    /// All 13 chord qualities in canonical order.
    pub const ALL: [ChordQuality; 13] = [
        ChordQuality::Major,
        ChordQuality::Minor,
        ChordQuality::Dom7,
        ChordQuality::Maj7,
        ChordQuality::Min7,
        ChordQuality::Min9,
        ChordQuality::Maj9,
        ChordQuality::Dim7,
        ChordQuality::HalfDim7,
        ChordQuality::Sus2,
        ChordQuality::Sus4,
        ChordQuality::Add9,
        ChordQuality::Alt7,
    ];

    /// Semitone intervals above the root for this chord quality.
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            ChordQuality::Major => &[0, 4, 7],
            ChordQuality::Minor => &[0, 3, 7],
            ChordQuality::Dom7 => &[0, 4, 7, 10],
            ChordQuality::Maj7 => &[0, 4, 7, 11],
            ChordQuality::Min7 => &[0, 3, 7, 10],
            ChordQuality::Min9 => &[0, 3, 7, 10, 14],
            ChordQuality::Maj9 => &[0, 4, 7, 11, 14],
            ChordQuality::Dim7 => &[0, 3, 6, 9],
            ChordQuality::HalfDim7 => &[0, 3, 6, 10],
            ChordQuality::Sus2 => &[0, 2, 7],
            ChordQuality::Sus4 => &[0, 5, 7],
            ChordQuality::Add9 => &[0, 4, 7, 14],
            // Altered dominant: root, major 3rd, augmented 5th (#5), minor 7th, flat 9th (b9).
            ChordQuality::Alt7 => &[0, 4, 8, 10, 13],
        }
    }

    /// Compact chord symbol suffix (e.g. `""`, `"m"`, `"maj7"`, `"m7b5"`, `"7alt"`).
    pub const fn symbol(self) -> &'static str {
        match self {
            ChordQuality::Major => "",
            ChordQuality::Minor => "m",
            ChordQuality::Dom7 => "7",
            ChordQuality::Maj7 => "maj7",
            ChordQuality::Min7 => "m7",
            ChordQuality::Min9 => "m9",
            ChordQuality::Maj9 => "maj9",
            ChordQuality::Dim7 => "dim7",
            ChordQuality::HalfDim7 => "m7b5",
            ChordQuality::Sus2 => "sus2",
            ChordQuality::Sus4 => "sus4",
            ChordQuality::Add9 => "add9",
            ChordQuality::Alt7 => "7alt",
        }
    }

    /// Parses a common chord quality string into a `ChordQuality`.
    pub fn from_name(input: &str) -> Option<Self> {
        let normalized = input.trim().to_ascii_lowercase().replace([' ', '-', '_'], "");
        match normalized.as_str() {
            "" | "maj" | "major" => Some(ChordQuality::Major),
            "m" | "min" | "minor" => Some(ChordQuality::Minor),
            "7" | "dom7" | "dominant7" => Some(ChordQuality::Dom7),
            "maj7" | "major7" | "m7+" | "delta7" => Some(ChordQuality::Maj7),
            "m7" | "min7" | "minor7" => Some(ChordQuality::Min7),
            "m9" | "min9" | "minor9" => Some(ChordQuality::Min9),
            "maj9" | "major9" => Some(ChordQuality::Maj9),
            "dim7" | "o7" | "diminished7" => Some(ChordQuality::Dim7),
            "m7b5" | "halfdim7" | "halfdim" | "ø7" => Some(ChordQuality::HalfDim7),
            "sus2" => Some(ChordQuality::Sus2),
            "sus4" | "sus" => Some(ChordQuality::Sus4),
            "add9" => Some(ChordQuality::Add9),
            "7alt" | "alt7" | "alt" | "altered" => Some(ChordQuality::Alt7),
            _ => None,
        }
    }
}

/// Symbolic chord representation with root pitch class (`0..=11`) and quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Chord {
    /// Root pitch class normalized to `0..=11` (`0 = C`).
    pub root: u8,
    /// Harmonic quality of the chord.
    pub quality: ChordQuality,
    /// Optional slash-bass pitch class (`0..=11`).
    #[serde(default)]
    pub bass: Option<u8>,
}

impl Chord {
    /// Creates a root-position chord with `root` normalized modulo 12.
    #[inline]
    pub const fn new(root: u8, quality: ChordQuality) -> Self {
        Self {
            root: root % 12,
            quality,
            bass: None,
        }
    }

    /// Creates a slash chord with an explicit bass pitch class.
    #[inline]
    pub const fn with_bass(root: u8, quality: ChordQuality, bass: u8) -> Self {
        Self {
            root: root % 12,
            quality,
            bass: Some(bass % 12),
        }
    }

    /// Returns the distinct pitch classes (`0..=11`) of this chord in interval order.
    pub fn pitch_classes(&self) -> Vec<u8> {
        let mut pcs = Vec::with_capacity(self.quality.intervals().len());
        for &iv in self.quality.intervals() {
            let pc = (self.root + iv) % 12;
            if !pcs.contains(&pc) {
                pcs.push(pc);
            }
        }
        pcs
    }

    /// Returns close-position MIDI notes starting at `octave` (MIDI standard: C4 = 60 -> octave 4).
    pub fn midi_notes(&self, octave: i8) -> Vec<u8> {
        let root_midi = ((octave as i16 + 1) * 12 + (self.root % 12) as i16).clamp(12, 108);
        let mut notes: Vec<u8> = self
            .quality
            .intervals()
            .iter()
            .map(|&iv| (root_midi + iv as i16).clamp(0, 127) as u8)
            .collect();
        if let Some(bass_pc) = self.bass {
            let bass_pc = bass_pc % 12;
            let mut bass_midi = ((octave as i16) * 12 + bass_pc as i16).clamp(12, 108);
            if let Some(&first) = notes.first() {
                while bass_midi >= first as i16 && bass_midi >= 24 {
                    bass_midi -= 12;
                }
            }
            notes.insert(0, bass_midi.clamp(0, 127) as u8);
        }
        notes
    }

    /// Formats a human-readable chord symbol (e.g. `"Dm9"`, `"G7alt"`, `"Cmaj9/E"`).
    pub fn display_name(&self) -> String {
        let base = format!("{}{}", note_name(self.root), self.quality.symbol());
        match self.bass {
            Some(b) if b % 12 != self.root % 12 => format!("{}/{}", base, note_name(b)),
            _ => base,
        }
    }
}

/// Curated harmonic progression styles supported by [`suggest_progression`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProgressionStyle {
    JazzIiVI,
    NeoSoul,
    CinematicMinor,
    PopAnthem,
    ModalDorian,
    DarkSynthwave,
}

impl ProgressionStyle {
    /// All curated progression styles.
    pub const ALL: [ProgressionStyle; 6] = [
        ProgressionStyle::JazzIiVI,
        ProgressionStyle::NeoSoul,
        ProgressionStyle::CinematicMinor,
        ProgressionStyle::PopAnthem,
        ProgressionStyle::ModalDorian,
        ProgressionStyle::DarkSynthwave,
    ];

    /// Human-readable style label.
    pub const fn label(self) -> &'static str {
        match self {
            ProgressionStyle::JazzIiVI => "Jazz II-V-I",
            ProgressionStyle::NeoSoul => "Neo-Soul",
            ProgressionStyle::CinematicMinor => "Cinematic Minor",
            ProgressionStyle::PopAnthem => "Pop Anthem",
            ProgressionStyle::ModalDorian => "Modal Dorian",
            ProgressionStyle::DarkSynthwave => "Dark Synthwave",
        }
    }

    /// Parses a style name string (case- and separator-insensitive).
    pub fn from_name(input: &str) -> Option<Self> {
        let normalized = input.trim().to_ascii_lowercase().replace([' ', '-', '_'], "");
        match normalized.as_str() {
            "jazziivi" | "jazz251" | "jazz" | "iivi" => Some(ProgressionStyle::JazzIiVI),
            "neosoul" | "soul" | "rnb" => Some(ProgressionStyle::NeoSoul),
            "cinematicminor" | "cinematic" | "epicminor" => Some(ProgressionStyle::CinematicMinor),
            "popanthem" | "pop" | "anthem" => Some(ProgressionStyle::PopAnthem),
            "modaldorian" | "dorian" => Some(ProgressionStyle::ModalDorian),
            "darksynthwave" | "synthwave" | "retrowave" => Some(ProgressionStyle::DarkSynthwave),
            _ => None,
        }
    }
}

/// Suggests a curated 4-chord functional progression in `key` (`0 = C` .. `11 = B`).
pub fn suggest_progression(key: u8, style: ProgressionStyle) -> Vec<Chord> {
    let k = key % 12;
    let degree = |semitones: u8, quality: ChordQuality| Chord::new((k + semitones) % 12, quality);

    match style {
        // ii9 -> V7alt -> Imaj9 -> vi7
        ProgressionStyle::JazzIiVI => vec![
            degree(2, ChordQuality::Min9),
            degree(7, ChordQuality::Alt7),
            degree(0, ChordQuality::Maj9),
            degree(9, ChordQuality::Min7),
        ],
        // IVmaj9 -> iii7 -> ii9 -> Imaj9
        ProgressionStyle::NeoSoul => vec![
            degree(5, ChordQuality::Maj9),
            degree(4, ChordQuality::Min7),
            degree(2, ChordQuality::Min9),
            degree(0, ChordQuality::Maj9),
        ],
        // i -> bVImaj7 -> bIIIadd9 -> bVIIsus4
        ProgressionStyle::CinematicMinor => vec![
            degree(0, ChordQuality::Minor),
            degree(8, ChordQuality::Maj7),
            degree(3, ChordQuality::Add9),
            degree(10, ChordQuality::Sus4),
        ],
        // I -> V -> vi -> IVadd9
        ProgressionStyle::PopAnthem => vec![
            degree(0, ChordQuality::Major),
            degree(7, ChordQuality::Major),
            degree(9, ChordQuality::Minor),
            degree(5, ChordQuality::Add9),
        ],
        // i7 -> IV7 -> i9 -> bVIIadd9 (classic Dorian major-IV color)
        ProgressionStyle::ModalDorian => vec![
            degree(0, ChordQuality::Min7),
            degree(5, ChordQuality::Dom7),
            degree(0, ChordQuality::Min9),
            degree(10, ChordQuality::Add9),
        ],
        // i -> bVImaj7 -> bVIIsus2 -> i9
        ProgressionStyle::DarkSynthwave => vec![
            degree(0, ChordQuality::Minor),
            degree(8, ChordQuality::Maj7),
            degree(10, ChordQuality::Sus2),
            degree(0, ChordQuality::Min9),
        ],
    }
}

/// A chord realized as sorted MIDI notes with minimal-motion voice-leading metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoicedChord {
    pub chord: Chord,
    /// Sorted ascending MIDI note numbers (`0..=127`).
    pub midi_notes: Vec<u8>,
    /// Total semitone motion relative to the previous chord (0 for the first chord).
    pub total_voice_motion: u32,
}

/// Computes the minimal voice-leading cost between two sorted voicings `prev` and `cand`.
///
/// When voice counts match, computes the L1 distance across corresponding voices
/// (which is optimal for sorted 1D points by the rearrangement inequality).
/// When voice counts differ, pairs each voice in the larger voicing to its closest
/// voice in the smaller voicing while rewarding held common tones.
fn voice_leading_distance(prev: &[u8], cand: &[u8]) -> u32 {
    if prev.is_empty() || cand.is_empty() {
        return 0;
    }
    if prev.len() == cand.len() {
        return prev
            .iter()
            .zip(cand.iter())
            .map(|(&a, &b)| (a as i32 - b as i32).unsigned_abs())
            .sum();
    }

    let (longer, shorter) = if prev.len() >= cand.len() {
        (prev, cand)
    } else {
        (cand, prev)
    };

    let mut total = 0u32;
    for &n in longer {
        let best = shorter
            .iter()
            .map(|&m| (n as i32 - m as i32).unsigned_abs())
            .min()
            .unwrap_or(0);
        total += best;
    }
    total
}

/// Generates smooth, minimal-motion voice leading for a chord progression,
/// ideal for piano, strings, and brass pad arrangements.
///
/// `root_octave` sets the anchor octave (`4` places middle C at MIDI 60).
pub fn voice_lead_progression(chords: &[Chord], root_octave: i8) -> Vec<VoicedChord> {
    if chords.is_empty() {
        return Vec::new();
    }

    let anchor_low = ((root_octave as i16 + 1) * 12).clamp(24, 84);
    let anchor_center = anchor_low + 7;
    let register_min = (anchor_low - 5).clamp(21, 96);
    let register_max = (anchor_low + 20).clamp(36, 108);

    let mut result = Vec::with_capacity(chords.len());

    // Realize the first chord in a balanced close voicing centered near `root_octave`.
    let first_chord = chords[0];
    let mut first_notes = first_chord.midi_notes(root_octave);
    // Keep 5-note extended chords compact so upper voices stay in a warm pad register.
    for note in &mut first_notes {
        while *note as i16 > register_max && *note >= 12 {
            *note -= 12;
        }
    }
    first_notes.sort_unstable();
    first_notes.dedup();

    result.push(VoicedChord {
        chord: first_chord,
        midi_notes: first_notes,
        total_voice_motion: 0,
    });

    // Voice-lead each subsequent chord against the previous voicing.
    for &chord in &chords[1..] {
        let prev_notes = match result.last() {
            Some(v) => v.midi_notes.as_slice(),
            None => &[],
        };
        let pcs = chord.pitch_classes();
        let best = find_optimal_voicing(&pcs, prev_notes, register_min, register_max, anchor_center);
        let motion = voice_leading_distance(prev_notes, &best);

        result.push(VoicedChord {
            chord,
            midi_notes: best,
            total_voice_motion: motion,
        });
    }

    result
}

/// Enumerates compact voicings of `pcs` within `[reg_min, reg_max]` and picks the one
/// minimizing voice motion from `prev` while avoiding register drift away from `anchor_center`.
fn find_optimal_voicing(
    pcs: &[u8],
    prev: &[u8],
    reg_min: i16,
    reg_max: i16,
    anchor_center: i16,
) -> Vec<u8> {
    if pcs.is_empty() {
        return Vec::new();
    }

    // For each pitch class, collect all valid MIDI pitches in [reg_min, reg_max].
    let mut options: Vec<Vec<u8>> = Vec::with_capacity(pcs.len());
    for &pc in pcs {
        let mut choices = Vec::with_capacity(3);
        let mut midi = pc as i16;
        while midi < reg_min {
            midi += 12;
        }
        while midi <= reg_max {
            choices.push(midi as u8);
            midi += 12;
        }
        if choices.is_empty() {
            choices.push((anchor_center / 12 * 12 + pc as i16).clamp(0, 127) as u8);
        }
        options.push(choices);
    }

    let mut current = Vec::with_capacity(pcs.len());
    let mut best_voicing: Vec<u8> = Vec::new();
    let mut best_score = i32::MAX;

    fn dfs(
        idx: usize,
        options: &[Vec<u8>],
        prev: &[u8],
        anchor_center: i16,
        current: &mut Vec<u8>,
        best_voicing: &mut Vec<u8>,
        best_score: &mut i32,
    ) {
        if idx == options.len() {
            let mut sorted = current.clone();
            sorted.sort_unstable();
            // Reject duplicate MIDI notes or overly wide spans (> 21 semitones).
            for w in sorted.windows(2) {
                if w[0] == w[1] {
                    return;
                }
            }
            let span = match (sorted.first(), sorted.last()) {
                (Some(&lo), Some(&hi)) => (hi - lo) as i32,
                _ => 0,
            };
            if span > 21 {
                return;
            }

            let motion = voice_leading_distance(prev, &sorted) as i32;
            let mean: i32 = sorted.iter().map(|&n| n as i32).sum::<i32>() / (sorted.len() as i32);
            let drift = (mean - anchor_center as i32).abs();
            // Count held common tones (exact same MIDI pitch) as a smooth bonus.
            let common_tones = sorted.iter().filter(|n| prev.contains(n)).count() as i32;
            // Mild penalty for very tight minor-second clusters in the bottom two voices.
            let low_cluster_penalty = if sorted.len() >= 2 && (sorted[1] - sorted[0]) <= 2 {
                3
            } else {
                0
            };

            let score = motion * 10 + drift * 2 + (span / 6) + low_cluster_penalty - common_tones * 2;
            if score < *best_score || (score == *best_score && sorted < *best_voicing) {
                *best_score = score;
                *best_voicing = sorted;
            }
            return;
        }

        for &note in &options[idx] {
            current.push(note);
            dfs(
                idx + 1,
                options,
                prev,
                anchor_center,
                current,
                best_voicing,
                best_score,
            );
            current.pop();
        }
    }

    dfs(
        0,
        &options,
        prev,
        anchor_center,
        &mut current,
        &mut best_voicing,
        &mut best_score,
    );

    if best_voicing.is_empty() {
        // Fallback: pick nearest octave for each pitch class.
        let mut fallback: Vec<u8> = options
            .iter()
            .filter_map(|c| c.first().copied())
            .collect();
        fallback.sort_unstable();
        fallback.dedup();
        return fallback;
    }

    best_voicing
}

/// Playable 6-string standard-tuning guitar chord voicing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuitarVoicing {
    pub root: u8,
    pub quality: ChordQuality,
    /// Fret position per string from Low E (index 0) to High E (index 5).
    /// `None` = muted string (`x`), `Some(0)` = open string, `Some(n)` = fret `n`.
    pub frets: [Option<u8>; 6],
    /// Sounding MIDI notes ordered from lowest string to highest string.
    pub midi_notes: Vec<u8>,
    /// Lowest non-zero fret used (0 if all sounding strings are open).
    pub base_fret: u8,
}

/// Computes a playable 6-string standard-tuning (`E2 A2 D3 G3 B3 E4`) guitar voicing
/// for any `root` (`0..=11`) and [`ChordQuality`].
///
/// Uses idiomatic 6th-string-root (E-shape) and 5th-string-root (A-shape) movable
/// grips, selecting the lowest comfortable neck position (`span <= 4` frets).
pub fn guitar_fretboard_voicing(root: u8, quality: ChordQuality) -> GuitarVoicing {
    let r = root % 12;

    // Distance in frets from Low E (pc = 4) and A (pc = 9).
    let fret_e = (r + 12 - (STANDARD_GUITAR_TUNING[0] % 12)) % 12;
    let fret_a = (r + 12 - (STANDARD_GUITAR_TUNING[1] % 12)) % 12;

    // Movable 6th-string-root shapes (offsets relative to root fret on Low E string).
    // Each entry is `Option<i8>` offset for strings [E2, A2, D3, G3, B3, E4].
    let e_shape: [Option<i8>; 6] = match quality {
        ChordQuality::Major => [Some(0), Some(2), Some(2), Some(1), Some(0), Some(0)],
        ChordQuality::Minor => [Some(0), Some(2), Some(2), Some(0), Some(0), Some(0)],
        ChordQuality::Dom7 => [Some(0), Some(2), Some(0), Some(1), Some(0), Some(0)],
        ChordQuality::Maj7 => [Some(0), None, Some(1), Some(1), Some(0), None],
        ChordQuality::Min7 => [Some(0), None, Some(0), Some(0), Some(0), None],
        ChordQuality::Min9 => [Some(0), None, Some(0), Some(0), Some(0), Some(2)],
        ChordQuality::Maj9 => [Some(0), None, Some(1), Some(1), Some(0), Some(2)],
        ChordQuality::Dim7 => [Some(0), None, Some(-1), Some(0), Some(-1), None],
        ChordQuality::HalfDim7 => [Some(0), None, Some(0), Some(0), Some(-1), None],
        ChordQuality::Sus2 => [Some(0), Some(2), Some(2), Some(-1), Some(0), Some(0)],
        ChordQuality::Sus4 => [Some(0), Some(2), Some(2), Some(2), Some(0), Some(0)],
        ChordQuality::Add9 => [Some(0), Some(2), Some(2), Some(1), Some(0), Some(2)],
        // Altered 7th (#5, b9): root on E, b7 on D, M3 on G, #5 on B, b9 on high E.
        ChordQuality::Alt7 => [Some(0), None, Some(0), Some(1), Some(1), Some(1)],
    };

    // Movable 5th-string-root shapes (offsets relative to root fret on A string).
    let a_shape: [Option<i8>; 6] = match quality {
        ChordQuality::Major => [None, Some(0), Some(2), Some(2), Some(2), Some(0)],
        ChordQuality::Minor => [None, Some(0), Some(2), Some(2), Some(1), Some(0)],
        ChordQuality::Dom7 => [None, Some(0), Some(2), Some(0), Some(2), Some(0)],
        ChordQuality::Maj7 => [None, Some(0), Some(2), Some(1), Some(2), Some(0)],
        ChordQuality::Min7 => [None, Some(0), Some(2), Some(0), Some(1), Some(0)],
        // Iconic jazz/neo-soul 5th-string Min9 grip: [x, R, b3, b7, 9, x]
        ChordQuality::Min9 => [None, Some(0), Some(-2), Some(0), Some(0), None],
        // Iconic 5th-string Maj9 grip: [x, R, M3, M7, 9, x]
        ChordQuality::Maj9 => [None, Some(0), Some(-1), Some(1), Some(0), None],
        ChordQuality::Dim7 => [None, Some(0), Some(1), Some(-1), Some(1), None],
        ChordQuality::HalfDim7 => [None, Some(0), Some(1), Some(0), Some(1), None],
        ChordQuality::Sus2 => [None, Some(0), Some(2), Some(2), Some(0), Some(0)],
        ChordQuality::Sus4 => [None, Some(0), Some(2), Some(2), Some(3), Some(0)],
        ChordQuality::Add9 => [None, Some(0), Some(2), Some(4), Some(2), Some(0)],
        // 5th-string 7alt (R, M3, b7, b9, #5): offsets [x, 0, -1, 0, -1, 1]
        ChordQuality::Alt7 => [None, Some(0), Some(-1), Some(0), Some(-1), Some(1)],
    };

    let instantiate = |base: u8, shape: [Option<i8>; 6]| -> Option<(u8, [Option<u8>; 6])> {
        let min_off = shape.iter().flatten().copied().min().unwrap_or(0);
        let shift = if (base as i8 + min_off) < 0 {
            base + 12
        } else {
            base
        };
        let mut frets = [None; 6];
        for (i, off) in shape.iter().enumerate() {
            if let Some(d) = off {
                let f = shift as i16 + *d as i16;
                if !(0..=18).contains(&f) {
                    return None;
                }
                frets[i] = Some(f as u8);
            }
        }
        Some((shift, frets))
    };

    let cand_e = instantiate(fret_e, e_shape);
    let cand_a = instantiate(fret_a, a_shape);

    // Prefer the candidate with the lower neck position (easier to play on guitar).
    let chosen_frets = match (cand_e, cand_a) {
        (Some((pos_e, fe)), Some((pos_a, fa))) => {
            if pos_e <= pos_a {
                fe
            } else {
                fa
            }
        }
        (Some((_, fe)), None) => fe,
        (None, Some((_, fa))) => fa,
        (None, None) => [Some(fret_e), None, None, None, None, None],
    };

    let mut midi_notes = Vec::with_capacity(6);
    let mut min_nonzero_fret = u8::MAX;
    for (s, fret) in chosen_frets.iter().enumerate() {
        if let Some(f) = fret {
            midi_notes.push(STANDARD_GUITAR_TUNING[s] + *f);
            if *f > 0 && *f < min_nonzero_fret {
                min_nonzero_fret = *f;
            }
        }
    }
    let base_fret = if min_nonzero_fret == u8::MAX {
        0
    } else {
        min_nonzero_fret
    };

    GuitarVoicing {
        root: r,
        quality,
        frets: chosen_frets,
        midi_notes,
        base_fret,
    }
}

/// One step of a reharmonized melody accompaniment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReharmonizedStep {
    /// Input melody MIDI note number.
    pub melody_midi: u8,
    /// Suggested accompanying chord.
    pub chord: Chord,
    /// Internal harmonic compatibility & voice-leading score.
    pub score: i32,
    /// Functional harmonic role label in the key (e.g. `"I"`, `"ii9"`, `"V7alt"`, `"bVI"`).
    pub function_label: &'static str,
}

/// Suggests rich chord accompaniments for a sequence of melody MIDI notes in `key` (`0 = C` .. `11 = B`).
///
/// Balances diatonic function, colorful upper-structure melody placement (3rd/7th/9th),
/// secondary dominants / modal interchange, smooth root motion, and final tonic resolution.
pub fn reharmonize_melody(melody_midi: &[u8], key: u8) -> Vec<ReharmonizedStep> {
    if melody_midi.is_empty() {
        return Vec::new();
    }

    let k = key % 12;

    // Candidate harmonic palette in the given key: (degree_semitones, quality, label, richness_bonus)
    let palette: [(u8, ChordQuality, &'static str, i32); 16] = [
        (0, ChordQuality::Maj9, "Imaj9", 6),
        (0, ChordQuality::Maj7, "Imaj7", 5),
        (0, ChordQuality::Add9, "Iadd9", 4),
        (2, ChordQuality::Min9, "ii9", 6),
        (2, ChordQuality::Min7, "ii7", 4),
        (4, ChordQuality::Min7, "iii7", 5),
        (5, ChordQuality::Maj9, "IVmaj9", 6),
        (5, ChordQuality::Maj7, "IVmaj7", 5),
        (7, ChordQuality::Dom7, "V7", 5),
        (7, ChordQuality::Alt7, "V7alt", 6),
        (7, ChordQuality::Sus4, "Vsus4", 4),
        (9, ChordQuality::Min9, "vi9", 6),
        (9, ChordQuality::Min7, "vi7", 5),
        (11, ChordQuality::HalfDim7, "viiø7", 4),
        // Modal interchange / borrowed colors for rich reharmonization
        (8, ChordQuality::Maj7, "bVImaj7", 5),
        (10, ChordQuality::Dom7, "bVII7", 4),
    ];

    let mut out = Vec::with_capacity(melody_midi.len());
    let last_idx = melody_midi.len() - 1;

    for (idx, &mel_note) in melody_midi.iter().enumerate() {
        let mel_pc = mel_note % 12;
        let prev_chord = out.last().map(|s: &ReharmonizedStep| s.chord);

        let mut best_step = ReharmonizedStep {
            melody_midi: mel_note,
            chord: Chord::new(k, ChordQuality::Maj7),
            score: i32::MIN,
            function_label: "Imaj7",
        };

        for &(deg, quality, label, richness) in &palette {
            let root = (k + deg) % 12;
            let chord = Chord::new(root, quality);
            let rel_iv = (mel_pc + 12 - root) % 12;

            // Evaluate how well the melody note fits this chord.
            let pcs = chord.pitch_classes();
            let chord_tone_score = if pcs.contains(&mel_pc) {
                match rel_iv {
                    // Upper-structure color tones (3rd, 7th, 9th, #5/b9) sound richest under melody.
                    3 | 4 => 28,
                    10 | 11 => 30,
                    2 => 29, // 9th
                    1 | 8 => 24, // altered tension in Alt7
                    7 => 22, // 5th
                    5 => 23, // sus4
                    0 => 18, // root doubling (solid, slightly less colorful)
                    _ => 20,
                }
            } else {
                // Non-chord tone penalty (still allow consonant 9th/13th extensions mildly).
                match rel_iv {
                    2 | 9 => 4,
                    _ => -25,
                }
            };

            // Progression motion score relative to previous chord.
            let motion_score = match prev_chord {
                None => {
                    // Prefer starting on tonic or subdominant/relative minor.
                    if deg == 0 {
                        8
                    } else if deg == 9 || deg == 5 || deg == 2 {
                        4
                    } else {
                        0
                    }
                }
                Some(prev) => {
                    if prev.root == root && prev.quality == quality {
                        -12 // Discourage stagnant identical chord repetition.
                    } else {
                        let root_step = (root + 12 - prev.root) % 12;
                        match root_step {
                            5 => 10, // Circle-of-fifths motion (e.g. ii -> V, V -> I)
                            7 => 6,  // Up a fifth
                            10 | 2 | 11 | 1 => 5, // Smooth stepwise / chromatic motion
                            3 | 4 | 8 | 9 => 4,   // Mediant motion
                            _ => 1,
                        }
                    }
                }
            };

            // Encourage final melody note to resolve onto tonic when compatible.
            let cadence_bonus = if idx == last_idx && deg == 0 && pcs.contains(&mel_pc) {
                22
            } else if idx + 1 == last_idx && deg == 7 && pcs.contains(&mel_pc) {
                // Dominant setup on penultimate note.
                10
            } else {
                0
            };

            let total = chord_tone_score + richness + motion_score + cadence_bonus;
            if total > best_step.score {
                best_step = ReharmonizedStep {
                    melody_midi: mel_note,
                    chord,
                    score: total,
                    function_label: label,
                };
            }
        }

        out.push(best_step);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_chord_qualities_have_distinct_nonempty_intervals_and_parse_roundtrip() {
        for &q in &ChordQuality::ALL {
            let ivs = q.intervals();
            assert!(!ivs.is_empty());
            assert_eq!(ivs[0], 0);
            let parsed = ChordQuality::from_name(q.symbol());
            assert_eq!(parsed, Some(q));
        }
    }

    #[test]
    fn parse_note_name_handles_sharps_and_flats() {
        assert_eq!(parse_note_name("C"), Some(0));
        assert_eq!(parse_note_name("C#"), Some(1));
        assert_eq!(parse_note_name("Db"), Some(1));
        assert_eq!(parse_note_name("F#"), Some(6));
        assert_eq!(parse_note_name("Bb"), Some(10));
        assert_eq!(parse_note_name("Cb"), Some(11));
        assert_eq!(parse_note_name("invalid"), None);
    }

    #[test]
    fn suggest_progression_covers_all_styles_and_transposes_cleanly() {
        for &style in &ProgressionStyle::ALL {
            let in_c = suggest_progression(0, style);
            let in_g = suggest_progression(7, style);
            assert_eq!(in_c.len(), 4);
            assert_eq!(in_g.len(), 4);
            for (c, g) in in_c.iter().zip(in_g.iter()) {
                assert_eq!((c.root + 7) % 12, g.root);
                assert_eq!(c.quality, g.quality);
            }
            assert_eq!(ProgressionStyle::from_name(style.label()), Some(style));
        }
    }

    #[test]
    fn voice_lead_progression_minimizes_motion_and_preserves_pitch_classes() {
        let prog = suggest_progression(0, ProgressionStyle::JazzIiVI);
        let voiced = voice_lead_progression(&prog, 4);
        assert_eq!(voiced.len(), prog.len());
        assert_eq!(voiced[0].total_voice_motion, 0);

        for (step, chord) in voiced.iter().zip(prog.iter()) {
            assert!(!step.midi_notes.is_empty());
            // Strictly ascending MIDI notes.
            for w in step.midi_notes.windows(2) {
                assert!(w[0] < w[1]);
            }
            // Every pitch class of the chord is represented.
            let voiced_pcs: Vec<u8> = step.midi_notes.iter().map(|&n| n % 12).collect();
            for pc in chord.pitch_classes() {
                assert!(
                    voiced_pcs.contains(&pc),
                    "missing pitch class {} in {:?}",
                    pc,
                    step.midi_notes
                );
            }
        }

        // Smooth voice leading should keep average step motion very compact.
        let total_motion: u32 = voiced.iter().skip(1).map(|v| v.total_voice_motion).sum();
        assert!(
            total_motion <= 24,
            "expected smooth voice leading, got total motion {}",
            total_motion
        );
    }

    #[test]
    fn guitar_fretboard_voicing_is_playable_and_harmonically_accurate_for_all_roots_and_qualities() {
        for root in 0..12u8 {
            for &quality in &ChordQuality::ALL {
                let v = guitar_fretboard_voicing(root, quality);
                assert_eq!(v.root, root);
                assert_eq!(v.quality, quality);
                assert!(
                    v.midi_notes.len() >= 4,
                    "expected >= 4 sounding strings for {} {:?}",
                    note_name(root),
                    quality
                );

                // Lowest sounding string must be the chord root.
                assert_eq!(
                    v.midi_notes[0] % 12,
                    root,
                    "lowest note must be root for {} {:?}, got frets {:?}",
                    note_name(root),
                    quality,
                    v.frets
                );

                // Every sounding note must belong to the chord's pitch classes.
                let allowed_pcs = Chord::new(root, quality).pitch_classes();
                for &midi in &v.midi_notes {
                    assert!(
                        allowed_pcs.contains(&(midi % 12)),
                        "out-of-chord note {} (pc {}) in {} {:?} (frets {:?})",
                        midi,
                        midi % 12,
                        note_name(root),
                        quality,
                        v.frets
                    );
                }

                // Non-open fretted span must be playable (<= 4 frets).
                let fretted: Vec<u8> = v.frets.iter().flatten().copied().filter(|&f| f > 0).collect();
                if let (Some(&lo), Some(&hi)) = (fretted.iter().min(), fretted.iter().max()) {
                    assert!(
                        hi - lo <= 4,
                        "unplayable fret span {}..={} for {} {:?}: {:?}",
                        lo,
                        hi,
                        note_name(root),
                        quality,
                        v.frets
                    );
                }
            }
        }
    }

    #[test]
    fn reharmonize_melody_supports_melody_tones_and_resolves_to_tonic() {
        // Simple C-major melody: E5 -> F5 -> D5 -> C5
        let melody = [76u8, 77, 74, 72];
        let reharm = reharmonize_melody(&melody, 0);
        assert_eq!(reharm.len(), melody.len());

        for step in &reharm {
            let pcs = step.chord.pitch_classes();
            assert!(
                pcs.contains(&(step.melody_midi % 12)),
                "melody note {} should be a chord tone of {}",
                step.melody_midi,
                step.chord.display_name()
            );
        }

        // Final C5 should resolve on a C tonic chord.
        assert_eq!(reharm[3].chord.root, 0);
    }

    #[test]
    fn empty_inputs_return_empty_vectors_without_panicking() {
        assert!(voice_lead_progression(&[], 4).is_empty());
        assert!(reharmonize_melody(&[], 0).is_empty());
    }
}
