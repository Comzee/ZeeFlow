// SPDX-License-Identifier: MIT
//! A FLAC encoder for the tests: valid streams made in memory (no audio file is in git), with every field a test needs to
//! get wrong on purpose. Fixed-predictor (order 2), constant and verbatim subframes, Rice-coded residuals, independent
//! channels, explicit sample rate and width in every frame header, CRC-8 and CRC-16 as the format wants them.

use engine_loader::md5::Md5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stereo {
    Independent,
    Left,
    Right,
    Mid,
}

/// How the stream is written (all valid FLAC unless a field says it lies).
#[derive(Debug, Clone, Copy)]
pub struct Style {
    /// Frame headers leave the rate / the width to STREAMINFO (code 0).
    pub inherit_rate: bool,
    pub inherit_bps: bool,
    /// Frame headers NAME another rate / width than STREAMINFO's (a lie).
    pub frame_rate: Option<u32>,
    pub frame_bps: Option<u32>,
    pub stereo: Stereo,
    /// Variable-blocksize frames (the header holds the first sample's number).
    pub variable: bool,
    /// The standard block size codes where one exists (else the 8- or 16-bit form).
    pub std_block_codes: bool,
    /// Bytes of metadata blocks before the first frame: a Vorbis comment, application data, padding.
    pub vorbis: usize,
    pub application: usize,
    pub padding: usize,
    /// Fixed predictor order 0..=4, or (when `lpc` is set) the LPC predictor it names.
    pub fixed_order: u8,
    /// 0: fixed predictors; 1: LPC order 2, shift 0; 2: LPC order 3, shift 2, 5-bit coefficients.
    pub lpc: u8,
    /// Low bits every sample has zero, written as wasted bits.
    pub wasted: u32,
    /// Rice partition order (used only where the block divides and the first partition holds the predictor's warm-up).
    pub partition_order: u32,
    /// Rice2 (5-bit parameters, method 1) or Rice (4-bit, method 0).
    pub rice2: bool,
    /// Every odd partition is written as escaped (plain signed numbers) residuals.
    pub escape: bool,
    /// Only verbatim subframes.
    pub verbatim: bool,
    /// Every frame header carries number 0 (a lie after the first frame; CRCs are right).
    pub number_lie: bool,
}

