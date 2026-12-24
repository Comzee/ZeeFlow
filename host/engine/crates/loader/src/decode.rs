// SPDX-License-Identifier: MIT
//! FLAC to a [`Track`]: the decoded track in RAM, bounded in size, checked against STREAMINFO.
//!
//! The whole FLAC decoder is this module's, std only (no crate): the container, the frame headers, every subframe type
//! (constant, verbatim, fixed and LPC predictors, wasted bits, Rice and Rice2 residuals with escaped partitions) and the
//! checks. tests/ffmpeg.rs compares it sample for sample with ffmpeg's decoder on a generated corpus.
//!
//! - **Metadata:** STREAMINFO is read by hand (exactly one: a second is `Corrupt`); every other metadata block (Vorbis comments,
//!   pictures, padding, application data) is skipped by its length, never copied.
//! - **Format gate:** 16 or 24 bit, 1 or 2 channels, the rates of [`SUPPORTED_RATES`]; STREAMINFO must give the total sample
//!   count. Every frame header is parsed here (CRC-8 checked): a frame that names a rate, a width or a channel count other
//!   than STREAMINFO's is [`LoadError::Corrupt`]; fields a frame leaves to STREAMINFO (code 0) take STREAMINFO's value.
//! - **Size gate**, before anything is allocated: the PCM bytes against `max_pcm_bytes`, and PCM plus the decoder's block
//!   buffer ([`workspace_bytes`]) against the RAM budget.
//! - **Frames:** every frame's CRC-16 is checked; the stream must end exactly at a frame boundary (a partial frame header
//!   after the last frame is `Corrupt`); the frames must hold exactly STREAMINFO's sample count; every sample must be inside the
//!   bit width.
//! - **MD5:** hashed block by block as the samples are made (so a cancel is seen between blocks and no second pass exists)
//!   and compared with STREAMINFO's MD5.

use crate::http::Body;
use crate::md5::Md5;
use crate::track::{Pcm, Progress, Track};
use crate::{Budget, Cancel, Config, Format, LoadError, Reservation, SUPPORTED_RATES};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;

/// RAM the decoder's block buffer takes for a stream whose largest block is `max_block` frames: reserved from the budget
/// beside the samples, and the only allocation the decode makes besides them.
pub fn workspace_bytes(max_block: u32, channels: u32) -> u64 {
    max_block as u64 * channels as u64 * 4
}

struct StreamInfo {
    min_block: u32,
    max_block: u32,
    format: Format,
    total: u64,
    md5: [u8; 16],
}

