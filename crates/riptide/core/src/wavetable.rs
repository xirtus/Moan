// SPDX-License-Identifier: GPL-3.0-or-later
//! Wavetable storage and loaders: port of Surge XT `src/common/dsp/Wavetable.h/.cpp`
//! (`Wavetable::BuildWT`, `MipMapWT`, `Reslice`), `SurgeStorage::load_wt_wt` /
//! `load_wt_wt_mem` (`SurgeStorage.cpp`) and `SurgeStorage::load_wt_wav_portable`
//! (`WAVFileSupport.cpp`). Surge XT: Copyright 2018-2026 the Surge Synth Team, 2004-2018
//! Claes Johanson / Vember Audio, GPL-3.0-or-later.
//!
//! The C++ keeps two flat buffers plus `TableF32WeakPointers[level][table]` pointers into
//! them; here the pointers are offsets ([`Wavetable::f32_offsets`] / [`Wavetable::i16_offsets`],
//! [`NO_TABLE`] = null). Layout, padding and the int16 FIR wrap-around copies are identical.
//! The loaders work on in-memory byte slices (no_std), returning the `.wt` / `wtmd` metadata
//! XML (wavetable script) if present.
use crate::bb::basic_dsp::{float2i15_block, i152float_block, i162float_block};
use crate::consts::{FIRIPOL_I16_N, FIROFFSET_I16};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

pub const MAX_WTABLE_SIZE: usize = 4096;
pub const MAX_SUBTABLES: usize = 512;
pub const MAX_MIPMAP_LEVELS: usize = 16;
/// Offset value standing in for a null `TableF32WeakPointers` entry.
pub const NO_TABLE: u32 = u32::MAX;

/// `wt_header` from a `.wt` file (`vawt` tag). Values are host-order (already decoded from LE).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WtHeader {
    pub tag: [u8; 4],
    pub n_samples: u32,
    pub n_tables: u16,
    pub flags: u16,
}

impl WtHeader {
    pub const SIZE: usize = 12;
    /// Parse the 12-byte packed little-endian header.
    pub fn from_bytes(b: &[u8]) -> Option<WtHeader> {
        if b.len() < 12 {
            return None;
        }
        Some(WtHeader {
            tag: [b[0], b[1], b[2], b[3]],
            n_samples: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            n_tables: u16::from_le_bytes([b[8], b[9]]),
            flags: u16::from_le_bytes([b[10], b[11]]),
        })
    }
    pub fn to_bytes(&self) -> [u8; 12] {
        let mut o = [0u8; 12];
        o[..4].copy_from_slice(&self.tag);
        o[4..8].copy_from_slice(&self.n_samples.to_le_bytes());
        o[8..10].copy_from_slice(&self.n_tables.to_le_bytes());
        o[10..12].copy_from_slice(&self.flags.to_le_bytes());
        o
    }
    pub fn is_vawt(&self) -> bool {
        &self.tag == b"vawt"
    }
    /// Byte size of the sample payload that follows the header.
    pub fn data_bytes(&self) -> usize {
        let bps = if self.flags as i32 & wtflags::INT16 != 0 {
            2
        } else {
            4
        };
        bps * self.n_tables as usize * self.n_samples as usize
    }
}

pub mod wtflags {
    pub const IS_SAMPLE: i32 = 1;
    pub const LOOP_SAMPLE: i32 = 2;
    /// If this is set we have int16 in range 0-2^15
    pub const INT16: i32 = 4;
    /// and in this case, range 0-2^16 if with above
    pub const INT16_IS_16: i32 = 8;
    /// null term xml at end of file
    pub const HAS_METADATA: i32 = 0x10;
    /// re-sliced at runtime, so it no longer matches its source
    pub const USER_MODIFIED: i32 = 0x20;
}

const HRFILTER: [f32; 63] = [
    -9.637663112e-008,
    -2.216513622e-006,
    -1.200509132e-006,
    1.79627641e-005,
    1.773084477e-005,
    -5.898886593e-005,
    -8.980041457e-005,
    0.0001233910152,
    0.0002964516752,
    -0.0001573183545,
    -0.0007465034723,
    1.204636671e-018,
    0.001525280299,
    0.0006605535164,
    -0.002588451374,
    -0.002282966627,
    0.003618633142,
    0.005384810269,
    -0.003885820275,
    -0.01036664937,
    0.002154163085,
    0.0172905419,
    0.003383208299,
    -0.02569983155,
    -0.01536878385,
    0.03457865119,
    0.0387589559,
    -0.04251147807,
    -0.0895993337,
    0.04802387953,
    0.3125254214,
    0.4499996006,
    0.3125254214,
    0.04802387953,
    -0.0895993337,
    -0.04251147807,
    0.0387589559,
    0.03457865119,
    -0.01536878385,
    -0.02569983155,
    0.003383208299,
    0.0172905419,
    0.002154163085,
    -0.01036664937,
    -0.003885820275,
    0.005384810269,
    0.003618633142,
    -0.002282966627,
    -0.002588451374,
    0.0006605535164,
    0.001525280299,
    1.204636671e-018,
    -0.0007465034723,
    -0.0001573183545,
    0.0002964516752,
    0.0001233910152,
    -8.980041457e-005,
    -5.898886593e-005,
    1.773084477e-005,
    1.79627641e-005,
    -1.200509132e-006,
    -2.216513622e-006,
    -9.637663112e-008,
];

