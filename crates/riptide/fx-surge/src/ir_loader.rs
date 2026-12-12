// SPDX-License-Identifier: GPL-3.0-or-later
//! Impulse-response loading for [`crate::convolution::ConvolutionEffect`].
//!
//! Upstream keeps the IR in the FX slot's `user_data` (`irname`, `samplerate`, `left`,
//! optional `right`) and loads files through `SurgeStorage::load_audio_file`. Here the engine
//! hands the effect an [`IrData`]: build one directly from samples, or parse a RIFF/WAVE file
//! from a byte slice with [`parse_wav`].

use alloc::string::String;
use alloc::vec::Vec;

/// An impulse response (the upstream `user_data` entries).
#[derive(Clone, Debug, PartialEq)]
pub struct IrData {
    /// Display name (`irname`, the file stem upstream).
    pub name: String,
    /// Sample rate of the IR data in Hz.
    pub samplerate: f32,
    /// Left (or mono) channel.
    pub left: Vec<f32>,
    /// Right channel, if the IR is stereo.
    pub right: Option<Vec<f32>>,
}

impl IrData {
    /// `hasIR()`: a usable IR has a positive sample rate and a non-empty left channel.
    pub fn is_usable(&self) -> bool {
        !self.left.is_empty() && self.samplerate > 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IrError {
    NotRiff,
    NotWave,
    MissingFmt,
    MissingData,
    UnsupportedFormat,
    Truncated,
    Empty,
}

#[inline]
fn u16le(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(o)?, *b.get(o + 1)?]))
}
#[inline]
fn u32le(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *b.get(o)?,
        *b.get(o + 1)?,
        *b.get(o + 2)?,
        *b.get(o + 3)?,
    ]))
}

/// Parse a RIFF/WAVE (PCM 8/16/24/32-bit, IEEE float 32/64-bit, or WAVE_FORMAT_EXTENSIBLE of
/// those). Channels beyond the second are ignored, like upstream.
pub fn parse_wav(bytes: &[u8], name: &str) -> Result<IrData, IrError> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" {
        return Err(IrError::NotRiff);
    }
    if &bytes[8..12] != b"WAVE" {
        return Err(IrError::NotWave);
    }
    let mut pos = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None; // format, channels, rate, bits
    let mut data: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32le(bytes, pos + 4).ok_or(IrError::Truncated)? as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(size).min(bytes.len());
        let body = &bytes[body_start..body_end];
        if id == b"fmt " {
            if body.len() < 16 {
                return Err(IrError::Truncated);
            }
            let mut format = u16le(body, 0).unwrap();
            let channels = u16le(body, 2).unwrap();
            let rate = u32le(body, 4).unwrap();
            let bits = u16le(body, 14).unwrap();
            if format == 0xFFFE {
                // WAVE_FORMAT_EXTENSIBLE: the sub-format GUID starts with the format code
                format = u16le(body, 24).ok_or(IrError::Truncated)?;
            }
            fmt = Some((format, channels, rate, bits));
        } else if id == b"data" {
            data = Some(body);
        }
        pos = body_start + size + (size & 1);
    }
    let (format, channels, rate, bits) = fmt.ok_or(IrError::MissingFmt)?;
    let data = data.ok_or(IrError::MissingData)?;
    if channels == 0 || rate == 0 {
        return Err(IrError::UnsupportedFormat);
    }
    let bps = (bits as usize).div_ceil(8);
    let decode: fn(&[u8]) -> f32 = match (format, bits) {
        (1, 8) => |s| (s[0] as f32 - 128.0) / 128.0,
        (1, 16) => |s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0,
        (1, 24) => |s| ((i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f32) / 8388608.0,
        (1, 32) => |s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2147483648.0,
        (3, 32) => |s| f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
        (3, 64) => |s| f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]) as f32,
        _ => return Err(IrError::UnsupportedFormat),
    };
    let frame = bps * channels as usize;
    let frames = data.len() / frame;
    if frames == 0 {
        return Err(IrError::Empty);
    }
    let mut left = Vec::with_capacity(frames);
    let mut right = if channels >= 2 {
        Some(Vec::with_capacity(frames))
    } else {
        None
    };
    for f in 0..frames {
        let o = f * frame;
        left.push(decode(&data[o..o + bps]));
        if let Some(r) = right.as_mut() {
            r.push(decode(&data[o + bps..o + 2 * bps]));
        }
    }
    Ok(IrData {
        name: String::from(name),
        samplerate: rate as f32,
        left,
        right,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn wav16(ch: u16, rate: u32, samples: &[i16]) -> Vec<u8> {
        let mut v = Vec::new();
        let data_len = samples.len() * 2;
        v.extend_from_slice(b"RIFF");
        v.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
        v.extend_from_slice(b"WAVEfmt ");
        v.extend_from_slice(&16u32.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&ch.to_le_bytes());
        v.extend_from_slice(&rate.to_le_bytes());
        v.extend_from_slice(&(rate * ch as u32 * 2).to_le_bytes());
        v.extend_from_slice(&(ch * 2).to_le_bytes());
        v.extend_from_slice(&16u16.to_le_bytes());
        v.extend_from_slice(b"data");
        v.extend_from_slice(&(data_len as u32).to_le_bytes());
        for s in samples {
            v.extend_from_slice(&s.to_le_bytes());
        }
        v
    }

    #[test]
    fn parses_stereo_pcm16() {
        let w = wav16(2, 44100, &[16384, -16384, 0, 32767]);
        let ir = parse_wav(&w, "x").unwrap();
        assert_eq!(ir.samplerate, 44100.0);
        assert_eq!(ir.left, vec![0.5, 0.0]);
        assert_eq!(ir.right.unwrap(), vec![-0.5, 32767.0 / 32768.0]);
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(parse_wav(b"nope", "x"), Err(IrError::NotRiff));
    }
}