impl Default for Style {
    fn default() -> Style {
        Style {
            inherit_rate: false,
            inherit_bps: false,
            frame_rate: None,
            frame_bps: None,
            stereo: Stereo::Independent,
            variable: false,
            std_block_codes: false,
            vorbis: 0,
            application: 0,
            padding: 0,
            fixed_order: 2,
            lpc: 0,
            wasted: 0,
            partition_order: 0,
            rice2: true,
            escape: false,
            verbatim: false,
            number_lie: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Spec {
    pub rate: u32,
    pub bits: u32,
    pub channels: u32,
    pub frames: usize,
    pub block: usize,
    pub seed: u64,
    pub style: Style,
}

impl Spec {
    pub fn new(rate: u32, bits: u32, channels: u32, frames: usize) -> Spec {
        Spec { rate, bits, channels, frames, block: 4096, seed: 1, style: Style::default() }
    }
}

/// What STREAMINFO says, apart from the truth.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lies {
    /// Replaces the MD5 (`Some([0; 16])`: no MD5).
    pub md5: Option<[u8; 16]>,
    /// Replaces the total sample count (`Some(0)`: unknown).
    pub total: Option<u64>,
}

pub struct Flac {
    pub bytes: Vec<u8>,
    /// The interleaved samples the stream decodes to.
    pub samples: Vec<i32>,
    pub spec: Spec,
    /// Offsets of every frame's first byte (after the metadata), for tests that cut or damage one.
    pub frame_starts: Vec<usize>,
}

/// A deterministic test signal inside `bits`: two sines, a ramp and noise, different on every channel.
pub fn signal(spec: &Spec) -> Vec<i32> {
    let amp = ((1i64 << (spec.bits - 1)) - 1) as f64;
    let mut x = spec.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut out = Vec::with_capacity(spec.frames * spec.channels as usize);
    for i in 0..spec.frames {
        for ch in 0..spec.channels {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let noise = ((x >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * 0.02;
            let t = i as f64 / spec.rate as f64;
            let tone = 0.45 * (2.0 * std::f64::consts::PI * (440.0 + 110.0 * ch as f64) * t).sin()
                + 0.25 * (2.0 * std::f64::consts::PI * (3150.0 + 17.0 * ch as f64) * t).sin();
            let v = ((tone + noise) * amp).round() as i64;
            out.push(v.clamp(-(1i64 << (spec.bits - 1)), (1i64 << (spec.bits - 1)) - 1) as i32);
        }
    }
    out
}

pub fn audio_md5(samples: &[i32], bits: u32) -> [u8; 16] {
    let mut m = Md5::new();
    let width = if bits == 16 { 2 } else { 3 };
    for s in samples {
        m.update(&s.to_le_bytes()[..width]);
    }
    m.finish()
}

fn masked(spec: &Spec) -> Vec<i32> {
    let mut v = signal(spec);
    let w = spec.style.wasted;
    if w > 0 {
        v.iter_mut().for_each(|s| *s &= !((1i32 << w) - 1));
    }
    v
}

pub fn encode(spec: &Spec) -> Flac {
    let samples = masked(spec);
    encode_samples(spec, samples, Lies::default())
}

pub fn encode_with(spec: &Spec, lies: Lies) -> Flac {
    let samples = masked(spec);
    encode_samples(spec, samples, lies)
}

pub fn encode_samples(spec: &Spec, samples: Vec<i32>, lies: Lies) -> Flac {
    assert_eq!(samples.len(), spec.frames * spec.channels as usize);
    let md5 = lies.md5.unwrap_or_else(|| audio_md5(&samples, spec.bits));
    let total = lies.total.unwrap_or(spec.frames as u64);
    let mut out = Vec::new();
    out.extend_from_slice(b"fLaC");
    // STREAMINFO (type 0, length 34), the last block unless the style adds others.
    let extra: Vec<(u8, Vec<u8>)> = [
        (4u8, spec.style.vorbis, true),
        (2, spec.style.application, false),
        (1, spec.style.padding, false),
    ]
    .into_iter()
    .filter(|(_, n, _)| *n > 0)
    .map(|(t, n, vorbis)| {
        let mut b = vec![0xAB; n];
        if vorbis && n >= 12 {
            b[..4].copy_from_slice(&0u32.to_le_bytes()); // vendor length 0
            b[4..8].copy_from_slice(&1u32.to_le_bytes()); // one comment
            b[8..12].copy_from_slice(&((n - 12) as u32).to_le_bytes());
            b[12..].fill(b'x');
        }
        (t, b)
    })
    .collect();
    out.extend_from_slice(&[if extra.is_empty() { 0x80 } else { 0 }, 0, 0, 34]);
    let mut w = BitWriter::new();
    w.put(spec.block as u64, 16);
    w.put(spec.block as u64, 16);
    w.put(0, 24);
    w.put(0, 24);
    w.put(spec.rate as u64, 20);
    w.put(spec.channels as u64 - 1, 3);
    w.put(spec.bits as u64 - 1, 5);
    w.put(total, 36);
    let mut info = w.finish();
    info.extend_from_slice(&md5);
    out.extend_from_slice(&info);
    for (i, (t, b)) in extra.iter().enumerate() {
        let last = if i + 1 == extra.len() { 0x80 } else { 0 };
        out.extend_from_slice(&[last | t, (b.len() >> 16) as u8, (b.len() >> 8) as u8, b.len() as u8]);
        out.extend_from_slice(b);
    }

    let ch = spec.channels as usize;
    let mut frame_starts = Vec::new();
    let mut n = 0usize;
    let mut number = 0u64;
    while n < spec.frames {
        let len = spec.block.min(spec.frames - n);
        frame_starts.push(out.len());
        out.extend_from_slice(&frame(spec, number, n as u64, &samples[n * ch..(n + len) * ch], len));
        n += len;
        number += 1;
    }
    Flac { bytes: out, samples, spec: *spec, frame_starts }
}

fn rate_code(rate: u32) -> u64 {
    match rate {
        88_200 => 0b0001,
        176_400 => 0b0010,
        192_000 => 0b0011,
        44_100 => 0b1001,
        48_000 => 0b1010,
        96_000 => 0b1011,
        // 8 or 16 bit Hz in the header's tail would be needed for others: tests use the table above.
        _ => 0b1101,
    }
}

fn bps_code(bits: u32) -> u64 {
    match bits {
        8 => 0b001,
        12 => 0b010,
        16 => 0b100,
        20 => 0b101,
        24 => 0b110,
        _ => 0b000,
    }
}

fn block_code(len: usize, std: bool) -> (u64, Vec<u8>) {
    if std {
        let code = match len {
            192 => Some(1),
            576 => Some(2),
            1152 => Some(3),
            2304 => Some(4),
            4608 => Some(5),
            256 => Some(8),
            512 => Some(9),
            1024 => Some(10),
            2048 => Some(11),
            4096 => Some(12),
            8192 => Some(13),
            16384 => Some(14),
            32768 => Some(15),
            _ => None,
        };
        if let Some(c) = code {
            return (c, vec![]);
        }
        if len <= 256 {
            return (0b0110, vec![(len - 1) as u8]);
        }
    }
    (0b0111, ((len - 1) as u16).to_be_bytes().to_vec())
}

fn frame(spec: &Spec, number: u64, first_sample: u64, interleaved: &[i32], len: usize) -> Vec<u8> {
    let ch = spec.channels as usize;
    let st = &spec.style;
    let assign: u8 = if ch == 2 {
        match st.stereo {
            Stereo::Independent => 1,
            Stereo::Left => 8,
            Stereo::Right => 9,
            Stereo::Mid => 10,
        }
    } else {
        (ch - 1) as u8
    };
    let rate = st.frame_rate.unwrap_or(spec.rate);
    let bps = st.frame_bps.unwrap_or(spec.bits);
    let rcode = if st.inherit_rate { 0 } else { rate_code(rate) };
    let (bcode, btail) = block_code(len, st.std_block_codes);
    let mut head = vec![
        0xFF,
        0xF8 | st.variable as u8,
        ((bcode as u8) << 4) | rcode as u8,
        (assign << 4) | ((if st.inherit_bps { 0 } else { bps_code(bps) as u8 }) << 1),
    ];
    head.extend_from_slice(&utf8_number(if st.number_lie { 0 } else if st.variable { first_sample } else { number }));
    head.extend_from_slice(&btail);
    if rcode == 0b1101 {
        head.extend_from_slice(&(rate as u16).to_be_bytes());
    }
    let crc = crc8(&head);
    head.push(crc);
    let mut w = BitWriter::new();
    let col = |c: usize| -> Vec<i64> { (0..len).map(|i| interleaved[i * ch + c] as i64).collect() };
    if ch == 2 && st.stereo != Stereo::Independent {
        let (l, r) = (col(0), col(1));
        let side: Vec<i64> = l.iter().zip(&r).map(|(a, b)| a - b).collect();
        let b = spec.bits;
        match st.stereo {
            Stereo::Left => {
                subframe(&mut w, &l, b, st);
                subframe(&mut w, &side, b + 1, st);
            }
            Stereo::Right => {
                subframe(&mut w, &side, b + 1, st);
                subframe(&mut w, &r, b, st);
            }
            _ => {
                let mid: Vec<i64> = l.iter().zip(&r).map(|(a, b)| (a + b) >> 1).collect();
                subframe(&mut w, &mid, b, st);
                subframe(&mut w, &side, b + 1, st);
            }
        }
    } else {
        for c in 0..ch {
            subframe(&mut w, &col(c), spec.bits, st);
        }
    }
    let mut out = head;
    out.extend_from_slice(&w.finish());
    let crc = crc16(&out);
    out.extend_from_slice(&crc.to_be_bytes());
    out
}

fn subframe(w: &mut BitWriter, x: &[i64], bits: u32, st: &Style) {
    // wasted bits: every sample's low `wasted` bits are zero (the stream's samples were masked), so the side channels' are too
    let wasted = if x.iter().all(|v| v & ((1 << st.wasted) - 1) == 0) { st.wasted } else { 0 };
    let shifted: Vec<i64> = x.iter().map(|v| v >> wasted).collect();
    let (x, bits) = (&shifted[..], bits - wasted);
    let header = |w: &mut BitWriter, kind: u64| {
        w.put(0, 1);
        w.put(kind, 6);
        if wasted > 0 {
            w.put(1, 1);
            for _ in 0..wasted - 1 {
                w.put(0, 1);
            }
            w.put(1, 1);
        } else {
            w.put(0, 1);
        }
    };
    if x.iter().all(|v| *v == x[0]) && !st.verbatim {
        header(w, 0);
        w.put_signed(x[0], bits);
        return;
    }
    // (kind, order, predictor, lpc shift)
    let (kind, order, shift): (u64, usize, u32) = match st.lpc {
        1 => (32 | 1, 2, 0),
        2 => (32 | 2, 3, 2),
        _ => (8 + st.fixed_order as u64, st.fixed_order as usize, 0),
    };
    if st.verbatim || x.len() <= order + 1 {
        header(w, 1);
        for v in x {
            w.put_signed(*v, bits);
        }
        return;
    }
    let pred = |i: usize| -> i64 {
        let p = |k: usize| x[i - k];
        match (st.lpc, order) {
            (1, _) => 2 * p(1) - p(2),
            (2, _) => (5 * p(1) - 3 * p(2) + p(3)) >> 2,
            (_, 0) => 0,
            (_, 1) => p(1),
            (_, 2) => 2 * p(1) - p(2),
            (_, 3) => 3 * p(1) - 3 * p(2) + p(3),
            _ => 4 * p(1) - 6 * p(2) + 4 * p(3) - p(4),
        }
    };
    let _ = shift;
    header(w, kind);
    for v in &x[..order] {
        w.put_signed(*v, bits);
    }
    match st.lpc {
        1 => {
            w.put(3, 4); // precision 4
            w.put_signed(0, 5); // shift 0
            w.put_signed(2, 4);
            w.put_signed(-1, 4);
        }
        2 => {
            w.put(4, 4); // precision 5
            w.put_signed(2, 5); // shift 2
            w.put_signed(5, 5);
            w.put_signed(-3, 5);
            w.put_signed(1, 5);
        }
        _ => {}
    }
    let residuals: Vec<i64> = (order..x.len()).map(|i| x[i] - pred(i)).collect();
    // partitions
    let po = if st.partition_order > 0 && x.len() % (1 << st.partition_order) == 0 && x.len() >> st.partition_order >= order.max(1) { st.partition_order } else { 0 };
    w.put(if st.rice2 { 1 } else { 0 }, 2);
    w.put(po as u64, 4);
    let size = x.len() >> po;
    let pbits = if st.rice2 { 5 } else { 4 };
    let max_k = if st.rice2 { 30 } else { 14 };
    let mut at = 0;
    for p in 0..(1usize << po) {
        let count = if p == 0 { size - order } else { size };
        let part = &residuals[at..at + count];
        at += count;
        if st.escape && p % 2 == 1 {
            // escaped: plain signed numbers of the narrowest width that holds them (at least 1)
            let n = part.iter().map(|r| 65 - (if *r < 0 { !*r } else { *r } as u64).leading_zeros()).max().unwrap_or(1).max(1);
            w.put((1 << pbits) - 1, pbits);
            w.put(n as u64, 5);
            for r in part {
                w.put_signed(*r, n);
            }
            continue;
        }
        let folded: Vec<u64> = part.iter().map(|r| ((r << 1) ^ (r >> 63)) as u64).collect();
        let mean = folded.iter().sum::<u64>() / folded.len().max(1) as u64;
        let k = if mean == 0 { 0 } else { (63 - mean.leading_zeros()).min(max_k) } as u32;
        w.put(k as u64, pbits);
        for u in folded {
            for _ in 0..(u >> k) {
                w.put(0, 1);
            }
            w.put(1, 1);
            if k > 0 {
                w.put(u & ((1 << k) - 1), k);
            }
        }
    }
}

fn utf8_number(n: u64) -> Vec<u8> {
    if n < 0x80 {
        return vec![n as u8];
    }
    let len = match n {
        n if n < 0x800 => 2,
        n if n < 0x1_0000 => 3,
        n if n < 0x20_0000 => 4,
        n if n < 0x400_0000 => 5,
        n if n < 0x8000_0000 => 6,
        _ => 7,
    };
    let first: u8 = !(0xFFu8 >> len);
    let mut out = vec![0u8; len];
    for i in (1..len).rev() {
        out[i] = 0x80 | ((n >> (6 * (len - 1 - i))) & 0x3F) as u8;
    }
    out[0] = first | (n >> (6 * (len - 1))) as u8;
    out
}

pub struct BitWriter {
    bytes: Vec<u8>,
    acc: u64,
    nbits: u32,
}

impl BitWriter {
    pub fn new() -> BitWriter {
        BitWriter { bytes: Vec::new(), acc: 0, nbits: 0 }
    }
    pub fn put(&mut self, value: u64, bits: u32) {
        for i in (0..bits).rev() {
            self.acc = (self.acc << 1) | ((value >> i) & 1);
            self.nbits += 1;
            if self.nbits == 8 {
                self.bytes.push(self.acc as u8);
                self.acc = 0;
                self.nbits = 0;
            }
        }
    }
    pub fn is_aligned(&self) -> bool {
        self.nbits == 0
    }
    /// `n` whole bytes of zeros (after zero bits up to the next byte boundary).
    pub fn put_zero_bytes(&mut self, n: usize) {
        while self.nbits != 0 {
            self.put(0, 1);
        }
        self.bytes.resize(self.bytes.len() + n, 0);
    }
    pub fn put_signed(&mut self, value: i64, bits: u32) {
        self.put((value as u64) & ((1u64 << bits) - 1), bits);
    }
    pub fn finish(mut self) -> Vec<u8> {
        if self.nbits > 0 {
            let pad = 8 - self.nbits;
            self.put(0, pad);
        }
        self.bytes
    }
}

pub fn crc8(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    for b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x07 } else { crc << 1 };
        }
    }
    crc
}

pub fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for b in data {
        crc ^= (*b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x8005 } else { crc << 1 };
        }
    }
    crc
}

