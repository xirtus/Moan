//! Zero-dependency `MVX1` FP16/FP32 binary weight format loader & writer.
//!
//! Layout (all multi-byte integers little-endian):
//! - `[0..4]`  : magic `b"MVX1"`
//! - `[4..8]`  : `version: u32` (`1`)
//! - `[8..12]` : `header_json_len: u32` (`H`)
//! - `[12..12+H]` : UTF-8 JSON header describing model kind, hyperparameters, and tensor table
//! - `[12+H..payload_start]` : zero-padding to an 8-byte boundary
//! - `[payload_start..]` : contiguous raw tensor buffers (each 8-byte aligned; tensor offsets are
//!   relative to `payload_start`).
//!
//! Untrusted bytes are bounds-checked with checked arithmetic everywhere — zero `unwrap()` or
//! `expect()` panics are possible on malformed inputs.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::path::Path;

pub const MVX1_MAGIC: [u8; 4] = *b"MVX1";
pub const MVX1_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mvx1Error {
    TooShort {
        actual: usize,
        expected: usize,
    },
    InvalidMagic([u8; 4]),
    UnsupportedVersion(u32),
    InvalidHeaderUtf8(String),
    InvalidHeaderJson(String),
    TensorNotFound(String),
    UnsupportedDtype {
        name: String,
        dtype: String,
    },
    TensorOutOfBounds {
        name: String,
        offset: usize,
        nbytes: usize,
        payload_len: usize,
    },
    TensorByteLengthMismatch {
        name: String,
        expected: usize,
        actual: usize,
    },
    ShapeOverflow {
        name: String,
    },
    ShapeMismatch {
        name: String,
        expected: Vec<usize>,
        actual: Vec<usize>,
    },
    InvalidModelKind {
        expected: String,
        actual: String,
    },
    InvalidConfig(String),
    Io(String),
}

impl fmt::Display for Mvx1Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort { actual, expected } => {
                write!(f, "MVX1 buffer too short: {actual} bytes (expected at least {expected})")
            }
            Self::InvalidMagic(m) => {
                write!(f, "MVX1 invalid magic: {:?} (expected b\"MVX1\")", m)
            }
            Self::UnsupportedVersion(v) => write!(f, "MVX1 unsupported version: {v}"),
            Self::InvalidHeaderUtf8(e) => write!(f, "MVX1 header UTF-8 error: {e}"),
            Self::InvalidHeaderJson(e) => write!(f, "MVX1 header JSON error: {e}"),
            Self::TensorNotFound(name) => write!(f, "MVX1 missing tensor: {name}"),
            Self::UnsupportedDtype { name, dtype } => {
                write!(f, "MVX1 tensor `{name}` has unsupported dtype `{dtype}`")
            }
            Self::TensorOutOfBounds { name, offset, nbytes, payload_len } => write!(
                f,
                "MVX1 tensor `{name}` range {offset}..+{nbytes} exceeds payload length {payload_len}"
            ),
            Self::TensorByteLengthMismatch { name, expected, actual } => write!(
                f,
                "MVX1 tensor `{name}` byte length mismatch: expected {expected}, got {actual}"
            ),
            Self::ShapeOverflow { name } => write!(f, "MVX1 tensor `{name}` shape overflows usize"),
            Self::ShapeMismatch { name, expected, actual } => write!(
                f,
                "MVX1 tensor `{name}` shape mismatch: expected {expected:?}, got {actual:?}"
            ),
            Self::InvalidModelKind { expected, actual } => {
                write!(f, "MVX1 model kind mismatch: expected `{expected}`, got `{actual}`")
            }
            Self::InvalidConfig(msg) => write!(f, "MVX1 invalid config: {msg}"),
            Self::Io(msg) => write!(f, "MVX1 I/O error: {msg}"),
        }
    }
}

impl std::error::Error for Mvx1Error {}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Mvx1TensorMeta {
    pub name: String,
    pub dtype: String,
    pub shape: Vec<usize>,
    pub offset: usize,
    pub nbytes: usize,
}

