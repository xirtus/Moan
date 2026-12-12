//! Tone data: the 44 voice parameters of a Halcyon tone, plus a reader and
//! writer for the 1980s 59-byte "all parameters" tone SysEx dump that the
//! hardware this design is inspired by sends. Only the public byte layout is
//! used: no third-party code or data is included in this crate.

/// Number of per-tone parameters stored in a tone (ids 0..TONE_PARAMS).
pub const TONE_PARAMS: usize = 44;
/// Length of the tone data block in a tone SysEx message.
pub const APR_LEN: usize = 59;

/// How a raw 7-bit SysEx byte maps onto a Halcyon parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enc {
    /// 0..=127 continuous.
    Cont,
    /// Four-position switch (value >> 5).
    Sw4,
    /// Three-position switch (value >> 5, capped at 2).
    Sw3,
    /// Two-position switch (value >= 64).
    Sw2,
    /// Coarse tune, -12..=+12 semitones.
    Tune,
    /// Fine tune, -50..=+50 cents.
    Fine,
}

/// (Halcyon param id, SysEx tone byte index, encoding)
pub const APR_MAP: [(usize, usize, Enc); TONE_PARAMS] = [
    (0, 11, Enc::Sw4),  // DCO1 range
    (1, 12, Enc::Sw4),  // DCO1 wave
    (2, 13, Enc::Tune), // DCO1 tune
    (3, 14, Enc::Cont), // DCO1 LFO
    (4, 15, Enc::Cont), // DCO1 env
    (5, 16, Enc::Sw4),  // DCO2 range
    (6, 17, Enc::Sw4),  // DCO2 wave
    (7, 18, Enc::Sw4),  // DCO2 cross mod
    (8, 19, Enc::Tune), // DCO2 tune
    (9, 20, Enc::Fine), // DCO2 fine
    (10, 21, Enc::Cont), // DCO2 LFO
    (11, 22, Enc::Cont), // DCO2 env
    (12, 26, Enc::Sw4), // DCO dynamics
    (13, 27, Enc::Sw4), // DCO env mode
    (14, 28, Enc::Cont), // mix DCO1
    (15, 29, Enc::Cont), // mix DCO2
    (16, 30, Enc::Cont), // mix env
    (17, 31, Enc::Sw4), // mix dynamics
    (18, 32, Enc::Sw4), // mix env mode
    (19, 33, Enc::Sw4), // HPF
    (20, 34, Enc::Cont), // VCF cutoff
    (21, 35, Enc::Cont), // VCF resonance
    (22, 36, Enc::Cont), // VCF LFO
    (23, 37, Enc::Cont), // VCF env
    (24, 38, Enc::Cont), // VCF key follow
    (25, 39, Enc::Sw4), // VCF dynamics
    (26, 40, Enc::Sw4), // VCF env mode
    (27, 41, Enc::Cont), // VCA level
    (28, 42, Enc::Sw4), // VCA dynamics
    (29, 58, Enc::Sw2), // VCA env mode (gate / env2)
    (30, 43, Enc::Sw3), // chorus
    (31, 44, Enc::Sw3), // LFO wave
    (32, 45, Enc::Cont), // LFO delay
    (33, 46, Enc::Cont), // LFO rate
    (34, 47, Enc::Cont), // ENV1 A
    (35, 48, Enc::Cont), // ENV1 D
    (36, 49, Enc::Cont), // ENV1 S
    (37, 50, Enc::Cont), // ENV1 R
    (38, 51, Enc::Sw4), // ENV1 key
    (39, 52, Enc::Cont), // ENV2 A
    (40, 53, Enc::Cont), // ENV2 D
    (41, 54, Enc::Cont), // ENV2 S
    (42, 55, Enc::Cont), // ENV2 R
    (43, 56, Enc::Sw4), // ENV2 key
];