/// Every subframe and residual form the encoder can write (21 styles).
pub fn style_variants() -> Vec<Style> {
    let mut variants: Vec<Style> = Vec::new();
    for order in 0..=4 {
        variants.push(Style { fixed_order: order, ..Default::default() });
    }
    for lpc in [1, 2] {
        variants.push(Style { lpc, partition_order: 3, ..Default::default() });
    }
    variants.push(Style { verbatim: true, ..Default::default() });
    for wasted in [1, 3, 8] {
        variants.push(Style { wasted, ..Default::default() });
    }
    for po in [1, 3, 5] {
        for rice2 in [false, true] {
            variants.push(Style { partition_order: po, rice2, ..Default::default() });
        }
    }
    for rice2 in [false, true] {
        variants.push(Style { escape: true, partition_order: 2, rice2, ..Default::default() });
        variants.push(Style { escape: true, partition_order: 4, rice2, lpc: 2, ..Default::default() });
    }
    variants
}

/// A one-frame mono stream whose subframe bits the test writes by hand (`body` writes everything after the frame header:
/// the subframe header, warm-up, coefficients, residual). `expected` is what a decoder that accepts it must produce (its MD5
/// goes into STREAMINFO, so a decoder that wrongly accepts the frame passes every other check and the test sees it).
pub fn crafted_frame(rate: u32, bits: u32, expected: &[i32], body: impl FnOnce(&mut BitWriter)) -> Vec<u8> {
    let block = expected.len();
    let mut out = Vec::new();
    out.extend_from_slice(b"fLaC");
    out.extend_from_slice(&[0x80, 0, 0, 34]);
    let mut w = BitWriter::new();
    w.put(block as u64, 16);
    w.put(block as u64, 16);
    w.put(0, 24);
    w.put(0, 24);
    w.put(rate as u64, 20);
    w.put(0, 3);
    w.put(bits as u64 - 1, 5);
    w.put(block as u64, 36);
    out.extend_from_slice(&w.finish());
    out.extend_from_slice(&audio_md5(expected, bits));
    let mut frame = vec![0xFF, 0xF8, (0b0111 << 4) | rate_code(rate) as u8, (bps_code(bits) as u8) << 1, 0];
    frame.extend_from_slice(&((block - 1) as u16).to_be_bytes());
    let crc = crc8(&frame);
    frame.push(crc);
    let mut w = BitWriter::new();
    body(&mut w);
    frame.extend_from_slice(&w.finish());
    let crc = crc16(&frame);
    frame.extend_from_slice(&crc.to_be_bytes());
    out.extend_from_slice(&frame);
    out
}