/// The 8 bytes of the magic and STREAMINFO's block header, STREAMINFO itself, then every other metadata block skipped.
/// Returns STREAMINFO and the offset of the first frame.
fn metadata(data: &[u8]) -> Result<(StreamInfo, usize), LoadError> {
    if data.len() < 42 || &data[..4] != b"fLaC" || data[4] & 0x7F != 0 || data[5..8] != [0, 0, 34] {
        return Err(LoadError::NotFlac);
    }
    let s = &data[8..42];
    let be = |a: usize, n: usize| s[a..a + n].iter().fold(0u64, |v, b| (v << 8) | *b as u64);
    let packed = be(10, 8);
    let info = StreamInfo {
        min_block: be(0, 2) as u32,
        max_block: be(2, 2) as u32,
        format: Format { rate: (packed >> 44) as u32, channels: ((packed >> 41) & 7) as u32 + 1, bits: ((packed >> 36) & 31) as u32 + 1 },
        total: packed & ((1 << 36) - 1),
        md5: s[18..34].try_into().unwrap(),
    };
    let mut pos = 42;
    let mut last = data[4] & 0x80 != 0;
    while !last {
        let h = data.get(pos..pos + 4).ok_or(LoadError::Corrupt)?;
        if h[0] & 0x7F == 127 {
            return Err(LoadError::Corrupt);
        }
        if h[0] & 0x7F == 0 {
            // FLAC requires exactly one STREAMINFO, and it is the first block
            return Err(LoadError::Corrupt);
        }
        last = h[0] & 0x80 != 0;
        let len = ((h[1] as usize) << 16) | ((h[2] as usize) << 8) | h[3] as usize;
        pos = pos.checked_add(4 + len).filter(|p| *p <= data.len()).ok_or(LoadError::Corrupt)?;
    }
    Ok((info, pos))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Assign {
    Independent(u32),
    LeftSide,
    RightSide,
    MidSide,
}

impl Assign {
    fn channels(self) -> u32 {
        match self {
            Assign::Independent(n) => n,
            _ => 2,
        }
    }
}

struct Header {
    /// Bytes of the header, CRC-8 included.
    len: usize,
    /// Whether the number is a sample number (variable block size) or a frame number, and its value.
    variable: bool,
    number: u64,
    block: usize,
    rate: Option<u32>,
    bits: Option<u32>,
    assign: Assign,
}

/// A frame header at the start of `d`: parsed, its CRC-8 checked. Every failure is `Corrupt`.
fn parse_header(d: &[u8]) -> Result<Header, LoadError> {
    let at = |i: usize| d.get(i).copied().ok_or(LoadError::Corrupt);
    let (b0, b1, b2, b3) = (at(0)?, at(1)?, at(2)?, at(3)?);
    // 14-bit sync, a reserved zero bit, the blocking strategy
    if b0 != 0xFF || b1 & 0xFC != 0xF8 || b1 & 2 != 0 {
        return Err(LoadError::Corrupt);
    }
    let variable = b1 & 1 != 0;
    let assign = match b3 >> 4 {
        n @ 0..=7 => Assign::Independent(n as u32 + 1),
        8 => Assign::LeftSide,
        9 => Assign::RightSide,
        10 => Assign::MidSide,
        _ => return Err(LoadError::Corrupt),
    };
    let bits = match (b3 >> 1) & 7 {
        0 => None,
        1 => Some(8),
        2 => Some(12),
        4 => Some(16),
        5 => Some(20),
        6 => Some(24),
        _ => return Err(LoadError::Corrupt),
    };
    if b3 & 1 != 0 {
        return Err(LoadError::Corrupt);
    }
    // the frame or sample number: UTF-8 style, 1 to 7 bytes
    let first = at(4)?;
    let n = first.leading_ones() as usize;
    let num_len = match n {
        0 => 1,
        2..=7 => n,
        _ => return Err(LoadError::Corrupt),
    };
    let mut number = if num_len == 1 { first as u64 } else { (first & (0x7F >> num_len)) as u64 };
    for i in 1..num_len {
        let c = at(4 + i)?;
        if c & 0xC0 != 0x80 {
            return Err(LoadError::Corrupt);
        }
        number = (number << 6) | (c & 0x3F) as u64;
    }
    let mut pos = 4 + num_len;
    let block = match b2 >> 4 {
        0 => return Err(LoadError::Corrupt),
        1 => 192,
        c @ 2..=5 => 576 << (c - 2),
        6 => {
            pos += 1;
            at(pos - 1)? as usize + 1
        }
        7 => {
            pos += 2;
            ((at(pos - 2)? as usize) << 8 | at(pos - 1)? as usize) + 1
        }
        c => 256 << (c - 8),
    };
    let rate = match b2 & 15 {
        0 => None,
        1 => Some(88_200),
        2 => Some(176_400),
        3 => Some(192_000),
        4 => Some(8_000),
        5 => Some(16_000),
        6 => Some(22_050),
        7 => Some(24_000),
        8 => Some(32_000),
        9 => Some(44_100),
        10 => Some(48_000),
        11 => Some(96_000),
        12 => {
            pos += 1;
            Some(at(pos - 1)? as u32 * 1000)
        }
        13 => {
            pos += 2;
            Some((at(pos - 2)? as u32) << 8 | at(pos - 1)? as u32)
        }
        14 => {
            pos += 2;
            Some(((at(pos - 2)? as u32) << 8 | at(pos - 1)? as u32) * 10)
        }
        _ => return Err(LoadError::Corrupt),
    };
    if !variable && n >= 7 {
        // a fixed-blocksize frame number is at most 31 bits
        return Err(LoadError::Corrupt);
    }
    if crc8(&d[..pos]) != at(pos)? {
        return Err(LoadError::Corrupt);
    }
    Ok(Header { len: pos + 1, variable, number, block, rate, bits, assign })
}

const fn crc8_table() -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u8;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x80 != 0 { (c << 1) ^ 0x07 } else { c << 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

const fn crc16_table() -> [u16; 256] {
    let mut t = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u16) << 8;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000 != 0 { (c << 1) ^ 0x8005 } else { c << 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

static CRC8: [u8; 256] = crc8_table();
static CRC16: [u16; 256] = crc16_table();

fn crc8(d: &[u8]) -> u8 {
    d.iter().fold(0u8, |c, b| CRC8[(c ^ b) as usize])
}

fn crc16(d: &[u8]) -> u16 {
    d.iter().fold(0u16, |c, b| (c << 8) ^ CRC16[((c >> 8) as u8 ^ b) as usize])
}

/// Decodes a whole fetched body: the track, or why not. Every check of the module runs; the body's bytes and the block
/// buffer's reservation go with this call, the track keeps the samples' share of the budget.
pub fn decode(cfg: &Config, uri: &str, body: Body, cancel: &Cancel, budget: &Arc<Budget>) -> Result<Track, LoadError> {
    let data = &body.bytes[..];
    // With the whole body every error is final, so the start is never "not yet".
    let mut d = Decoder::start(cfg, uri, data, data.len() as u64, true, budget)?.ok_or(LoadError::NotFlac)?;
    d.advance(data, true, cancel, u64::MAX)?;
    let track = d.finish(cancel)?;
    Ok(Arc::try_unwrap(track).expect("a track decoded here was never handed out"))
}

/// The progressive decode of `data` as if its bytes arrived in pieces of the given sizes (then the rest): the decoder is
/// given each prefix in turn, then the whole body, as the progressive load gives it the body so far after each read.
/// The track (or the error) is the whole-body decode's whatever the pieces (tests/progressive.rs holds that).
pub fn decode_in_pieces(cfg: &Config, uri: &str, data: &[u8], pieces: &[usize], cancel: &Cancel, budget: &Arc<Budget>) -> Result<Track, LoadError> {
    let d = feed(cfg, uri, data, pieces, cancel, budget)?;
    let mut d = match d {
        Some(d) => d,
        None => Decoder::start(cfg, uri, data, data.len() as u64, true, budget)?.ok_or(LoadError::NotFlac)?,
    };
    d.advance(data, true, cancel, u64::MAX)?;
    Ok(Arc::try_unwrap(d.finish(cancel)?).expect("a track decoded here was never handed out"))
}

/// The frames the progressive decode holds after the pieces alone, before the end of the stream is known (0 if it has
/// not started). Once the pieces have brought every byte the body declares that is every frame of it: the last frames
/// decode the moment their bytes arrive, not when the connection closes (tests/progressive.rs holds that).
pub fn decoded_before_end(cfg: &Config, uri: &str, data: &[u8], pieces: &[usize], cancel: &Cancel, budget: &Arc<Budget>) -> Result<u64, LoadError> {
    Ok(feed(cfg, uri, data, pieces, cancel, budget)?.map_or(0, |d| d.track().available()))
}

/// The progressive decode over each prefix of `data` the pieces make, the end of the stream not yet known: the decoder,
/// if the prefixes held its start; a refusal of STREAMINFO's is the error.
fn feed(cfg: &Config, uri: &str, data: &[u8], pieces: &[usize], cancel: &Cancel, budget: &Arc<Budget>) -> Result<Option<Decoder>, LoadError> {
    let mut d = None;
    let mut end = 0;
    for p in pieces {
        end = (end + p).min(data.len());
        if d.is_none() {
            d = Decoder::start(cfg, uri, &data[..end], data.len() as u64, false, budget)?;
        }
        if let Some(d) = d.as_mut() {
            d.advance(&data[..end], false, cancel, u64::MAX)?;
        }
    }
    Ok(d)
}

/// The FLAC decoder over a body that may still be arriving (the progressive load, README "The progressive load").
///
/// It is given the body's bytes so far each time more arrived ([`Decoder::advance`] with `complete = false`) and decodes
/// every frame that decodes from them; then, once, the whole body (`complete = true`) and [`Decoder::finish`]. A frame is
/// written to the track and counted only when it decoded and passed its checks (CRC-16, the bit-width range), so a reader
/// never sees a sample of a frame that fails. While the body is incomplete a frame that does not decode is not an error
/// yet (its bytes may not all be here): it is tried again when twice as many bytes are there past its start (so a huge
/// frame costs at most twice its length in tries), or sooner once every byte the body declares is there (its last frames
/// decode before the connection closes), and with the whole body the error is final. A frame that decodes from
/// a prefix of the body decodes the same from the whole body (every bit it read is inside the prefix: the bit reader
/// refuses to read past the end it is given), so the samples, the errors and the MD5 are exactly the whole-body decode's.
pub(crate) struct Decoder {
    info: StreamInfo,
    track: Arc<Track>,
    /// Byte offset of the next frame.
    pos: usize,
    /// While the body is incomplete: the next try waits for this many bytes.
    retry_at: usize,
    done: u64,
    frame_index: u64,
    md5: Md5,
    buf: Vec<i32>,
    lo: i32,
    hi: i32,
    _workspace: Reservation,
}

impl Decoder {
    /// From the body's first bytes: STREAMINFO and the metadata, the format and size gates, then the track's samples
    /// reserved and allocated (the whole track's, from STREAMINFO's total). `Ok(None)`: the metadata is not all here yet
    /// (only while `complete` is false). An error is final: the gates do not change with more bytes.
    pub(crate) fn start(cfg: &Config, uri: &str, data: &[u8], body_len: u64, complete: bool, budget: &Arc<Budget>) -> Result<Option<Decoder>, LoadError> {
        let (info, pos) = match metadata(data) {
            Ok(m) => m,
            Err(e) if complete => return Err(e),
            Err(_) => return Ok(None),
        };
        let format = info.format;
        if !matches!(format.bits, 16 | 24) {
            return Err(LoadError::UnsupportedBitDepth);
        }
        if !SUPPORTED_RATES.contains(&format.rate) {
            return Err(LoadError::UnsupportedRate(format.rate));
        }
        if !matches!(format.channels, 1 | 2) {
            return Err(LoadError::UnsupportedChannels);
        }
        if info.min_block < 16 || info.max_block < info.min_block {
            return Err(LoadError::Corrupt);
        }
        if info.total == 0 {
            return Err(LoadError::NoTotalSamples);
        }
        if info.md5 == [0u8; 16] && cfg.require_md5 {
            return Err(LoadError::Md5Missing);
        }
        let width = if format.bits == 16 { 2u64 } else { 4 };
        let pcm_bytes = info.total.checked_mul(format.channels as u64).and_then(|s| s.checked_mul(width)).ok_or(LoadError::TooLarge)?;
        if pcm_bytes > cfg.max_pcm_bytes {
            return Err(LoadError::TooLarge);
        }
        // The body is still held (and reserved): the samples and the block buffer must fit beside it.
        let workspace = workspace_bytes(info.max_block, format.channels);
        let reserved = budget.reserve(pcm_bytes).ok_or(LoadError::OverBudget)?;
        let _workspace = budget.reserve(workspace).ok_or(LoadError::OverBudget)?;
        let samples = (info.total * format.channels as u64) as usize;
        let pcm = Pcm::zeroed(format.bits, samples).ok_or(LoadError::OutOfMemory)?;
        let mut buf: Vec<i32> = Vec::new();
        buf.try_reserve_exact(info.max_block as usize * format.channels as usize).map_err(|_| LoadError::OutOfMemory)?;
        let limit = 1i32 << (format.bits - 1);
        let track = Arc::new(Track {
            uri: uri.into(),
            format,
            frames: info.total,
            pcm,
            progress: Arc::new(Progress::new(info.total)),
            source_bytes: body_len,
            _reserved: reserved,
        });
        Ok(Some(Decoder { info, track, pos, retry_at: 0, done: 0, frame_index: 0, md5: Md5::new(), buf, lo: -limit, hi: limit - 1, _workspace }))
    }

    /// The track being filled (its `available()` counts the frames decoded).
    pub(crate) fn track(&self) -> &Arc<Track> {
        &self.track
    }

    /// Decodes every frame `data` (the body so far, from its first byte) holds past the last one decoded. With `complete`
    /// `data` is the whole body: the frames run to its end and any error is final. Without it, a frame that does not
    /// decode waits for more bytes. The cancel flag is looked at once per frame tried. It stops early once `stop_at` frames
    /// are decoded (`u64::MAX`: never), so a caller can act on a count the moment it is reached.
    pub(crate) fn advance(&mut self, data: &[u8], complete: bool, cancel: &Cancel, stop_at: u64) -> Result<(), LoadError> {
        while self.pos < data.len() && (complete || data.len() >= self.retry_at) && self.done < stop_at {
            if cancel.is_cancelled() {
                return Err(LoadError::Cancelled);
            }
            match self.frame(data) {
                Ok(()) => {}
                Err(e) if complete => return Err(e),
                Err(_) => {
                    // Tried again once twice the bytes are in, and at the latest once every byte the body declares
                    // is: its last frames decode as they arrive, not when the connection closes (a server may hold
                    // it open after the body, and a track all in must play to its end before its load is done).
                    let have = data.len() - self.pos;
                    self.retry_at = (self.pos + (2 * have).max(have + 64 * 1024)).min(self.track.source_bytes as usize);
                    break;
                }
            }
        }
        Ok(())
    }

    /// The end of a whole body (after `advance` with `complete`): the frame count and the MD5, then the track is complete.
    pub(crate) fn finish(mut self, cancel: &Cancel) -> Result<Arc<Track>, LoadError> {
        if self.done != self.info.total {
            return Err(LoadError::SampleCount);
        }
        // A cancel that came during the last frame is still honoured: nothing after this point takes time.
        if cancel.is_cancelled() {
            return Err(LoadError::Cancelled);
        }
        // The format's own integrity check: FLAC's MD5 is over the interleaved audio, `ceil(bits/8)` little-endian bytes a sample.
        let hash = std::mem::replace(&mut self.md5, Md5::new()).finish();
        if self.info.md5 != [0u8; 16] && hash != self.info.md5 {
            return Err(LoadError::Md5Mismatch);
        }
        self.track.mark_complete();
        Ok(self.track)
    }

    /// One frame at `pos`: decoded, checked, written to the track and counted. On an error nothing is written or counted.
    fn frame(&mut self, data: &[u8]) -> Result<(), LoadError> {
        let format = self.info.format;
        let channels = format.channels as usize;
        let start = self.pos;
        let h = parse_header(&data[start..])?;
        // What the frame says must be what STREAMINFO says; what it leaves out is STREAMINFO's.
        if h.rate.is_some_and(|r| r != format.rate) || h.bits.is_some_and(|b| b != format.bits) || h.assign.channels() != format.channels {
            return Err(LoadError::Corrupt);
        }
        // the timeline: a fixed-blocksize frame carries its index, a variable one the number of its first sample
        if h.number != if h.variable { self.done } else { self.frame_index } {
            return Err(LoadError::Corrupt);
        }
        if h.block > self.info.max_block as usize || self.done + h.block as u64 > self.info.total {
            return Err(if h.block > self.info.max_block as usize { LoadError::Corrupt } else { LoadError::SampleCount });
        }
        let bs = h.block;
        let buf = &mut self.buf;
        buf.clear();
        buf.resize(bs * channels, 0);
        let mut bits = Bits::new(data, (start + h.len) * 8);
        let b = format.bits;
        match h.assign {
            Assign::Independent(n) => {
                for c in 0..n as usize {
                    subframe(&mut bits, bs, b, &mut buf[c * bs..(c + 1) * bs])?;
                }
            }
            Assign::LeftSide | Assign::MidSide => {
                subframe(&mut bits, bs, b, &mut buf[..bs])?;
                subframe(&mut bits, bs, b + 1, &mut buf[bs..2 * bs])?;
            }
            Assign::RightSide => {
                subframe(&mut bits, bs, b + 1, &mut buf[..bs])?;
                subframe(&mut bits, bs, b, &mut buf[bs..2 * bs])?;
            }
        }
        // the subframes end somewhere in a byte; the frame ends at that byte, with its CRC-16
        let end = bits.pos.div_ceil(8);
        let footer = data.get(end..end + 2).ok_or(LoadError::Corrupt)?;
        if crc16(&data[start..end]) != u16::from_be_bytes([footer[0], footer[1]]) {
            return Err(LoadError::Corrupt);
        }
        let (left, right) = buf.split_at_mut(bs);
        match h.assign {
            Assign::LeftSide => right.iter_mut().zip(left.iter()).for_each(|(s, l)| *s = l.wrapping_sub(*s)),
            Assign::RightSide => left.iter_mut().zip(right.iter()).for_each(|(s, r)| *s = s.wrapping_add(*r)),
            Assign::MidSide => left.iter_mut().zip(right.iter_mut()).for_each(|(m, s)| {
                let mid = m.wrapping_mul(2) | (*s & 1);
                *m = mid.wrapping_add(*s) >> 1;
                *s = mid.wrapping_sub(*s) >> 1;
            }),
            Assign::Independent(_) => {}
        }
        // every sample inside the stream's bit width, then interleaved
        let (first, second) = if channels == 2 { (&buf[..bs], Some(&buf[bs..2 * bs])) } else { (&buf[..bs], None) };
        for c in [Some(first), second].into_iter().flatten() {
            let (l, h) = c.iter().fold((i32::MAX, i32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
            if l < self.lo || h > self.hi {
                return Err(LoadError::Corrupt);
            }
        }
        // Checked: written to the track's samples, hashed, then counted (the count is what readers go by).
        let base = self.done as usize * channels;
        match (&self.track.pcm, second) {
            (Pcm::I16(p), None) => p[base..base + bs].iter().zip(first).for_each(|(o, v)| o.store(*v as i16, Relaxed)),
            (Pcm::I16(p), Some(r)) => p[base..base + 2 * bs].chunks_exact(2).zip(first.iter().zip(r)).for_each(|(o, (a, b))| {
                o[0].store(*a as i16, Relaxed);
                o[1].store(*b as i16, Relaxed);
            }),
            (Pcm::I32(p), None) => p[base..base + bs].iter().zip(first).for_each(|(o, v)| o.store(*v, Relaxed)),
            (Pcm::I32(p), Some(r)) => p[base..base + 2 * bs].chunks_exact(2).zip(first.iter().zip(r)).for_each(|(o, (a, b))| {
                o[0].store(*a, Relaxed);
                o[1].store(*b, Relaxed);
            }),
        }
        md5_update(&mut self.md5, format.bits, first, second);
        self.pos = end + 2;
        self.done += bs as u64;
        self.frame_index += 1;
        self.track.publish(self.done);
        Ok(())
    }
}

/// Feeds one frame's samples into the hash, interleaved, `ceil(bits/8)` little-endian bytes a sample.
fn md5_update(md5: &mut Md5, bits: u32, first: &[i32], second: Option<&[i32]>) {
    let width = if bits == 16 { 2 } else { 3 };
    let ch = 1 + second.is_some() as usize;
    let mut bytes = [0u8; 3 * 4096];
    // frames per piece: the byte buffer holds 4096 samples of 3 bytes
    let per = 4096 / ch;
    let mut i = 0;
    while i < first.len() {
        let n = per.min(first.len() - i);
        let mut k = 0;
        for f in i..i + n {
            bytes[k..k + width].copy_from_slice(&first[f].to_le_bytes()[..width]);
            k += width;
            if let Some(r) = second {
                bytes[k..k + width].copy_from_slice(&r[f].to_le_bytes()[..width]);
                k += width;
            }
        }
        md5.update(&bytes[..k]);
        i += n;
    }
}

/// An MSB-first bit reader over the body. Reading past the end is `Corrupt`.
struct Bits<'a> {
    d: &'a [u8],
    /// Bit position.
    pos: usize,
    end: usize,
}

impl<'a> Bits<'a> {
    fn new(d: &'a [u8], pos: usize) -> Bits<'a> {
        Bits { d, pos, end: d.len() * 8 }
    }

    /// The 64 bits from `pos` on, zero-padded past the end.
    fn peek(&self) -> u64 {
        let i = self.pos >> 3;
        let sh = (self.pos & 7) as u32;
        let byte = |k: usize| self.d.get(k).copied().unwrap_or(0);
        let w = if i + 8 <= self.d.len() { u64::from_be_bytes(self.d[i..i + 8].try_into().unwrap()) } else { (0..8).fold(0u64, |w, k| (w << 8) | byte(i + k) as u64) };
        if sh == 0 { w } else { (w << sh) | (byte(i + 8) >> (8 - sh)) as u64 }
    }

    /// `n` <= 32 bits as an unsigned number.
    fn read(&mut self, n: u32) -> Result<u32, LoadError> {
        if n == 0 {
            return Ok(0);
        }
        if self.pos + n as usize > self.end {
            return Err(LoadError::Corrupt);
        }
        let v = (self.peek() >> (64 - n)) as u32;
        self.pos += n as usize;
        Ok(v)
    }

    /// `n` <= 32 bits as a two's complement number.
    fn read_signed(&mut self, n: u32) -> Result<i32, LoadError> {
        if n == 0 {
            return Ok(0);
        }
        let v = self.read(n)? as i64;
        Ok(((v << (64 - n)) >> (64 - n)) as i32)
    }

    /// Zeros up to a one (the one is consumed): how many zeros, at most `max` (more is `Corrupt`). The run is also bounded by
    /// the bytes that are left, and costs time linear in them.
    fn unary(&mut self, max: u64) -> Result<u64, LoadError> {
        let mut n = 0u64;
        loop {
            let lz = self.peek().leading_zeros() as usize;
            if lz >= self.end - self.pos.min(self.end) {
                return Err(LoadError::Corrupt);
            }
            if lz < 64 {
                self.pos += lz + 1;
                n += lz as u64;
                return if n > max { Err(LoadError::Corrupt) } else { Ok(n) };
            }
            self.pos += 64;
            n += 64;
            if n > max {
                return Err(LoadError::Corrupt);
            }
        }
    }
}

/// One subframe into `out` (`bs` samples): `bps` is the channel's width (a side channel's is one more than the stream's).
fn subframe(b: &mut Bits, bs: usize, bps: u32, out: &mut [i32]) -> Result<(), LoadError> {
    if b.read(1)? != 0 {
        return Err(LoadError::Corrupt);
    }
    let kind = b.read(6)?;
    let wasted = if b.read(1)? == 1 { b.unary(32)? as u32 + 1 } else { 0 };
    if wasted >= bps {
        return Err(LoadError::Corrupt);
    }
    let bps = bps - wasted;
    // Every sample this subframe makes is a number of `bps` bits: the arithmetic below is done wide and checked before a value is
    // narrowed, so a result that is out of range (2^32 would wrap to 0) is `Corrupt`, never a different valid sample.
    let (lo, hi) = (-(1i64 << (bps - 1)), (1i64 << (bps - 1)) - 1);
    let narrow = |v: i64| -> Result<i32, LoadError> { if v < lo || v > hi { Err(LoadError::Corrupt) } else { Ok(v as i32) } };
    match kind {
        0 => {
            let v = b.read_signed(bps)?;
            out.fill(v);
        }
        1 => {
            for s in out.iter_mut() {
                *s = b.read_signed(bps)?;
            }
        }
        8..=12 => {
            let order = (kind - 8) as usize;
            if order > bs {
                return Err(LoadError::Corrupt);
            }
            for s in out[..order].iter_mut() {
                *s = b.read_signed(bps)?;
            }
            residual(b, bs, order, out)?;
            for i in order..bs {
                let x = |k: usize| out[i - k] as i64;
                let p = match order {
                    0 => 0,
                    1 => x(1),
                    2 => 2 * x(1) - x(2),
                    3 => 3 * x(1) - 3 * x(2) + x(3),
                    _ => 4 * x(1) - 6 * x(2) + 4 * x(3) - x(4),
                };
                out[i] = narrow(out[i] as i64 + p)?;
            }
        }
        32..=63 => {
            let order = (kind & 31) as usize + 1;
            if order > bs {
                return Err(LoadError::Corrupt);
            }
            for s in out[..order].iter_mut() {
                *s = b.read_signed(bps)?;
            }
            let precision = b.read(4)?;
            if precision == 15 {
                return Err(LoadError::Corrupt);
            }
            let shift = b.read_signed(5)?;
            if shift < 0 {
                return Err(LoadError::Corrupt);
            }
            let mut coef = [0i64; 32];
            for c in coef[..order].iter_mut() {
                *c = b.read_signed(precision + 1)? as i64;
            }
            residual(b, bs, order, out)?;
            for i in order..bs {
                let mut sum = 0i64;
                for (j, c) in coef[..order].iter().enumerate() {
                    sum += c * out[i - 1 - j] as i64;
                }
                out[i] = narrow(out[i] as i64 + (sum >> shift))?;
            }
        }
        _ => return Err(LoadError::Corrupt),
    }
    if wasted > 0 {
        // the restored value is a number of the channel's own width (bps + wasted): it fits an i32 by the gate above
        out.iter_mut().for_each(|v| *v <<= wasted);
    }
    Ok(())
}

/// The residual of a fixed or LPC subframe into `out[order..bs]`: Rice or Rice2 partitions, an escape parameter meaning
/// that the partition's residuals are stored as plain signed numbers of the width the partition names.
fn residual(b: &mut Bits, bs: usize, order: usize, out: &mut [i32]) -> Result<(), LoadError> {
    let method = b.read(2)?;
    if method > 1 {
        return Err(LoadError::Corrupt);
    }
    let pbits = if method == 0 { 4 } else { 5 };
    let escape = (1u32 << pbits) - 1;
    let parts = 1usize << b.read(4)?;
    if bs % parts != 0 || bs / parts < order {
        return Err(LoadError::Corrupt);
    }
    let size = bs / parts;
    let mut i = order;
    for p in 0..parts {
        let count = if p == 0 { size - order } else { size };
        let param = b.read(pbits)?;
        if param == escape {
            let n = b.read(5)?;
            for s in out[i..i + count].iter_mut() {
                *s = b.read_signed(n)?;
            }
        } else {
            for s in out[i..i + count].iter_mut() {
                // a residual is a 32-bit number, -2^31 excluded (RFC 9639): folded it is below 2^32 - 1, so the quotient is at most
                // (2^32 - 1) >> param
                let q = b.unary(u32::MAX as u64 >> param)?;
                let u = (q << param) | b.read(param)? as u64;
                let v = (u >> 1) as i64 ^ -((u & 1) as i64);
                *s = match i32::try_from(v) {
                    Ok(v) if v != i32::MIN => v,
                    _ => return Err(LoadError::Corrupt),
                };
            }
        }
        i += count;
    }
    Ok(())
}