fn default_sr() -> usize {
    48_000
}
fn default_hop() -> usize {
    240
}
fn default_n_fft() -> usize {
    1024
}
fn default_n_bins() -> usize {
    513
}
fn default_n_mels() -> usize {
    48
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Mvx1Header {
    pub kind: String,
    #[serde(default = "default_sr")]
    pub sr: usize,
    #[serde(default = "default_hop")]
    pub hop: usize,
    #[serde(default = "default_n_fft")]
    pub n_fft: usize,
    #[serde(default = "default_n_bins")]
    pub n_bins: usize,
    #[serde(default = "default_n_mels")]
    pub n_mels: usize,
    pub tensors: Vec<Mvx1TensorMeta>,
}

/// Exact IEEE-754 binary16 (`u16`) -> binary32 (`f32`) conversion.
///
/// Correctly handles normals, subnormals, `+0.0` / `-0.0`, `+inf` / `-inf`, and quiet NaN.
#[inline]
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits & 0x8000) as u32) << 16;
    let exp = ((bits >> 10) & 0x1f) as u32;
    let mant = (bits & 0x03ff) as u32;

    let out_bits = if exp == 0 {
        if mant == 0 {
            sign
        } else {
            // Subnormal: normalize mantissa so hidden bit (0x0400) is set.
            let mut m = mant;
            let mut e: i32 = -14;
            while (m & 0x0400) == 0 {
                m <<= 1;
                e -= 1;
            }
            m &= 0x03ff;
            let f_exp = ((e + 127) as u32) << 23;
            let f_mant = m << 13;
            sign | f_exp | f_mant
        }
    } else if exp == 31 {
        if mant == 0 {
            sign | 0x7f80_0000
        } else {
            // Preserve quiet NaN with payload.
            sign | 0x7fc0_0000 | (mant << 13)
        }
    } else {
        let f_exp = (exp + (127 - 15)) << 23;
        let f_mant = mant << 13;
        sign | f_exp | f_mant
    };

    f32::from_bits(out_bits)
}

/// Exact IEEE-754 binary32 (`f32`) -> binary16 (`u16`) conversion using round-to-nearest-even.
#[inline]
pub fn f32_to_f16(val: f32) -> u16 {
    let bits = val.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32;
    let mant = bits & 0x007f_ffff;

    if exp == 0xff {
        return if mant == 0 {
            sign | 0x7c00
        } else {
            sign | 0x7e00 | ((mant >> 13) as u16)
        };
    }

    if exp == 0 {
        // f32 zero or subnormal underflows to signed zero in f16.
        return sign;
    }

    let unbiased = exp - 127;
    if unbiased > 15 {
        return sign | 0x7c00;
    }

    if unbiased < -14 {
        // Subnormal or underflow in f16 (minimum subnormal is 2^-24).
        if unbiased < -25 {
            return sign;
        }
        let full_mant = mant | 0x0080_0000;
        let shift = ((-14 - unbiased) as u32) + 13; // 14..=24
        let half = 1u32 << (shift - 1);
        let mask = (1u32 << shift) - 1;
        let rem = full_mant & mask;
        let mut out = (full_mant >> shift) as u16;
        if rem > half || (rem == half && (out & 1) != 0) {
            out += 1;
        }
        return sign | out;
    }

    // Normal f16.
    let h_exp = (unbiased + 15) as u16;
    let rem = mant & 0x1fff;
    let mut h_mant = (mant >> 13) as u16;
    if rem > 0x1000 || (rem == 0x1000 && (h_mant & 1) != 0) {
        h_mant += 1;
        if h_mant == 0x0400 {
            let next_exp = h_exp + 1;
            if next_exp >= 31 {
                return sign | 0x7c00;
            }
            return sign | (next_exp << 10);
        }
    }
    sign | (h_exp << 10) | h_mant
}

#[inline]
fn align8(n: usize) -> Option<usize> {
    n.checked_add(7).map(|v| v & !7)
}

fn checked_numel(name: &str, shape: &[usize]) -> Result<usize, Mvx1Error> {
    let mut n: usize = 1;
    for &d in shape {
        n = n.checked_mul(d).ok_or_else(|| Mvx1Error::ShapeOverflow { name: name.to_string() })?;
    }
    Ok(n)
}

/// Parsed, bounds-verified `MVX1` file held in memory.
#[derive(Debug, Clone)]
pub struct Mvx1File {
    header: Mvx1Header,
    raw_header: serde_json::Value,
    tensor_index: HashMap<String, usize>,
    payload: Vec<u8>,
}

