// SPDX-License-Identifier: MIT
//! Reads one channel of a WAV file as 64-bit floats: 8 to 32-bit integers, 32 and 64-bit floats, plain, extensible,
//! RF64 and BW64.

use crate::{err, Result};
use std::path::Path;

pub struct Wav {
    pub rate: u32,
    pub channels: usize,
    pub samples: Vec<f64>,
}

// SOURCE: public | RIFF/WAVE chunks and the ds64 chunk of RF64/BW64: Rec. ITU-R BS.2088-2, 2025, Annex 1,
//
pub fn read(path: &Path, channel: usize) -> Result<Wav> {
    let data = std::fs::read(path).or_else(|e| err(format!("{}: {e}", path.display())))?;
    parse(&data, channel).or_else(|e| err(format!("{}: {e}", path.display())))
}

pub fn parse(data: &[u8], channel: usize) -> Result<Wav> {
    let u16_at = |i: usize| data.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |i: usize| data.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let long = match data.get(0..4) {
        Some(b"RIFF") => false,
        Some(b"RF64") | Some(b"BW64") => true,
        _ => return err("not a WAV file"),
    };
    if data.get(8..12) != Some(b"WAVE") {
        return err("not a WAV file");
    }
    let (mut format, mut long_size, mut at) = (None, None, 12);
    while let (Some(id), Some(size)) = (data.get(at..at + 4), u32_at(at + 4)) {
        let (body, mut size) = (at + 8, size as usize);
        match id {
            b"ds64" => long_size = data.get(body + 8..body + 16).map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()) as usize),
            b"fmt " => {
                let mut tag = u16_at(body);
                if tag == Some(0xFFFE) {
                    tag = u16_at(body + 24); // extensible: the true format leads the sub-format identifier
                }
                format = tag.zip(u16_at(body + 2)).zip(u32_at(body + 4)).zip(u16_at(body + 14));
            }
            b"data" => {
                if long && size == u32::MAX as usize {
                    size = long_size.unwrap_or(size);
                }
                let Some((((tag, channels), rate), bits)) = format else { return err("the format chunk is missing") };
                return samples(&data[body..data.len().min(body.saturating_add(size))], tag, channels as usize, rate, bits, channel);
            }
            _ => {}
        }
        at = body.saturating_add(size).saturating_add(size & 1);
    }
    err("the file holds no samples")
}

fn samples(data: &[u8], tag: u16, channels: usize, rate: u32, bits: u16, channel: usize) -> Result<Wav> {
    let width = bits as usize / 8;
    if channel >= channels {
        return err(format!("there is no channel {channel}; the file has {channels}"));
    }
    if rate == 0 {
        return err("the sampling rate is 0");
    }
    let read: fn(&[u8]) -> f64 = match (tag, bits) {
        (1, 8) => |b| (b[0] as f64 - 128.0) / 128.0,
        (1, 16) => |b| i16::from_le_bytes([b[0], b[1]]) as f64 / 32_768.0,
        (1, 24) => |b| i32::from_le_bytes([0, b[0], b[1], b[2]]) as f64 / 2_147_483_648.0,
        (1, 32) => |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64 / 2_147_483_648.0,
        (3, 32) => |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
        (3, 64) => |b| f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
        _ => return err(format!("unsupported sample format (tag {tag}, {bits} bits)")),
    };
    let samples: Vec<f64> = data.chunks_exact(width * channels).map(|frame| read(&frame[width * channel..])).collect();
    if samples.is_empty() || samples.iter().any(|x| !x.is_finite()) {
        return err("the file holds no samples, or samples that are not numbers");
    }
    Ok(Wav { rate, channels, samples })
}
