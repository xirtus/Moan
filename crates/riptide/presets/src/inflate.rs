// SPDX-License-Identifier: GPL-3.0-or-later
//! Minimal zlib / DEFLATE (RFC 1950 / 1951) decoder for the preset bank. Original code for
//! SYMP Riptide (no upstream file); the bank tool compresses with Python's `zlib`.
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InflateError;

struct Bits<'a> {
    d: &'a [u8],
    p: usize,
    acc: u64,
    n: u32,
}

impl<'a> Bits<'a> {
    fn need(&mut self, k: u32) -> Result<(), InflateError> {
        while self.n < k {
            let b = *self.d.get(self.p).ok_or(InflateError)?;
            self.p += 1;
            self.acc |= (b as u64) << self.n;
            self.n += 8;
        }
        Ok(())
    }
    fn get(&mut self, k: u32) -> Result<u32, InflateError> {
        if k == 0 {
            return Ok(0);
        }
        self.need(k)?;
        let v = (self.acc & ((1u64 << k) - 1)) as u32;
        self.acc >>= k;
        self.n -= k;
        Ok(v)
    }
    fn align(&mut self) {
        let r = self.n % 8;
        self.acc >>= r;
        self.n -= r;
    }
}

/// Canonical Huffman decoder (counts per length + symbols sorted by code).
struct Huff {
    count: [u16; 16],
    sym: Vec<u16>,
}

impl Huff {
    fn new(lens: &[u8]) -> Result<Huff, InflateError> {
        let mut count = [0u16; 16];
        for &l in lens {
            count[l as usize] += 1;
        }
        count[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + count[i - 1];
        }
        let mut sym = alloc::vec![0u16; lens.len()];
        for (s, &l) in lens.iter().enumerate() {
            if l != 0 {
                sym[offs[l as usize] as usize] = s as u16;
                offs[l as usize] += 1;
            }
        }
        Ok(Huff { count, sym })
    }
    fn decode(&self, b: &mut Bits) -> Result<u16, InflateError> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= b.get(1)? as i32;
            let c = self.count[len] as i32;
            if code - c < first {
                return Ok(self.sym[(index + (code - first)) as usize]);
            }
            index += c;
            first += c;
            first <<= 1;
            code <<= 1;
        }
        Err(InflateError)
    }
}

const LBASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEXT: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DBASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DEXT: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn codes(b: &mut Bits, out: &mut Vec<u8>, lit: &Huff, dist: &Huff) -> Result<(), InflateError> {
    loop {
        let s = lit.decode(b)? as usize;
        if s < 256 {
            out.push(s as u8);
        } else if s == 256 {
            return Ok(());
        } else {
            let s = s - 257;
            if s >= 29 {
                return Err(InflateError);
            }
            let len = LBASE[s] as usize + b.get(LEXT[s] as u32)? as usize;
            let ds = dist.decode(b)? as usize;
            if ds >= 30 {
                return Err(InflateError);
            }
            let d = DBASE[ds] as usize + b.get(DEXT[ds] as u32)? as usize;
            if d > out.len() {
                return Err(InflateError);
            }
            let st = out.len() - d;
            for i in 0..len {
                let c = out[st + i];
                out.push(c);
            }
        }
    }
}

/// Decode a raw DEFLATE stream.
pub fn inflate_raw(data: &[u8], size_hint: usize) -> Result<Vec<u8>, InflateError> {
    let mut out = Vec::with_capacity(size_hint);
    let mut b = Bits {
        d: data,
        p: 0,
        acc: 0,
        n: 0,
    };
    loop {
        let last = b.get(1)?;
        match b.get(2)? {
            0 => {
                b.align();
                let len = b.get(16)? as usize;
                let nlen = b.get(16)? as usize;
                if len != (!nlen & 0xffff) {
                    return Err(InflateError);
                }
                for _ in 0..len {
                    out.push(b.get(8)? as u8);
                }
            }
            1 => {
                let mut l = [0u8; 288];
                for (i, v) in l.iter_mut().enumerate() {
                    *v = match i {
                        0..=143 => 8,
                        144..=255 => 9,
                        256..=279 => 7,
                        _ => 8,
                    };
                }
                let lit = Huff::new(&l)?;
                let dist = Huff::new(&[5u8; 30])?;
                codes(&mut b, &mut out, &lit, &dist)?;
            }
            2 => {
                let nlen = b.get(5)? as usize + 257;
                let ndist = b.get(5)? as usize + 1;
                let ncode = b.get(4)? as usize + 4;
                const ORD: [usize; 19] = [
                    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
                ];
                let mut cl = [0u8; 19];
                for &o in ORD.iter().take(ncode) {
                    cl[o] = b.get(3)? as u8;
                }
                let ch = Huff::new(&cl)?;
                let mut lens = alloc::vec![0u8; nlen + ndist];
                let mut i = 0;
                while i < nlen + ndist {
                    let s = ch.decode(&mut b)?;
                    let (v, rep) = match s {
                        0..=15 => (s as u8, 1),
                        16 => {
                            if i == 0 {
                                return Err(InflateError);
                            }
                            (lens[i - 1], 3 + b.get(2)? as usize)
                        }
                        17 => (0, 3 + b.get(3)? as usize),
                        _ => (0, 11 + b.get(7)? as usize),
                    };
                    if i + rep > lens.len() {
                        return Err(InflateError);
                    }
                    for _ in 0..rep {
                        lens[i] = v;
                        i += 1;
                    }
                }
                let lit = Huff::new(&lens[..nlen])?;
                let dist = Huff::new(&lens[nlen..])?;
                codes(&mut b, &mut out, &lit, &dist)?;
            }
            _ => return Err(InflateError),
        }
        if last == 1 {
            return Ok(out);
        }
    }
}

/// Decode a zlib stream (2-byte header, DEFLATE, Adler-32 checked).
pub fn inflate_zlib(data: &[u8], size_hint: usize) -> Result<Vec<u8>, InflateError> {
    if data.len() < 6
        || data[0] & 0x0f != 8
        || ((data[0] as u16) << 8 | data[1] as u16) % 31 != 0
        || data[1] & 0x20 != 0
    {
        return Err(InflateError);
    }
    let out = inflate_raw(&data[2..], size_hint)?;
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in out.chunks(5552) {
        for &c in chunk {
            a += c as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    let n = data.len();
    let want = u32::from_be_bytes([data[n - 4], data[n - 3], data[n - 2], data[n - 1]]);
    if (b << 16 | a) != want {
        return Err(InflateError);
    }
    Ok(out)
}