impl Mvx1File {
    /// Parse and validate an `MVX1` binary blob from bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Mvx1Error> {
        if bytes.len() < 12 {
            return Err(Mvx1Error::TooShort { actual: bytes.len(), expected: 12 });
        }
        let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if magic != MVX1_MAGIC {
            return Err(Mvx1Error::InvalidMagic(magic));
        }
        let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if version != MVX1_VERSION {
            return Err(Mvx1Error::UnsupportedVersion(version));
        }
        let header_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let header_end = 12usize
            .checked_add(header_len)
            .ok_or(Mvx1Error::TooShort { actual: bytes.len(), expected: usize::MAX })?;
        if header_end > bytes.len() {
            return Err(Mvx1Error::TooShort { actual: bytes.len(), expected: header_end });
        }

        let payload_start = align8(header_end)
            .ok_or(Mvx1Error::TooShort { actual: bytes.len(), expected: usize::MAX })?;
        if payload_start > bytes.len() {
            return Err(Mvx1Error::TooShort { actual: bytes.len(), expected: payload_start });
        }

        let header_str = std::str::from_utf8(&bytes[12..header_end])
            .map_err(|e| Mvx1Error::InvalidHeaderUtf8(e.to_string()))?;
        let raw_header: serde_json::Value = serde_json::from_str(header_str)
            .map_err(|e| Mvx1Error::InvalidHeaderJson(e.to_string()))?;
        let header: Mvx1Header = serde_json::from_value(raw_header.clone())
            .map_err(|e| Mvx1Error::InvalidHeaderJson(e.to_string()))?;

        let payload = &bytes[payload_start..];
        let mut tensor_index = HashMap::with_capacity(header.tensors.len());
        for (idx, meta) in header.tensors.iter().enumerate() {
            let elem_bytes: usize = match meta.dtype.as_str() {
                "f16" => 2,
                "f32" => 4,
                other => {
                    return Err(Mvx1Error::UnsupportedDtype {
                        name: meta.name.clone(),
                        dtype: other.to_string(),
                    });
                }
            };
            let numel = checked_numel(&meta.name, &meta.shape)?;
            let expected_nbytes = numel
                .checked_mul(elem_bytes)
                .ok_or_else(|| Mvx1Error::ShapeOverflow { name: meta.name.clone() })?;
            if meta.nbytes != expected_nbytes {
                return Err(Mvx1Error::TensorByteLengthMismatch {
                    name: meta.name.clone(),
                    expected: expected_nbytes,
                    actual: meta.nbytes,
                });
            }
            let end = meta.offset.checked_add(meta.nbytes).ok_or_else(|| {
                Mvx1Error::TensorOutOfBounds {
                    name: meta.name.clone(),
                    offset: meta.offset,
                    nbytes: meta.nbytes,
                    payload_len: payload.len(),
                }
            })?;
            if end > payload.len() {
                return Err(Mvx1Error::TensorOutOfBounds {
                    name: meta.name.clone(),
                    offset: meta.offset,
                    nbytes: meta.nbytes,
                    payload_len: payload.len(),
                });
            }
            tensor_index.insert(meta.name.clone(), idx);
        }

