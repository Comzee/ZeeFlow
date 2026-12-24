// SPDX-License-Identifier: MIT
//! DSD inside PCM frames (DoP, "DSD over PCM").

/// What a frame offered to a [`DopReader`] turned out to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DopFrame {
    /// PCM, or DoP not yet seen for long enough to be sure.
    Pcm,
    /// 16 bits per channel were appended.
    Dsd,
    /// 32 bits were appended for each pair of channels (DSD128 over two 176.4 kHz wires).
    DsdDualWire,
}

/// Recognises DSD over PCM and takes the bits out. Samples are 24-bit words, left-justified in `i32`.
#[derive(Clone, Debug, Default)]
pub struct DopReader { last: u8, run: u32, channels: usize }

impl DopReader {
    /// Offer one PCM frame, a sample per channel. `out` has one byte vector per channel, or per pair for dual wire.
    pub fn push(&mut self, frame: &[i32], out: &mut [Vec<u8>]) -> DopFrame {
        let marker = frame.first().map_or(0, |s| (s >> 24) as u8);
        let dual = matches!(marker, 0x06 | 0xF9);
        let known = matches!(marker, 0x05 | 0xFA) || dual && frame.len() % 2 == 0;
        // SOURCE: public | DoP Open Standard 1.1, 2012, §4, markers must hold across all channels, https://dsd-guide.com/sites/default/files/white-papers/DoP_openStandard_1v1.pdf
        if self.channels != frame.len() {
            self.reset();
            self.channels = frame.len();
        }
        let needed = if dual { frame.len() / 2 } else { frame.len() };
        if !known || out.len() < needed || frame.iter().any(|s| (s >> 24) as u8 != marker) {
            self.reset();
            return DopFrame::Pcm;
        }
        // The two markers of either kind are each other's complement and must alternate.
        self.run = if self.last == !marker { self.run.saturating_add(1) } else { 1 };
        self.last = marker;
        if self.run < 32 { return DopFrame::Pcm }
        for (channel, s) in frame.iter().enumerate() {
            let target = if dual { channel / 2 } else { channel };
            out[target].extend_from_slice(&[(s >> 16) as u8, (s >> 8) as u8]);
        }
        if dual { DopFrame::DsdDualWire } else { DopFrame::Dsd }
    }

    pub fn reset(&mut self) { *self = Self::default() }
}
