// SPDX-License-Identifier: GPL-3.0-or-later
//! Byte arenas standing in for the two raw buffers Surge hands to the Clouds
//! `GranularProcessor` (`block_mem`, 118784 bytes, and `block_ccm`, 65408 bytes).
//!
//! Clouds carves these up with `BufferAllocator` and re-interprets the same bytes with
//! different types depending on mode and quality: 16-bit or mu-law sample memory, FX engine
//! delay lines, correlator bit words that the pitch shifter later reuses as 16-bit samples,
//! FFT scratch, magnitude textures whose last slot holds 16-bit phases, and so on. Several of
//! those overlaps are audible (a mode switch does not always clear what the previous mode left
//! behind), so the port keeps the same byte layout and reads/writes typed values at byte
//! offsets in native byte order, exactly as the C++ does through its casts.
//!
//! Upstream's few out-of-range accesses are undefined behaviour; here reads outside an arena
//! return 0 and writes outside it are dropped.
//! Part of the Clouds port (Copyright 2014 Emilie Gillet, MIT licence; see NOTICE.md).
use alloc::vec;
use alloc::vec::Vec;

/// A byte address in one of the two arenas (`buf` 0 = large, 1 = small).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ptr {
    pub buf: u8,
    pub off: usize,
}

impl Default for Ptr {
    fn default() -> Self {
        Ptr::NULL
    }
}

impl Ptr {
    pub const NULL: Ptr = Ptr { buf: 255, off: 0 };
    #[inline(always)]
    pub fn new(buf: u8, off: usize) -> Ptr {
        Ptr { buf, off }
    }
    #[inline(always)]
    pub fn is_null(self) -> bool {
        self.buf > 1
    }
    #[inline(always)]
    pub fn add(self, bytes: usize) -> Ptr {
        Ptr {
            buf: self.buf,
            off: self.off + bytes,
        }
    }
}

pub struct Mem {
    bufs: [Vec<u8>; 2],
}

macro_rules! typed {
    ($get:ident, $set:ident, $t:ty, $n:expr) => {
        #[inline(always)]
        pub fn $get(&self, p: Ptr, i: isize) -> $t {
            let a = p.off as isize + i * $n;
            if a < 0 {
                return 0 as $t;
            }
            let a = a as usize;
            match self.bufs.get(p.buf as usize).and_then(|b| b.get(a..a + $n)) {
                Some(s) => <$t>::from_ne_bytes(s.try_into().unwrap()),
                None => 0 as $t,
            }
        }
        #[inline(always)]
        pub fn $set(&mut self, p: Ptr, i: isize, v: $t) {
            let a = p.off as isize + i * $n;
            if a < 0 {
                return;
            }
            let a = a as usize;
            if let Some(s) = self
                .bufs
                .get_mut(p.buf as usize)
                .and_then(|b| b.get_mut(a..a + $n))
            {
                s.copy_from_slice(&v.to_ne_bytes());
            }
        }
    };
}

impl Mem {
    /// Zero-filled, like `new uint8_t[len]()`.
    pub fn new(large: usize, small: usize) -> Self {
        Mem {
            bufs: [vec![0u8; large], vec![0u8; small]],
        }
    }

    pub fn len(&self, buf: u8) -> usize {
        self.bufs.get(buf as usize).map_or(0, |b| b.len())
    }

    typed!(f32, set_f32, f32, 4);
    typed!(u32, set_u32, u32, 4);
    typed!(i16, set_i16, i16, 2);
    typed!(u16, set_u16, u16, 2);
    typed!(i8, set_i8, i8, 1);

    /// `std::fill` over `n` bytes.
    pub fn fill_bytes(&mut self, p: Ptr, n: usize, byte: u8) {
        if let Some(b) = self.bufs.get_mut(p.buf as usize) {
            let end = (p.off + n).min(b.len());
            if p.off < end {
                b[p.off..end].iter_mut().for_each(|x| *x = byte);
            }
        }
    }

    /// Copy `dst.len()` floats out of the arena.
    pub fn read_f32s(&self, p: Ptr, dst: &mut [f32]) {
        for (i, d) in dst.iter_mut().enumerate() {
            *d = self.f32(p, i as isize);
        }
    }

    /// Copy floats into the arena.
    pub fn write_f32s(&mut self, p: Ptr, src: &[f32]) {
        for (i, s) in src.iter().enumerate() {
            self.set_f32(p, i as isize, *s);
        }
    }
}