const HR_FILTER_I16: [i32; 64] = [
    1, 33, -8, -48, 31, 72, -74, -92, 143, 95, -240, -66, 364, -14, -505, 168, 642, -416, -748,
    779, 782, -1279, -687, 1951, 375, -2874, 331, 4293, -1957, -7315, 7773, 31275, 31275, 7773,
    -7315, -1957, 4293, 331, -2874, 375, 1951, -687, -1279, 782, 779, -748, -416, 642, 168, -505,
    -14, 364, -66, -240, 95, 143, -92, -74, 72, 31, -48, -8, 33, 1,
];

const MIN_F32_TABLES: usize = 3;

/// Calculate the worst-case scenario of the needed samples for a specific wavetable.
pub fn required_wt_size(table_size: i32, table_count: i32) -> usize {
    let mut size = 0usize;
    let mut ts = table_size;
    let tc = table_count + 3; // for sample padding. Should match the "3" in the AppendSilence block.
    while ts > 0 {
        size += (tc * (ts + FIROFFSET_I16 as i32 + FIRIPOL_I16_N as i32)) as usize;
        ts >>= 1;
    }
    size
}

/// Surge `GetWTIndex`.
pub fn get_wt_index(
    wave_idx: i32,
    wave_size: i32,
    num_waves: i32,
    mipmap: i32,
    padding: i32,
) -> usize {
    let mut index = wave_idx * ((wave_size >> mipmap) + padding);
    let offset = num_waves * wave_size;
    for i in 0..mipmap {
        index += offset >> i;
        index += padding * num_waves;
    }
    index as usize
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WtError {
    /// Not a `vawt` / RIFF-WAVE file.
    BadTag,
    /// Header or chunk truncated / malformed.
    Truncated,
    /// Frame size / count out of range (BuildWT refused).
    TooLarge,
    /// WAV format other than 16-bit PCM or 32-bit float, or no `fmt ` chunk.
    UnsupportedFormat,
    /// The WAV's loop metadata does not describe power-of-two frames (Surge's "cannot
    /// understand this particular .wav file").
    BadLoopData,
}

/// A built (mip-mapped) wavetable (Surge `Wavetable`).
#[derive(Clone, Debug)]
pub struct Wavetable {
    pub ever_built: bool,
    pub size: i32,
    /// Frames populated from the build data, excluding the silence BuildWT appends.
    pub data_n_tables: i32,
    /// data_n_tables with trailing silent frames trimmed off; see `source_frame_count`.
    pub source_n_tables: i32,
    pub n_tables: u32,
    pub size_po2: i32,
    pub flags: i32,
    pub dt: f32,
    /// Flattened float data (`TableF32Data`), `data_sizes` long.
    pub f32_data: Vec<f32>,
    /// Flattened int16 data (`TableI16Data`), `data_sizes` long.
    pub i16_data: Vec<i16>,
    /// Offsets into `f32_data` per [level][table] (`TableF32WeakPointers`), [`NO_TABLE`] = null.
    /// After a build its length is the number of mip levels built (`MipMapWT`'s `levels`).
    pub f32_offsets: Vec<[u32; MAX_SUBTABLES]>,
    /// Offsets into `i16_data` per [level][table] (`TableI16WeakPointers`).
    pub i16_offsets: Vec<[u32; MAX_SUBTABLES]>,
    pub data_sizes: usize,
    /// Display name (e.g. "Basic/Sine Octaves").
    pub name: String,
    /// Frame size to use for a `.wav` with no loop metadata (set by UI before a load).
    pub frame_size_if_absent: i32,
}

impl Default for Wavetable {
    fn default() -> Self {
        Self::new()
    }
}

impl Wavetable {
    /// Surge `Wavetable::Wavetable`: 35000-sample zeroed buffers, no tables.
    pub fn new() -> Self {
        let ds = 35000;
        Wavetable {
            ever_built: false,
            size: 0,
            data_n_tables: 0,
            source_n_tables: 0,
            n_tables: 0,
            size_po2: 0,
            flags: 0,
            dt: 0.0,
            f32_data: vec![0.0; ds],
            i16_data: vec![0; ds],
            f32_offsets: vec![[NO_TABLE; MAX_SUBTABLES]; MAX_MIPMAP_LEVELS],
            i16_offsets: vec![[NO_TABLE; MAX_SUBTABLES]; MAX_MIPMAP_LEVELS],
            data_sizes: ds,
            name: String::new(),
            frame_size_if_absent: -1,
        }
    }

    fn alloc_pointers(&mut self, new_size: usize) {
        self.data_sizes = new_size;
        self.f32_data = vec![0.0; new_size];
        self.i16_data = vec![0; new_size];
    }

    /// Float table for mip `level`, subtable `table` (Surge `TableF32WeakPointers[level][table]`).
    #[inline]
    pub fn table_f32(&self, level: usize, table: usize) -> &[f32] {
        match self.f32_offsets[level][table] {
            NO_TABLE => &[],
            o => &self.f32_data[o as usize..],
        }
    }
    /// Int16 table for mip `level`, subtable `table` (Surge `TableI16WeakPointers`).
    #[inline]
    pub fn table_i16(&self, level: usize, table: usize) -> &[i16] {
        match self.i16_offsets[level][table] {
            NO_TABLE => &[],
            o => &self.i16_data[o as usize..],
        }
    }
    #[inline]
    pub fn has_table_f32(&self, level: usize, table: usize) -> bool {
        self.f32_offsets
            .get(level)
            .map_or(false, |l| l[table] != NO_TABLE)
    }
    #[inline]
    pub fn has_table_i16(&self, level: usize, table: usize) -> bool {
        self.i16_offsets
            .get(level)
            .map_or(false, |l| l[table] != NO_TABLE)
    }

    /// Frames of real content: n_tables minus any trailing silent padding.
    #[inline]
    pub fn source_frame_count(&self) -> i32 {
        self.source_n_tables
    }

    /// Surge `Wavetable::BuildWT`. `wdata` is the raw little-endian sample payload
    /// (int16 if `wh.flags & INT16`, else f32), `n_tables * n_samples` samples. Short data is
    /// zero-padded (as `load_wt_wt` does for truncated files).
    pub fn build_wt(&mut self, wdata: &[u8], wh: &WtHeader, append_silence: bool) -> bool {
        let new_flags = wh.flags as i32;
        let new_tables = wh.n_tables as i32;
        let new_size = wh.n_samples as i64;

        // Reject malformed/oversized headers before writing into the fixed-size tables.
        // Validate before assigning any of it: a rejected header must leave an
        // already-built wavetable alone.
        if new_size <= 0 || new_size > MAX_WTABLE_SIZE as i64 || new_tables as usize > MAX_SUBTABLES
        {
            return false;
        }
        let new_size = new_size as i32;
        let is16 = new_flags & wtflags::INT16 != 0;
        let bps = if is16 { 2 } else { 4 };
        let need = new_tables as usize * new_size as usize * bps;
        let padded;
        let wdata: &[u8] = if wdata.len() < need {
            let mut v = Vec::from(wdata);
            v.resize(need, 0);
            padded = v;
            &padded
        } else {
            wdata
        };
        let rd_i16 = |idx: usize| i16::from_le_bytes([wdata[idx * 2], wdata[idx * 2 + 1]]);
        let rd_f32 = |idx: usize| {
            f32::from_le_bytes([
                wdata[idx * 4],
                wdata[idx * 4 + 1],
                wdata[idx * 4 + 2],
                wdata[idx * 4 + 3],
            ])
        };

        let padding: i32 = if append_silence {
            3
        } else if new_flags & wtflags::IS_SAMPLE != 0 {
            // Sample tables need three trailing silent frames.
            // Existing padding is preserved; only missing frames are appended.
            let mut trailing = 0;
            while trailing < 3 && trailing < new_tables {
                let frame_index = new_tables - 1 - trailing;
                let first = frame_index as usize * new_size as usize;
                let mut silent = true;
                let mut i = 0;
                while i < new_size as usize && silent {
                    silent = if is16 {
                        rd_i16(first + i) == 0
                    } else {
                        rd_f32(first + i) == 0.0
                    };
                    i += 1;
                }
                if !silent {
                    break;
                }
                trailing += 1;
            }
            3 - trailing
        } else {
            0
        };

        if (new_tables + padding) as usize > MAX_SUBTABLES {
            return false;
        }

        self.flags = new_flags;
        self.n_tables = new_tables as u32;
        self.size = new_size;

        // Back to the full pointer table while building (trimmed again after MipMapWT).
        self.f32_offsets
            .resize(MAX_MIPMAP_LEVELS, [NO_TABLE; MAX_SUBTABLES]);
        self.i16_offsets
            .resize(MAX_MIPMAP_LEVELS, [NO_TABLE; MAX_SUBTABLES]);

        let req_size = required_wt_size(self.size, self.n_tables as i32);
        if req_size > self.data_sizes {
            self.alloc_pointers(req_size);
        }

        let wdata_tables = self.n_tables as usize;
        self.data_n_tables = wdata_tables as i32;
        self.n_tables += padding as u32;
        self.size_po2 = (32 - (self.size as u32).leading_zeros()) as i32 - 1;
        self.dt = 1.0 / self.size as f32;

        let size = self.size;
        let nt = self.n_tables as i32;
        let su = size as usize;
        for j in 0..nt {
            self.f32_offsets[0][j as usize] = get_wt_index(j, size, nt, 0, 0) as u32;
            // + padding for a non-wrapping interpolator
            self.i16_offsets[0][j as usize] =
                get_wt_index(j, size, nt, 0, FIRIPOL_I16_N as i32) as u32;
        }
        for j in nt..MIN_F32_TABLES as i32 {
            let mut s = size as u32;
            let mut l = 0;
            while s != 0 && l < MAX_MIPMAP_LEVELS {
                let o = get_wt_index(j, size, nt, l as i32, 0);
                self.f32_offsets[l][j as usize] = o as u32;
                self.f32_data[o..o + s as usize].fill(0.0);
                s >>= 1;
                l += 1;
            }
        }

        let fo = FIROFFSET_I16;
        if self.flags & wtflags::INT16 != 0 {
            for j in 0..wdata_tables {
                let io = self.i16_offsets[0][j] as usize;
                for i in 0..su {
                    self.i16_data[io + fo + i] = rd_i16(su * j + i);
                }
                let fo32 = self.f32_offsets[0][j] as usize;
                let (src, dst) = (
                    &self.i16_data[io + fo..io + fo + su],
                    &mut self.f32_data[fo32..fo32 + su],
                );
                if self.flags & wtflags::INT16_IS_16 != 0 {
                    i162float_block(src, dst, su);
                } else {
                    i152float_block(src, dst, su);
                }
            }
        } else {
            for j in 0..wdata_tables {
                let fo32 = self.f32_offsets[0][j] as usize;
                for i in 0..su {
                    self.f32_data[fo32 + i] = rd_f32(su * j + i);
                }
                let io = self.i16_offsets[0][j] as usize;
                float2i15_block(
                    &self.f32_data[fo32..fo32 + su],
                    &mut self.i16_data[io + fo..io + fo + su],
                    su,
                );
            }
        }

        // clear any appended tables (not read, but included in table for post-silence)
        for j in wdata_tables..self.n_tables as usize {
            let o = self.f32_offsets[0][j] as usize;
            self.f32_data[o..o + su].fill(0.0);
            let io = self.i16_offsets[0][j] as usize;
            self.i16_data[io..io + su + fo].fill(0);
        }

        for j in 0..wdata_tables {
            let io = self.i16_offsets[0][j] as usize;
            self.i16_data
                .copy_within(io + fo..io + fo + fo, io + su + fo);
            self.i16_data.copy_within(io + su..io + su + fo, io);
        }

        self.mipmap_wt();
        // Port note: the offset tables are trimmed to the mip levels MipMapWT built, so
        // `f32_offsets.len()` is the usable level count (C++ leaves stale pointers above).
        let mut levels = 1usize;
        while (1 << levels) < self.size && levels < MAX_MIPMAP_LEVELS {
            levels += 1;
        }
        self.f32_offsets.truncate(levels);
        self.i16_offsets.truncate(levels);
        // Scan for trailing silence once here, so that reading the count later is free
        self.compute_source_frame_count();
        self.ever_built = true;
        true
    }

    /// Surge `Wavetable::ComputeSourceFrameCount`.
    pub fn compute_source_frame_count(&mut self) {
        self.source_n_tables = 0;
        if self.size <= 0 || self.n_tables == 0 {
            return;
        }
        let mut nf = if self.data_n_tables > 0 {
            self.data_n_tables
        } else {
            self.n_tables as i32
        };
        nf = nf.min(self.n_tables as i32);
        if self.flags & wtflags::IS_SAMPLE != 0 {
            // On a sample, trailing silence is padding: either the three frames BuildWT
            // appends, or however many of those survived a patch round-trip.
            while nf > 1 {
                if !self.has_table_f32(0, nf as usize - 1) {
                    break;
                }
                let f = &self.table_f32(0, nf as usize - 1)[..self.size as usize];
                if f.iter().any(|&x| x != 0.0) {
                    break;
                }
                nf -= 1;
            }
        }
        self.source_n_tables = nf;
    }

    /// Surge `Wavetable::FlattenSource`: concatenated top mip level of the source frames.
    pub fn flatten_source(&self) -> Vec<f32> {
        let nf = self.source_frame_count();
        if nf < 1 {
            return Vec::new();
        }
        let su = self.size as usize;
        let mut out = vec![0.0f32; nf as usize * su];
        for j in 0..nf as usize {
            if self.has_table_f32(0, j) {
                out[j * su..(j + 1) * su].copy_from_slice(&self.table_f32(0, j)[..su]);
            }
        }
        out
    }

    /// Smallest frame size the runtime re-slicer will produce.
    pub const MIN_RESLICE_SIZE: i32 = 16;

    /// Surge `Wavetable::Reslice`: rebuild in place at a new frame size and/or frame count.
    pub fn reslice(&mut self, new_size: i32, new_frames: i32, new_flags: i32) -> bool {
        if !self.ever_built {
            return false;
        }
        let src = self.flatten_source();
        if src.is_empty() {
            return false;
        }
        let as_sample = new_flags & wtflags::IS_SAMPLE != 0;
        // BuildWT appends three silent frames for a sample, and they have to fit too
        let cap = if as_sample {
            MAX_SUBTABLES as i32 - 3
        } else {
            MAX_SUBTABLES as i32
        };
        let mut sz = if new_size > 0 { new_size } else { self.size };
        sz = sz.clamp(Self::MIN_RESLICE_SIZE, MAX_WTABLE_SIZE as i32);
        // Round down to a power of two.
        sz = 1 << (31 - (sz as u32).leading_zeros());
        if new_frames > 0 {
            while new_frames as usize * sz as usize > src.len() && sz > Self::MIN_RESLICE_SIZE {
                sz >>= 1;
            }
        }
        let fit = (src.len() / sz as usize) as i32;
        if fit < 1 {
            return false;
        }
        let mut frames = if new_frames > 0 { new_frames } else { fit };
        frames = frames.min(fit).min(cap);
        if frames < 1 {
            return false;
        }
        let wh = WtHeader {
            tag: [0; 4],
            n_samples: sz as u32,
            n_tables: frames as u16,
            flags: (new_flags & !(wtflags::INT16 | wtflags::INT16_IS_16 | wtflags::HAS_METADATA))
                as u16,
        };
        let mut bytes = Vec::with_capacity(src.len() * 4);
        for v in &src {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        self.build_wt(&bytes, &wh, as_sample)
    }

    /// Surge `Wavetable::MipMapWT`.
    pub fn mipmap_wt(&mut self) {
        let mut levels = 1usize;
        while (1 << levels) < self.size && levels < MAX_MIPMAP_LEVELS {
            levels += 1;
        }
        let ns = self.n_tables as usize;
        const FILTER_SIZE: usize = 63;
        const FILTER_ID_OF: i32 = ((FILTER_SIZE - 1) >> 1) as i32;
        let fo = FIROFFSET_I16;
        let size = self.size;
        let nt = self.n_tables as i32;

        for l in 1..levels {
            let psize = (size >> (l - 1)) as i32;
            let lsize = (size >> l) as usize;
            for s in 0..ns {
                let fo_l = get_wt_index(s as i32, size, nt, l as i32, 0);
                let io_l = get_wt_index(s as i32, size, nt, l as i32, FIRIPOL_I16_N as i32);
                self.f32_offsets[l][s] = fo_l as u32;
                self.i16_offsets[l][s] = io_l as u32;

                if self.flags & wtflags::IS_SAMPLE != 0 {
                    for i in 0..lsize {
                        let mut acc = 0.0f32;
                        let mut ival: i64 = 0;
                        for a in 0..FILTER_SIZE {
                            let mut srcindex = ((i as i32) << 1) + a as i32 - FILTER_ID_OF;
                            let srctable = 0.max(s as i32 + (srcindex / psize));
                            srcindex &= psize - 1;
                            if (srctable as usize) < ns {
                                let pf = self.f32_offsets[l - 1][srctable as usize] as usize;
                                let pi = self.i16_offsets[l - 1][srctable as usize] as usize;
                                acc += HRFILTER[a] * self.f32_data[pf + srcindex as usize];
                                ival += HR_FILTER_I16[a] as i64
                                    * self.i16_data[pi + srcindex as usize + fo] as i64;
                            }
                        }
                        self.f32_data[fo_l + i] = acc;
                        self.i16_data[io_l + i + fo] = (ival >> 16).clamp(-32768, 32767) as i16;
                    }
                } else {
                    let pf = self.f32_offsets[l - 1][s] as usize;
                    let pi = self.i16_offsets[l - 1][s] as usize;
                    for i in 0..lsize {
                        let mut acc = 0.0f32;
                        for a in 0..FILTER_SIZE {
                            let idx = (((i as i32) << 1) + a as i32 - FILTER_ID_OF) & (psize - 1);
                            acc += HRFILTER[a] * self.f32_data[pf + idx as usize];
                        }
                        self.f32_data[fo_l + i] = acc;
                        let mut ival: i64 = 0;
                        for a in 0..FILTER_SIZE {
                            let idx = (((i as i32) << 1) + a as i32 - 31) & (psize - 1);
                            ival += HR_FILTER_I16[a] as i64
                                * self.i16_data[pi + idx as usize + fo] as i64;
                        }
                        self.i16_data[io_l + i + fo] = (ival >> 16).clamp(-32768, 32767) as i16;
                    }
                }
                let to_copy = fo.min(lsize);
                self.i16_data
                    .copy_within(io_l + fo..io_l + fo + to_copy, io_l + lsize + fo);
                self.i16_data
                    .copy_within(io_l + lsize..io_l + lsize + to_copy, io_l);
            }
        }
    }

    /// Surge `Wavetable::Copy`.
    pub fn copy_from(&mut self, wt: &Wavetable) {
        *self = wt.clone();
    }
}

// ---------------------------------------------------------------------------------------------
// Loaders
// ---------------------------------------------------------------------------------------------

/// Surge `SurgeStorage::load_wt_wt` / `load_wt_wt_mem` on an in-memory `.wt` file. Returns
/// the trailing metadata XML (empty if none). Truncated sample data is zero-padded, as
/// `load_wt_wt` does (the factory 'OneShot/Pulse' has this problem).
pub fn load_wt_wt(data: &[u8], wt: &mut Wavetable) -> Result<String, WtError> {
    let wh = WtHeader::from_bytes(data).ok_or(WtError::Truncated)?;
    if !wh.is_vawt() {
        return Err(WtError::BadTag);
    }
    if wh.n_samples == 0
        || wh.n_samples as usize > MAX_WTABLE_SIZE
        || wh.n_tables as usize > MAX_SUBTABLES
    {
        return Err(WtError::TooLarge);
    }
    let ds = wh.data_bytes();
    let body = &data[12..];
    let payload = &body[..ds.min(body.len())];
    let mut metadata = String::new();
    if wh.flags as i32 & wtflags::HAS_METADATA != 0 && body.len() > ds {
        let md = &body[ds..];
        let end = md.iter().position(|&c| c == 0).unwrap_or(md.len());
        metadata = String::from_utf8_lossy(&md[..end]).into_owned();
    }
    if !wt.build_wt(payload, &wh, false) {
        return Err(WtError::TooLarge);
    }
    Ok(metadata)
}

#[inline]
fn pl_int(d: &[u8]) -> u32 {
    u32::from_le_bytes([d[0], d[1], d[2], d[3]])
}
#[inline]
fn pl_short(d: &[u8]) -> u16 {
    u16::from_le_bytes([d[0], d[1]])
}

/// Header + payload a `.wav` file decodes to (what `load_wt_wav_portable` hands BuildWT).
#[derive(Clone, Debug)]
pub struct WavDecoded {
    pub header: WtHeader,
    /// Mono little-endian samples (int16 or f32 per `header.flags`).
    pub data: Vec<u8>,
    /// `append_silence` argument for BuildWT (`flags & IS_SAMPLE`).
    pub append_silence: bool,
    /// `wtmd` chunk metadata.
    pub metadata: String,
}

/// The parsing half of Surge `SurgeStorage::load_wt_wav_portable`: reads `fmt `, `data`,
/// `clm ` (Serum, `<!>2048`), `uhWT` (Hive), `srge` / `srgo` (Surge frame size), `cue `,
/// `smpl` and `wtmd` chunks and works out the frame size exactly as Surge does.
/// `frame_size_if_absent` (> 0) is used when the file has no loop metadata.
pub fn decode_wav(data: &[u8], frame_size_if_absent: i32) -> Result<WavDecoded, WtError> {
    if data.len() < 12 {
        return Err(WtError::Truncated);
    }
    // an AVI shares the outer RIFF header, so check the form type too
    if &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err(WtError::BadTag);
    }
    let mut audio_format = 0u16;
    let mut num_channels = 1u16;
    let mut bits_per_sample = 0u16;
    let (mut has_fmt, mut has_smpl, mut has_clm, mut has_cue, mut has_srge, mut has_srgo) =
        (false, false, false, false, false, false);
    let (mut clm_len, mut smpl_len, mut cue_len, mut srge_len) = (0i32, 0i32, 0i32, 0i32);
    let mut wavdata: Option<&[u8]> = None;
    let mut datasamples = 0i32;
    let mut metadata = String::new();

    let mut pos = 12usize;
    loop {
        if pos + 4 > data.len() {
            break;
        }
        let ctype = &data[pos..pos + 4];
        if pos + 8 > data.len() {
            break;
        }
        let mut cs = pl_int(&data[pos + 4..pos + 8]) as i32;
        pos += 8;
        // RIFF requires all chunks to be in 2 byte sizes
        if cs % 2 == 1 {
            cs += 1;
        }
        if cs < 0 {
            break;
        }
        let csu = cs as usize;
        if pos + csu > data.len() {
            // Surge: short read -> break. (A trailing odd-pad byte missing at EOF is tolerated
            // by taking what is there if the chunk is the data chunk.)
            if ctype == b"data" && pos + csu - 1 == data.len() {
                // fallthrough with the unpadded chunk
            } else {
                break;
            }
        }
        let chunk = &data[pos..(pos + csu).min(data.len())];
        pos += csu;
        match ctype {
            b"fmt " => {
                if cs < 16 {
                    return Err(WtError::UnsupportedFormat);
                }
                has_fmt = true;
                audio_format = pl_short(&chunk[0..]); // 1 is PCM; 3 is IEEE Float
                num_channels = pl_short(&chunk[2..]);
                bits_per_sample = pl_short(&chunk[14..]);
                if !(((audio_format == 1 && bits_per_sample == 16)
                    || (audio_format == 3 && bits_per_sample == 32))
                    && num_channels > 0)
                {
                    return Err(WtError::UnsupportedFormat);
                }
            }
            b"clm " => {
                // These all begin '<!>dddd' where d is 2048 it seems
                if cs >= 7 && &chunk[3..7] == b"2048" {
                    has_clm = true;
                    clm_len = 2048;
                }
            }
            b"uhWT" => {
                // This is HIVE metadata so treat it just like CLM / Serum
                has_clm = true;
                clm_len = 2048;
            }
            b"srge" => {
                if cs >= 8 {
                    has_srge = true;
                    srge_len = pl_int(&chunk[4..]) as i32;
                }
            }
            b"srgo" => {
                if cs >= 8 {
                    has_srgo = true;
                    srge_len = pl_int(&chunk[4..]) as i32;
                }
            }
            b"cue " => {
                let mut num_cues = if cs >= 4 { pl_int(chunk) as i32 } else { 0 };
                // trust the chunk size over the cue count it declares
                let cues_in_chunk = if cs >= 4 { (cs - 4) / 24 } else { 0 };
                if num_cues < 0 || num_cues > cues_in_chunk {
                    num_cues = cues_in_chunk;
                }
                let mut starts: Vec<i32> = Vec::new();
                for i in 0..num_cues as usize {
                    starts.push(pl_int(&chunk[4 + i * 24 + 20..]) as i32);
                }
                let mut d = -1;
                let mut regular = true;
                for i in 1..starts.len() {
                    if d == -1 {
                        d = starts[i] - starts[i - 1];
                    } else if d != starts[i] - starts[i - 1] {
                        regular = false;
                    }
                }
                if regular {
                    has_cue = true;
                    cue_len = d;
                }
            }
            b"data" => {
                // these divisors are only set by the format chunk, so require one
                if !has_fmt {
                    return Err(WtError::UnsupportedFormat);
                }
                datasamples = (cs as i64 * 8 / bits_per_sample as i64 / num_channels as i64) as i32;
                wavdata = Some(chunk);
            }
            b"wtmd" => {
                let end = chunk.iter().position(|&c| c == 0).unwrap_or(chunk.len());
                metadata = String::from_utf8_lossy(&chunk[..end]).into_owned();
            }
            b"smpl" => {
                if cs < 36 {
                    continue;
                }
                let nloops = pl_int(&chunk[28..]);
                if nloops == 0 {
                    // It seems RAPID uses a smpl block with no samples to indicate a 2048.
                    has_smpl = true;
                    smpl_len = 2048;
                }
                if nloops >= 1 && cs >= 60 {
                    let ld = |j: usize| pl_int(&chunk[36 + j * 4..]);
                    has_smpl = true;
                    smpl_len = (ld(3).wrapping_sub(ld(2)).wrapping_add(1)) as i32;
                    if smpl_len == 0 {
                        smpl_len = 2048;
                    }
                }
            }
            _ => {}
        }
    }

    if !has_fmt {
        return Err(WtError::UnsupportedFormat);
    }

    let mut loop_data = has_smpl || has_clm || has_srge;
    let mut loop_len = if has_clm {
        clm_len
    } else if has_cue {
        cue_len
    } else if has_srge {
        srge_len
    } else if has_smpl {
        smpl_len
    } else {
        -1
    };
    let mut full_range = false;
    if loop_len == -1 && frame_size_if_absent > 0 {
        loop_len = frame_size_if_absent;
        loop_data = true;
        full_range = true;
    }
    if loop_len == 0 {
        return Err(WtError::BadLoopData);
    }
    let loop_count = if loop_len != 0 {
        datasamples / loop_len
    } else {
        0
    };

    let mut flags = wtflags::IS_SAMPLE;
    let mut sh = 0;
    if loop_data {
        flags = 0;
        sh = match loop_len {
            4096 => 12,
            2048 => 11,
            1024 => 10,
            512 => 9,
            256 => 8,
            128 => 7,
            64 => 6,
            32 => 5,
            16 => 4,
            8 => 3,
            4 => 2,
            2 => 1,
            _ => {
                flags = wtflags::IS_SAMPLE;
                0
            }
        };
    }
    if loop_len != -1 && (sh == 0 || loop_count < 1) {
        return Err(WtError::BadLoopData);
    }

    let mut n_samples = 1i32 << sh;
    let sample_length = datasamples.min((MAX_WTABLE_SIZE * MAX_SUBTABLES) as i32);
    let mut n_tables = (MAX_SUBTABLES as i32).min(sample_length >> sh);
    if flags & wtflags::IS_SAMPLE != 0 {
        let mut window_size = 1024;
        if has_srgo {
            window_size = srge_len;
        }
        while window_size * 4 > sample_length && window_size > 8 {
            window_size /= 2;
        }
        n_samples = window_size;
        // Samples are built with AppendSilence, which adds 3 frames, so leave room for those.
        n_tables = (MAX_SUBTABLES as i32 - 3).min(sample_length / window_size.max(1));
    }
    if audio_format == 1 && bits_per_sample == 16 {
        flags |= wtflags::INT16;
    } else if !(audio_format == 3 && bits_per_sample == 32) {
        return Err(WtError::UnsupportedFormat);
    }
    if full_range && flags & wtflags::INT16 != 0 {
        flags |= wtflags::INT16_IS_16;
    }
    let wav = wavdata.ok_or(WtError::Truncated)?;
    let bps = bits_per_sample as usize / 8;
    let mono: Vec<u8> = if num_channels == 1 {
        Vec::from(wav)
    } else {
        let nc = num_channels as usize;
        let mut v = vec![0u8; datasamples as usize * bps];
        for i in 0..datasamples as usize {
            let s = i * bps * nc;
            if s + bps <= wav.len() {
                v[i * bps..(i + 1) * bps].copy_from_slice(&wav[s..s + bps]);
            }
        }
        v
    };
    Ok(WavDecoded {
        header: WtHeader {
            tag: *b"vawt",
            n_samples: n_samples as u32,
            n_tables: n_tables as u16,
            flags: flags as u16,
        },
        data: mono,
        append_silence: flags & wtflags::IS_SAMPLE != 0,
        metadata,
    })
}

/// Surge `SurgeStorage::load_wt_wav_portable` on an in-memory `.wav` file. Uses (and resets)
/// `wt.frame_size_if_absent` like Surge. Returns the `wtmd` metadata.
pub fn load_wt_wav(data: &[u8], wt: &mut Wavetable) -> Result<String, WtError> {
    let fsia = wt.frame_size_if_absent;
    let d = decode_wav(data, fsia)?;
    if fsia > 0 {
        wt.frame_size_if_absent = -1;
    }
    // Surge ignores BuildWT's result here and reports success.
    wt.build_wt(&d.data, &d.header, d.append_silence);
    Ok(d.metadata)
}

/// Load either format by sniffing the tag (`vawt` or `RIFF`).
pub fn load_wavetable(data: &[u8], wt: &mut Wavetable) -> Result<String, WtError> {
    if data.len() >= 4 && &data[..4] == b"vawt" {
        load_wt_wt(data, wt)
    } else {
        load_wt_wav(data, wt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_wt(
        n_samples: u32,
        n_tables: u16,
        flags: u16,
        f: impl Fn(usize, usize) -> f32,
    ) -> Vec<u8> {
        let wh = WtHeader {
            tag: *b"vawt",
            n_samples,
            n_tables,
            flags,
        };
        let mut v = Vec::from(wh.to_bytes());
        for t in 0..n_tables as usize {
            for i in 0..n_samples as usize {
                v.extend_from_slice(&f(t, i).to_le_bytes());
            }
        }
        v
    }

    #[test]
    fn build_sine_table() {
        let data = make_wt(2048, 4, 0, |t, i| {
            ((i as f32 / 2048.0) * 6.2831855 * (t + 1) as f32).sin() * 0.5
        });
        let mut wt = Wavetable::new();
        let md = load_wt_wt(&data, &mut wt).unwrap();
        assert!(md.is_empty());
        assert_eq!(wt.size, 2048);
        assert_eq!(wt.n_tables, 4);
        assert_eq!(wt.size_po2, 11);
        assert!(wt.ever_built);
        assert_eq!(wt.source_frame_count(), 4);
        // top level matches input, i16 matches *16384
        let t1 = wt.table_f32(0, 1);
        assert!((t1[100] - ((100.0 / 2048.0) * 6.2831855 * 2.0f32).sin() * 0.5).abs() < 1e-6);
        let i1 = wt.table_i16(0, 1);
        assert_eq!(i1[FIROFFSET_I16 + 100], (t1[100] * 16384.0) as i16);
        // wrap copies
        assert_eq!(i1[2048 + FIROFFSET_I16], i1[FIROFFSET_I16]);
        assert_eq!(i1[0], i1[2048]);
        // mip levels: 11 levels (2048 -> 2), each has finite values, amplitude preserved
        for l in 1..11 {
            assert!(wt.has_table_f32(l, 0));
            let t = &wt.table_f32(l, 0)[..(2048 >> l)];
            assert!(t.iter().all(|x| x.is_finite()));
        }
        let l1 = &wt.table_f32(1, 0)[..1024];
        let mx = l1.iter().fold(0.0f32, |a, &b| a.max(b.abs()));
        assert!((mx - 0.5).abs() < 0.01, "{mx}");
        assert!(!wt.has_table_f32(11, 0));
        assert_eq!(wt.f32_offsets.len(), 11);
        // reslice
        assert!(wt.reslice(1024, 0, 0));
        assert_eq!(wt.size, 1024);
        assert_eq!(wt.n_tables, 8);
    }

    #[test]
    fn wav_clm_and_sample() {
        // float mono wav, 3 frames of 2048 with a clm chunk
        let mut body = Vec::new();
        body.extend_from_slice(b"WAVE");
        body.extend_from_slice(b"fmt ");
        body.extend_from_slice(&16u32.to_le_bytes());
        body.extend_from_slice(&3u16.to_le_bytes());
        body.extend_from_slice(&1u16.to_le_bytes());
        body.extend_from_slice(&44100u32.to_le_bytes());
        body.extend_from_slice(&(44100u32 * 4).to_le_bytes());
        body.extend_from_slice(&4u16.to_le_bytes());
        body.extend_from_slice(&32u16.to_le_bytes());
        let clm = b"<!>2048 10000000 wavetable x\0";
        body.extend_from_slice(b"clm ");
        body.extend_from_slice(&(clm.len() as u32).to_le_bytes());
        body.extend_from_slice(clm);
        if clm.len() % 2 == 1 {
            body.push(0);
        }
        body.extend_from_slice(b"data");
        body.extend_from_slice(&((2048 * 3 * 4) as u32).to_le_bytes());
        for i in 0..2048 * 3 {
            body.extend_from_slice(&((i % 2048) as f32 / 2048.0 - 0.5).to_le_bytes());
        }
        let mut file = Vec::from(&b"RIFF"[..]);
        file.extend_from_slice(&(body.len() as u32).to_le_bytes());
        file.extend_from_slice(&body);
        let mut wt = Wavetable::new();
        load_wt_wav(&file, &mut wt).unwrap();
        assert_eq!(wt.size, 2048);
        assert_eq!(wt.n_tables, 3);
        assert_eq!(wt.flags & wtflags::IS_SAMPLE, 0);

        // without clm: sample mode, window 1024, 6 frames + 3 silence
        let mut file2 = file.clone();
        let p = file2.windows(4).position(|w| w == b"clm ").unwrap();
        file2[p..p + 4].copy_from_slice(b"junk");
        let mut wt2 = Wavetable::new();
        load_wt_wav(&file2, &mut wt2).unwrap();
        assert_eq!(wt2.size, 1024);
        assert_eq!(wt2.n_tables, 6 + 3);
        assert_ne!(wt2.flags & wtflags::IS_SAMPLE, 0);
        assert_eq!(wt2.source_frame_count(), 6);
    }

    #[test]
    fn rejects_oversize() {
        let mut wt = Wavetable::new();
        let data = make_wt(8192, 1, 0, |_, _| 0.0);
        assert_eq!(load_wt_wt(&data, &mut wt), Err(WtError::TooLarge));
        assert!(!wt.ever_built);
    }
}