        Ok(Self {
            header,
            raw_header,
            tensor_index,
            payload: payload.to_vec(),
        })
    }

    /// Read and parse an `MVX1` file from disk.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, Mvx1Error> {
        let bytes = std::fs::read(path).map_err(|e| Mvx1Error::Io(e.to_string()))?;
        Self::from_bytes(&bytes)
    }

    pub fn header(&self) -> &Mvx1Header {
        &self.header
    }

    pub fn header_json(&self) -> &serde_json::Value {
        &self.raw_header
    }

    pub fn header_usize(&self, key: &str, default: usize) -> Result<usize, Mvx1Error> {
        match self.raw_header.get(key) {
            None => Ok(default),
            Some(v) => v
                .as_u64()
                .and_then(|u| usize::try_from(u).ok())
                .ok_or_else(|| Mvx1Error::InvalidConfig(format!("field `{key}` must be usize"))),
        }
    }

    pub fn header_usize_vec(&self, key: &str, default: &[usize]) -> Result<Vec<usize>, Mvx1Error> {
        match self.raw_header.get(key) {
            None => Ok(default.to_vec()),
            Some(v) => {
                let arr = v.as_array().ok_or_else(|| {
                    Mvx1Error::InvalidConfig(format!("field `{key}` must be an array"))
                })?;
                let mut out = Vec::with_capacity(arr.len());
                for item in arr {
                    let u = item
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or_else(|| {
                            Mvx1Error::InvalidConfig(format!(
                                "field `{key}` element must be usize"
                            ))
                        })?;
                    out.push(u);
                }
                Ok(out)
            }
        }
    }

    pub fn has_tensor(&self, name: &str) -> bool {
        self.tensor_index.contains_key(name)
    }

    pub fn tensor_meta(&self, name: &str) -> Option<&Mvx1TensorMeta> {
        self.tensor_index.get(name).map(|&idx| &self.header.tensors[idx])
    }

    /// Decode a named tensor (`f16` or `f32`) into a contiguous `Vec<f32>`.
    pub fn tensor_f32(&self, name: &str) -> Result<Vec<f32>, Mvx1Error> {
        let meta = self
            .tensor_meta(name)
            .ok_or_else(|| Mvx1Error::TensorNotFound(name.to_string()))?;
        let slice = self
            .payload
            .get(meta.offset..meta.offset + meta.nbytes)
            .ok_or_else(|| Mvx1Error::TensorOutOfBounds {
                name: meta.name.clone(),
                offset: meta.offset,
                nbytes: meta.nbytes,
                payload_len: self.payload.len(),
            })?;

        match meta.dtype.as_str() {
            "f16" => {
                let count = slice.len() / 2;
                let mut out = Vec::with_capacity(count);
                for chunk in slice.chunks_exact(2) {
                    let bits = u16::from_le_bytes([chunk[0], chunk[1]]);
                    out.push(f16_to_f32(bits));
                }
                Ok(out)
            }
            "f32" => {
                let count = slice.len() / 4;
                let mut out = Vec::with_capacity(count);
                for chunk in slice.chunks_exact(4) {
                    let val = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                    out.push(val);
                }
                Ok(out)
            }
            other => Err(Mvx1Error::UnsupportedDtype {
                name: meta.name.clone(),
                dtype: other.to_string(),
            }),
        }
    }

    /// Decode a named tensor into `Vec<f32>`, checking its exact shape first.
    pub fn tensor_f32_with_shape(
        &self,
        name: &str,
        expected_shape: &[usize],
    ) -> Result<Vec<f32>, Mvx1Error> {
        let meta = self
            .tensor_meta(name)
            .ok_or_else(|| Mvx1Error::TensorNotFound(name.to_string()))?;
        if meta.shape.as_slice() != expected_shape {
            return Err(Mvx1Error::ShapeMismatch {
                name: name.to_string(),
                expected: expected_shape.to_vec(),
                actual: meta.shape.clone(),
            });
        }
        self.tensor_f32(name)
    }
}

/// Deterministic writer for valid 8-byte aligned `MVX1` binary blobs (used for unit tests,
/// synthetic benchmarking models, and tooling).
pub struct Mvx1Writer {
    header_map: serde_json::Map<String, serde_json::Value>,
    tensors: Vec<Mvx1TensorMeta>,
    payload: Vec<u8>,
}

impl Mvx1Writer {
    pub fn new(kind: &str) -> Self {
        let mut header_map = serde_json::Map::new();
        header_map.insert("kind".to_string(), serde_json::Value::String(kind.to_string()));
        header_map.insert("sr".to_string(), serde_json::Value::from(48_000u64));
        header_map.insert("hop".to_string(), serde_json::Value::from(240u64));
        header_map.insert("n_fft".to_string(), serde_json::Value::from(1024u64));
        header_map.insert("n_bins".to_string(), serde_json::Value::from(513u64));
        header_map.insert("n_mels".to_string(), serde_json::Value::from(48u64));
        Self { header_map, tensors: Vec::new(), payload: Vec::new() }
    }

    pub fn set_meta_usize(&mut self, key: &str, value: usize) {
        self.header_map.insert(key.to_string(), serde_json::Value::from(value as u64));
    }

    pub fn set_meta_usize_vec(&mut self, key: &str, values: &[usize]) {
        let arr: Vec<serde_json::Value> =
            values.iter().map(|&v| serde_json::Value::from(v as u64)).collect();
        self.header_map.insert(key.to_string(), serde_json::Value::Array(arr));
    }

    fn pad_payload_to_8(&mut self) {
        while self.payload.len() % 8 != 0 {
            self.payload.push(0);
        }
    }

    pub fn add_f16(&mut self, name: &str, shape: &[usize], data: &[f32]) -> Result<(), Mvx1Error> {
        let numel = checked_numel(name, shape)?;
        if data.len() != numel {
            return Err(Mvx1Error::TensorByteLengthMismatch {
                name: name.to_string(),
                expected: numel * 2,
                actual: data.len() * 2,
            });
        }
        self.pad_payload_to_8();
        let offset = self.payload.len();
        self.payload.reserve(data.len() * 2);
        for &v in data {
            self.payload.extend_from_slice(&f32_to_f16(v).to_le_bytes());
        }
        let nbytes = data.len() * 2;
        self.tensors.push(Mvx1TensorMeta {
            name: name.to_string(),
            dtype: "f16".to_string(),
            shape: shape.to_vec(),
            offset,
            nbytes,
        });
        Ok(())
    }

