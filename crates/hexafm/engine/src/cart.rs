// SPDX-License-Identifier: GPL-3.0-or-later
//! DX7 SysEx cartridge handling (32-voice packed bulk dumps and single-voice dumps).
//! Unpack/pack layouts follow Dexed `Cartridge.cpp` (Copyright Pascal Gauthier, GPL-3).

use alloc::vec::Vec;

/// Unpacked voice: 155 DX7 parameters (Dexed order, op block 0 = OP6) + byte 155 = operator
/// on/off mask (bit `n` = op block `n`).
pub type Voice = [u8; 156];

pub const BULK_HEADER: [u8; 6] = [0xF0, 0x43, 0x00, 0x09, 0x20, 0x00];
pub const BULK_SIZE: usize = 4104;

pub const INIT_VOICE: Voice = {
    let mut v = [0u8; 156];
    let mut op = 0;
    while op < 6 {
        let o = op * 21;
        v[o] = 99;
        v[o + 1] = 99;
        v[o + 2] = 99;
        v[o + 3] = 99;
        v[o + 4] = 99;
        v[o + 5] = 99;
        v[o + 6] = 99;
        v[o + 18] = 1;
        v[o + 20] = 7;
        op += 1;
    }
    v[5 * 21 + 16] = 99; // OP1 output level
    let g = [99u8, 99, 99, 99, 50, 50, 50, 50, 0, 0, 1, 35, 0, 0, 0, 1, 0, 3, 24];
    let mut i = 0;
    while i < 19 {
        v[126 + i] = g[i];
        i += 1;
    }
    let name = *b"INIT VOICE";
    let mut i = 0;
    while i < 10 {
        v[145 + i] = name[i];
        i += 1;
    }
    v[155] = 0x3F;
    v
};

#[inline]
fn norm(v: u8, max: u8) -> u8 {
    let v = v & 0x7F;
    if v <= max {
        v
    } else {
        ((v as f32) / 255.0 * max as f32) as u8
    }
}

/// Unpack one 128-byte packed voice from a bulk dump.
pub fn unpack(bulk: &[u8]) -> Voice {
    let mut r = [0u8; 156];
    for op in 0..6 {
        let b = &bulk[op * 17..op * 17 + 17];
        let u = op * 21;
        for i in 0..11 {
            r[u + i] = norm(b[i], 99);
        }
        let lr = b[11] & 0xF;
        r[u + 11] = lr & 3;
        r[u + 12] = (lr >> 2) & 3;
        let det_rs = b[12] & 0x7F;
        r[u + 13] = det_rs & 7;
        let kvs_ams = b[13] & 0x1F;
        r[u + 14] = kvs_ams & 3;
        r[u + 15] = (kvs_ams >> 2) & 7;
        r[u + 16] = norm(b[14], 99);
        let fc = b[15] & 0x3F;
        r[u + 17] = fc & 1;
        r[u + 18] = (fc >> 1) & 0x1F;
        r[u + 19] = norm(b[16], 99);
        r[u + 20] = ((det_rs >> 3) & 0x0F).min(14);
    }
    for i in 0..8 {
        r[126 + i] = norm(bulk[102 + i], 99);
    }
    r[134] = bulk[110] & 0x1F;
    let oks_fb = bulk[111] & 0xF;
    r[135] = oks_fb & 7;
    r[136] = oks_fb >> 3;
    r[137] = norm(bulk[112], 99);
    r[138] = norm(bulk[113], 99);
    r[139] = norm(bulk[114], 99);
    r[140] = norm(bulk[115], 99);
    let l = bulk[116] & 0x7F;
    r[141] = l & 1;
    r[142] = ((l >> 1) & 7).min(5);
    r[143] = (l >> 4) & 7;
    r[144] = (bulk[117] & 0x7F).min(48);
    for i in 0..10 {
        r[145 + i] = bulk[118 + i] & 0x7F;
    }
    r[155] = 0x3F;
    r
}