/// Zeros, then a one: a unary number written the way FLAC reads it (a long run of whole bytes is written in one go).
pub fn put_unary(w: &mut BitWriter, zeros: u64) {
    let mut left = zeros;
    while left > 0 && !w.is_aligned() {
        w.put(0, 1);
        left -= 1;
    }
    if left >= 8 {
        w.put_zero_bytes((left / 8) as usize);
    }
    for _ in 0..left % 8 {
        w.put(0, 1);
    }
    w.put(1, 1);
}

/// One Rice-coded residual with parameter `k`, the way FLAC folds and splits it.
pub fn put_rice(w: &mut BitWriter, v: i64, k: u32) {
    let u = if v >= 0 { (v as u64) << 1 } else { ((-v as u64) << 1) - 1 };
    put_unary(w, u >> k);
    w.put(u & ((1u64 << k) - 1), k);
}

/// The body (everything after the frame header) of a mono LPC subframe of order 1: the warm-up sample `s0`, the coefficient
/// (`coef_bits` wide, shift 0) and the residuals of samples 1.., one partition, Rice2 with parameter `k`.
pub fn lpc1_body(w: &mut BitWriter, bits: u32, s0: i64, coef: i64, coef_bits: u32, residuals: &[i64], k: u32) {
    w.put(0, 1); // padding
    w.put(32, 6); // LPC, order 1
    w.put(0, 1); // no wasted bits
    w.put_signed(s0, bits);
    w.put(coef_bits as u64 - 1, 4); // precision - 1
    w.put_signed(0, 5); // shift
    w.put_signed(coef, coef_bits);
    w.put(1, 2); // Rice2
    w.put(0, 4); // one partition
    w.put(k as u64, 5);
    for &r in residuals {
        put_rice(w, r, k);
    }
}

/// A legal stream with one huge number: 16 bit, Rice parameter 0, one residual of folded value 268,468,223 (-134,234,112), which the
/// coefficient 8193 and the warm-up 16384 (8193 * 16384 = 134,234,112) cancel to sample 0. Its unary run is 32 MiB.
pub fn long_unary_stream() -> (Vec<u8>, Vec<i32>) {
    unary_stream(16384)
}

/// The same shape with the warm-up `s0` (at most 16384... any 16-bit value): the one big residual is -8193 * s0, the unary run
/// 2 * 8193 * s0 - 1 bits, and the samples are `s0` and zeros.
pub fn unary_stream(s0: i64) -> (Vec<u8>, Vec<i32>) {
    let mut expected = vec![0i32; 16];
    expected[0] = s0 as i32;
    let mut res = vec![0i64; 15];
    res[0] = -8193 * s0;
    let bytes = crafted_frame(44_100, 16, &expected, |w| lpc1_body(w, 16, s0, 8193, 15, &res, 0));
    (bytes, expected)
}