fn decode(enc: Enc, v: u8) -> f32 {
    let v = v.min(127);
    match enc {
        Enc::Cont => v as f32,
        Enc::Sw4 => (v >> 5) as f32,
        Enc::Sw3 => ((v >> 5).min(2)) as f32,
        Enc::Sw2 => if v >= 64 { 1.0 } else { 0.0 },
        Enc::Tune => ((v as f32 / 127.0) * 24.0 - 12.0).round(),
        Enc::Fine => (v as f32 / 127.0) * 100.0 - 50.0,
    }
}

fn encode(enc: Enc, x: f32) -> u8 {
    let b = match enc {
        Enc::Cont => x.round(),
        Enc::Sw4 | Enc::Sw3 => x.round() * 32.0,
        Enc::Sw2 => if x >= 0.5 { 64.0 } else { 0.0 },
        Enc::Tune => ((x + 12.0) / 24.0 * 127.0).round(),
        Enc::Fine => ((x + 50.0) / 100.0 * 127.0).round(),
    };
    b.clamp(0.0, 127.0) as u8
}

/// One stored sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub name: [u8; 10],
    pub params: [f32; TONE_PARAMS],
}

impl Tone {
    pub fn name_str(&self) -> &str {
        let end = self.name.iter().rposition(|&c| c != b' ' && c != 0).map_or(0, |i| i + 1);
        core::str::from_utf8(&self.name[..end]).unwrap_or("Tone")
    }

    /// Decode the 59-byte tone block (bytes after the 7-byte header).
    pub fn from_apr(data: &[u8; APR_LEN]) -> Self {
        let mut name = [b' '; 10];
        for (i, c) in data[..10].iter().enumerate() {
            name[i] = if (0x20..0x7f).contains(c) { *c } else { b' ' };
        }
        let mut params = [0.0; TONE_PARAMS];
        for &(id, idx, enc) in APR_MAP.iter() {
            params[id] = decode(enc, data[idx]);
        }
        Self { name, params }
    }

    /// Encode as a 59-byte tone block.
    pub fn to_apr(&self) -> [u8; APR_LEN] {
        let mut out = [0u8; APR_LEN];
        out[..10].copy_from_slice(&self.name);
        for &(id, idx, enc) in APR_MAP.iter() {
            out[idx] = encode(enc, self.params[id]);
        }
        out
    }

    /// Full SysEx message (F0 .. F7) for this tone on MIDI channel `ch` (0..15).
    pub fn to_sysex(&self, ch: u8) -> [u8; 7 + APR_LEN + 1] {
        let mut m = [0u8; 67];
        m[..7].copy_from_slice(&[0xF0, 0x41, 0x35, ch & 0x0F, 0x21, 0x20, 0x01]);
        m[7..66].copy_from_slice(&self.to_apr());
        m[66] = 0xF7;
        m
    }
}

/// Find every tone dump in a SysEx file (single tones, whole banks, or a
/// concatenation of several banks). Other messages are skipped.
#[cfg(feature = "std")]
pub fn parse_sysex(bytes: &[u8]) -> std::vec::Vec<Tone> {
    let mut out = std::vec::Vec::new();
    let mut i = 0;
    while i + 67 <= bytes.len() {
        let h = &bytes[i..i + 7];
        if h[0] == 0xF0 && h[1] == 0x41 && h[2] == 0x35 && h[3] < 0x10 && h[4] == 0x21 && h[5] == 0x20 && h[6] == 0x01 {
            let mut blk = [0u8; APR_LEN];
            for (d, s) in blk.iter_mut().zip(&bytes[i + 7..i + 66]) {
                // a few librarian files carry stray high bits in unused bytes
                *d = s & 0x7F;
            }
            let unnamed = blk[..10].iter().all(|&c| c == b' ' || c == 0);
            let empty = unnamed && (blk[41] == 0 || blk[28] == 0 && blk[29] == 0);
            if !empty {
                out.push(Tone::from_apr(&blk));
            }
            i += 67;
            continue;
        }
        i += 1;
    }
    out
}
