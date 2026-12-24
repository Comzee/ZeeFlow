// SPDX-License-Identifier: MIT
//! DSF and DSDIFF files in, packed DSD per channel out, first bit highest. Not for the audio thread: it reads and allocates.

use crate::bits::lowest_bit_first;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom};

/// How the bytes of the channels alternate, and the bit order.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Layout { Dsf { block: usize, lowest_first: bool }, Dsdiff }

/// An open DSF or uncompressed DSDIFF file, placed at the start of the music.
#[derive(Debug)]
pub struct DsdFile<R> {
    source: R,
    layout: Layout,
    pub dsd_hz: u32,
    pub channels: usize,
    /// Whole bytes per channel still to read.
    pub remaining: u64,
}

/// Bytes per channel read at a time; the format has no blocks of its own.
const DSDIFF_BLOCK: usize = 4096;

fn bad(what: &str) -> Error { Error::new(ErrorKind::InvalidData, what) }

fn bytes<const N: usize>(source: &mut impl Read) -> Result<[u8; N]> {
    let mut b = [0; N];
    source.read_exact(&mut b)?;
    Ok(b)
}

impl<R: Read + Seek> DsdFile<R> {
    pub fn open(mut source: R) -> Result<Self> {
        match &bytes::<4>(&mut source)? {
            b"DSD " => Self::open_dsf(source),
            b"FRM8" => Self::open_dsdiff(source),
            _ => Err(bad("neither DSF nor DSDIFF")),
        }
    }

    fn open_dsf(mut source: R) -> Result<Self> {
        source.seek(SeekFrom::Start(28))?;
        if &bytes::<4>(&mut source)? != b"fmt " { return Err(bad("DSF: no fmt chunk")) }
        let format_size = u64::from_le_bytes(bytes(&mut source)?);
        let mut word = || Ok::<u32, Error>(u32::from_le_bytes(bytes(&mut source)?));
        let (_version, format, _layout, channels, dsd_hz, bits) = (word()?, word()?, word()?, word()?, word()?, word()?);
        let samples = word()? as u64 | (word()? as u64) << 32;
        let block = word()? as usize;
        if format != 0 || !matches!(bits, 1 | 8) { return Err(bad("DSF: not raw DSD")) }
        if !(1..=64).contains(&channels) || !(1..=1 << 20).contains(&block) || dsd_hz == 0 {
            return Err(bad("DSF: senseless header"));
        }
        source.seek(SeekFrom::Start(28u64.checked_add(format_size).ok_or_else(|| bad("DSF: senseless header"))?))?;
        if &bytes::<4>(&mut source)? != b"data" { return Err(bad("DSF: no data chunk")) }
        // SOURCE: public | Sony, DSF File Format Specification 1.01, data chunk and annotations 2–3, https://dsd-guide.com/sites/default/files/white-papers/DSFFileFormatSpec_E.pdf
        let size = u64::from_le_bytes(bytes(&mut source)?);
        let payload = size.checked_sub(12).ok_or_else(|| bad("DSF: invalid data size"))?;
        let blocks = payload / (block as u64 * channels as u64);
        // The last block of each channel is padded with zeros, which would be a full-scale click: the sample count, not
        // the chunk size, says where the music ends. Up to 7 last bits that do not fill a byte are left out.
        let layout = Layout::Dsf { block, lowest_first: bits == 1 };
        Ok(DsdFile { source, layout, dsd_hz, channels: channels as usize, remaining: (samples / 8).min(blocks * block as u64) })
    }

    fn open_dsdiff(mut source: R) -> Result<Self> {
        source.seek(SeekFrom::Start(12))?;
        if &bytes::<4>(&mut source)? != b"DSD " { return Err(bad("DSDIFF: not a DSD form")) }
        let (mut dsd_hz, mut channels) = (0, 0);
        loop {
            let id: [u8; 4] = bytes(&mut source)?;
            let size = u64::from_be_bytes(bytes(&mut source)?);
            let start = source.stream_position()?;
            match &id {
                b"PROP" => { source.seek(SeekFrom::Current(4))?; continue } // its parts follow as chunks of the same form
                b"FS  " => dsd_hz = u32::from_be_bytes(bytes(&mut source)?),
                b"CHNL" => channels = u16::from_be_bytes(bytes(&mut source)?) as usize,
                b"CMPR" if &bytes::<4>(&mut source)? != b"DSD " => return Err(bad("DSDIFF: DST compression is not supported")),
                b"DSD " => {
                    if dsd_hz == 0 || !(1..=64).contains(&channels) { return Err(bad("DSDIFF: rate or channels missing")) }
                    return Ok(DsdFile { source, layout: Layout::Dsdiff, dsd_hz, channels, remaining: size / channels as u64 });
                }
                _ => {}
            }
            let next = start.checked_add(size).and_then(|n| n.checked_add(size & 1)).ok_or_else(|| bad("DSDIFF: senseless size"))?;
            source.seek(SeekFrom::Start(next))?;
        }
    }

    /// Read the next block and append it to `out`, one vector per channel. Returns bytes per channel, 0 at the end.
    /// A file cut short ends early, without an error.
    pub fn read(&mut self, out: &mut [Vec<u8>]) -> Result<usize> {
        // SOURCE: own | docs/dsp/from-dsd-notes.md "Checks". Leave any tags after the declared audio alone.
        if self.remaining == 0 { return Ok(0) }
        let block = match self.layout { Layout::Dsf { block, .. } => block, Layout::Dsdiff => self.remaining.min(DSDIFF_BLOCK as u64) as usize };
        let mut raw = Vec::new();
        self.source.by_ref().take((block * self.channels) as u64).read_to_end(&mut raw)?;
        let whole = match self.layout {
            Layout::Dsf { .. } if raw.len() < block * self.channels => 0,
            Layout::Dsf { .. } => block,
            Layout::Dsdiff => raw.len() / self.channels,
        };
        let count = whole.min(usize::try_from(self.remaining).unwrap_or(usize::MAX));
        if count == 0 { return Ok(0) }
        for (channel, o) in out.iter_mut().enumerate().take(self.channels) {
            let from = o.len();
            match self.layout {
                Layout::Dsf { lowest_first, .. } => {
                    o.extend_from_slice(&raw[channel * block..][..count]);
                    if lowest_first { lowest_bit_first(&mut o[from..]) }
                }
                Layout::Dsdiff => o.extend(raw.iter().skip(channel).step_by(self.channels).take(count)),
            }
        }
        self.remaining -= count as u64;
        Ok(count)
    }
}