/// Pack a voice into 128 bytes (operators switched off are written with output level 0).
pub fn pack(v: &Voice) -> [u8; 128] {
    let mut b = [0u8; 128];
    for op in 0..6 {
        let p = op * 17;
        let u = op * 21;
        b[p..p + 11].copy_from_slice(&v[u..u + 11]);
        b[p + 11] = (v[u + 11] & 3) | ((v[u + 12] & 3) << 2);
        b[p + 12] = (v[u + 13] & 7) | ((v[u + 20] & 0xF) << 3);
        b[p + 13] = (v[u + 14] & 3) | ((v[u + 15] & 7) << 2);
        b[p + 14] = if v[155] & (1 << op) != 0 { v[u + 16] } else { 0 };
        b[p + 15] = (v[u + 17] & 1) | ((v[u + 18] & 0x1F) << 1);
        b[p + 16] = v[u + 19];
    }
    b[102..111].copy_from_slice(&v[126..135]);
    b[111] = (v[135] & 7) | ((v[136] & 1) << 3);
    b[112..116].copy_from_slice(&v[137..141]);
    b[116] = (v[141] & 1) | ((v[142] & 7) << 1) | ((v[143] & 7) << 4);
    b[117] = v[144];
    for i in 0..10 {
        let c = v[145 + i];
        b[118 + i] = if (32..127).contains(&c) { c } else { b' ' };
    }
    b
}

pub fn checksum(data: &[u8]) -> u8 {
    let sum: u32 = data.iter().map(|&b| b as u32).sum();
    ((128 - (sum & 0x7F)) & 0x7F) as u8
}

/// Voice name as ASCII (trailing blanks trimmed).
pub fn name_of(v: &Voice) -> &str {
    let raw = &v[145..155];
    let end = raw.iter().rposition(|&c| c > b' ' && c < 127).map(|p| p + 1).unwrap_or(0);
    core::str::from_utf8(&raw[..end]).unwrap_or("")
}

#[derive(Debug, PartialEq, Eq)]
pub enum CartError {
    TooSmall,
    NotDx7,
}

/// Parse any DX7 voice SysEx: a 4104-byte 32-voice bulk dump (also found inside longer
/// streams), a raw 4096-byte headerless bank, or a 163-byte single-voice dump.
/// Returns the voices and whether every checksum matched.
pub fn parse(bytes: &[u8]) -> Result<(Vec<Voice>, bool), CartError> {
    // Single voice: F0 43 0n 00 01 1B <155> cs F7
    if bytes.len() >= 163 && bytes[0] == 0xF0 && bytes[1] == 0x43 && bytes[3] == 0x00 && bytes[4] == 0x01 && bytes[5] == 0x1B {
        let d = &bytes[6..161];
        let ok = checksum(d) == bytes[161];
        let mut v = [0u8; 156];
        for (i, &b) in d.iter().enumerate() {
            v[i] = b & 0x7F;
        }
        v[155] = 0x3F;
        return Ok((alloc::vec![v], ok));
    }
    // Scan for a 32-voice bulk dump.
    let mut i = 0;
    while i + BULK_SIZE <= bytes.len() {
        if bytes[i] == 0xF0 && bytes[i + 1] == 0x43 && bytes[i + 3] == 0x09 && bytes[i + BULK_SIZE - 1] == 0xF7 {
            let d = &bytes[i + 6..i + 6 + 4096];
            let ok = checksum(d) == bytes[i + 4102];
            return Ok(((0..32).map(|v| unpack(&d[v * 128..v * 128 + 128])).collect(), ok));
        }
        i += 1;
    }
    if bytes.len() >= 4096 && bytes[0] != 0xF0 {
        return Ok(((0..32).map(|v| unpack(&bytes[v * 128..v * 128 + 128])).collect(), false));
    }
    if bytes.len() < 163 {
        Err(CartError::TooSmall)
    } else {
        Err(CartError::NotDx7)
    }
}

/// Encode up to 32 voices as a 4104-byte bulk dump (missing slots get the init voice).
pub fn encode_bank(voices: &[Voice]) -> Vec<u8> {
    let mut out = Vec::with_capacity(BULK_SIZE);
    out.extend_from_slice(&BULK_HEADER);
    for i in 0..32 {
        out.extend_from_slice(&pack(voices.get(i).unwrap_or(&INIT_VOICE)));
    }
    let cs = checksum(&out[6..]);
    out.push(cs);
    out.push(0xF7);
    out
}

/// Encode one voice as a 163-byte single-voice dump.
pub fn encode_single(v: &Voice) -> Vec<u8> {
    let mut out = Vec::with_capacity(163);
    out.extend_from_slice(&[0xF0, 0x43, 0x00, 0x00, 0x01, 0x1B]);
    out.extend_from_slice(&v[..155]);
    let cs = checksum(&v[..155]);
    out.push(cs);
    out.push(0xF7);
    out
}