    pub fn add_f32(&mut self, name: &str, shape: &[usize], data: &[f32]) -> Result<(), Mvx1Error> {
        let numel = checked_numel(name, shape)?;
        if data.len() != numel {
            return Err(Mvx1Error::TensorByteLengthMismatch {
                name: name.to_string(),
                expected: numel * 4,
                actual: data.len() * 4,
            });
        }
        self.pad_payload_to_8();
        let offset = self.payload.len();
        self.payload.reserve(data.len() * 4);
        for &v in data {
            self.payload.extend_from_slice(&v.to_le_bytes());
        }
        let nbytes = data.len() * 4;
        self.tensors.push(Mvx1TensorMeta {
            name: name.to_string(),
            dtype: "f32".to_string(),
            shape: shape.to_vec(),
            offset,
            nbytes,
        });
        Ok(())
    }

    pub fn finish(mut self) -> Result<Vec<u8>, Mvx1Error> {
        let tensors_val = serde_json::to_value(&self.tensors)
            .map_err(|e| Mvx1Error::InvalidHeaderJson(e.to_string()))?;
        self.header_map.insert("tensors".to_string(), tensors_val);
        let header_bytes = serde_json::to_vec(&serde_json::Value::Object(self.header_map))
            .map_err(|e| Mvx1Error::InvalidHeaderJson(e.to_string()))?;
        let header_len = u32::try_from(header_bytes.len())
            .map_err(|_| Mvx1Error::InvalidConfig("header exceeds u32".to_string()))?;

        let header_end = 12 + header_bytes.len();
        let payload_start = align8(header_end)
            .ok_or_else(|| Mvx1Error::InvalidConfig("header alignment overflow".to_string()))?;

        let mut out = Vec::with_capacity(payload_start + self.payload.len());
        out.extend_from_slice(&MVX1_MAGIC);
        out.extend_from_slice(&MVX1_VERSION.to_le_bytes());
        out.extend_from_slice(&header_len.to_le_bytes());
        out.extend_from_slice(&header_bytes);
        out.resize(payload_start, 0u8);
        out.extend_from_slice(&self.payload);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mvx1_f16_roundtrip_and_malformed_input_errors() {
        // 1. Exhaustive all-65536 IEEE-754 f16 -> f32 -> f16 exact roundtrip!
        for bits in 0u32..=0xffff {
            let h = bits as u16;
            let f = f16_to_f32(h);
            let h2 = f32_to_f16(f);
            let exp = (h >> 10) & 0x1f;
            let mant = h & 0x03ff;
            if exp == 31 && mant != 0 {
                // NaN must stay NaN.
                assert!(f.is_nan(), "expected NaN for {h:#06x}");
                assert_eq!((h2 >> 10) & 0x1f, 31);
                assert_ne!(h2 & 0x03ff, 0);
            } else {
                assert_eq!(h, h2, "f16 roundtrip mismatch for {h:#06x} -> {f} -> {h2:#06x}");
            }
        }

        // Spot-check canonical values.
        assert_eq!(f16_to_f32(0x0000), 0.0);
        assert!(f16_to_f32(0x8000).is_sign_negative() && f16_to_f32(0x8000) == 0.0);
        assert_eq!(f16_to_f32(0x3c00), 1.0);
        assert_eq!(f16_to_f32(0xbc00), -1.0);
        assert_eq!(f16_to_f32(0x7bff), 65504.0);
        assert_eq!(f16_to_f32(0x7c00), f32::INFINITY);
        assert_eq!(f16_to_f32(0xfc00), f32::NEG_INFINITY);
        assert_eq!(f16_to_f32(0x0001), 2.0f32.powi(-24));
        assert_eq!(f16_to_f32(0x0400), 2.0f32.powi(-14));

        // 2. Roundtrip Mvx1Writer -> Mvx1File with both f16 and f32 tensors.
        let mut w = Mvx1Writer::new("causal_wavehax_v15");
        w.set_meta_usize("channels", 192);
        w.set_meta_usize_vec("dilations", &[1, 2, 4, 8]);
        let f16_vals = vec![0.0, -0.5, 0.125, 1.5, -3.25, 42.0];
        let f32_vals = vec![1.2345678, -9.876543, 1e-5];
        w.add_f16("t_f16", &[2, 3], &f16_vals).unwrap();
        w.add_f32("t_f32", &[3], &f32_vals).unwrap();
        let bytes = w.finish().unwrap();

        let parsed = Mvx1File::from_bytes(&bytes).unwrap();
        assert_eq!(parsed.header().kind, "causal_wavehax_v15");
        assert_eq!(parsed.header_usize("channels", 0).unwrap(), 192);
        assert_eq!(parsed.header_usize_vec("dilations", &[]).unwrap(), vec![1, 2, 4, 8]);
        assert_eq!(parsed.tensor_f32_with_shape("t_f16", &[2, 3]).unwrap(), f16_vals);
        assert_eq!(parsed.tensor_f32_with_shape("t_f32", &[3]).unwrap(), f32_vals);
        assert!(matches!(
            parsed.tensor_f32("does_not_exist"),
            Err(Mvx1Error::TensorNotFound(_))
        ));
        assert!(matches!(
            parsed.tensor_f32_with_shape("t_f16", &[3, 2]),
            Err(Mvx1Error::ShapeMismatch { .. })
        ));

        // 3. Malformed inputs must ALWAYS return clean Err (0 panics!).
        assert!(matches!(Mvx1File::from_bytes(&[]), Err(Mvx1Error::TooShort { .. })));
        assert!(matches!(Mvx1File::from_bytes(b"MVX1\x01"), Err(Mvx1Error::TooShort { .. })));

        let mut bad_magic = bytes.clone();
        bad_magic[0] = b'X';
        assert!(matches!(Mvx1File::from_bytes(&bad_magic), Err(Mvx1Error::InvalidMagic(_))));

        let mut bad_ver = bytes.clone();
        bad_ver[4..8].copy_from_slice(&99u32.to_le_bytes());
        assert!(matches!(Mvx1File::from_bytes(&bad_ver), Err(Mvx1Error::UnsupportedVersion(99))));

        let mut huge_hlen = bytes.clone();
        huge_hlen[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(Mvx1File::from_bytes(&huge_hlen), Err(Mvx1Error::TooShort { .. })));

        // Truncate payload by 1 byte -> TensorOutOfBounds.
        assert!(matches!(
            Mvx1File::from_bytes(&bytes[..bytes.len() - 1]),
            Err(Mvx1Error::TensorOutOfBounds { .. })
        ));

        // Invalid UTF-8 in header.
        let mut bad_utf8 = Vec::new();
        bad_utf8.extend_from_slice(&MVX1_MAGIC);
        bad_utf8.extend_from_slice(&1u32.to_le_bytes());
        bad_utf8.extend_from_slice(&4u32.to_le_bytes());
        bad_utf8.extend_from_slice(&[0xff, 0xfe, 0xfd, 0xfc]);
        assert!(matches!(Mvx1File::from_bytes(&bad_utf8), Err(Mvx1Error::InvalidHeaderUtf8(_))));

        // Invalid JSON in header.
        let mut bad_json = Vec::new();
        bad_json.extend_from_slice(&MVX1_MAGIC);
        bad_json.extend_from_slice(&1u32.to_le_bytes());
        bad_json.extend_from_slice(&4u32.to_le_bytes());
        bad_json.extend_from_slice(b"{bad");
        assert!(matches!(Mvx1File::from_bytes(&bad_json), Err(Mvx1Error::InvalidHeaderJson(_))));

        // Unsupported dtype & byte-length mismatch.
        let bad_dtype_hdr =
            br#"{"kind":"test","tensors":[{"name":"a","dtype":"bf16","shape":[2],"offset":0,"nbytes":4}]}"#;
        let mut bad_dtype = Vec::new();
        bad_dtype.extend_from_slice(&MVX1_MAGIC);
        bad_dtype.extend_from_slice(&1u32.to_le_bytes());
        bad_dtype.extend_from_slice(&(bad_dtype_hdr.len() as u32).to_le_bytes());
        bad_dtype.extend_from_slice(bad_dtype_hdr);
        while bad_dtype.len() % 8 != 0 {
            bad_dtype.push(0);
        }
        bad_dtype.extend_from_slice(&[0u8; 8]);
        assert!(matches!(
            Mvx1File::from_bytes(&bad_dtype),
            Err(Mvx1Error::UnsupportedDtype { .. })
        ));
    }
}
