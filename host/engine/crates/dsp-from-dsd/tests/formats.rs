// SPDX-License-Identifier: MIT
//! Files, bit orders and DoP, with files built here from the specifications.

mod common;

use common::Random;
use dsp_from_dsd::dop::{DopFrame, DopReader};
use dsp_from_dsd::files::DsdFile;
use std::io::Cursor;

fn dsf(channels: &[Vec<u8>], bits_per_sample: u32) -> Vec<u8> {
    let blocks = channels[0].len().div_ceil(4096);
    let mut f = Vec::new();
    f.extend(b"DSD ");
    f.extend(28u64.to_le_bytes());
    f.extend((92 + (blocks * 4096 * channels.len()) as u64).to_le_bytes());
    f.extend(0u64.to_le_bytes());
    f.extend(b"fmt ");
    f.extend(52u64.to_le_bytes());
    for word in [1, 0, 2, channels.len() as u32, 2_822_400, bits_per_sample] { f.extend(word.to_le_bytes()) }
    f.extend((8 * channels[0].len() as u64 + 3).to_le_bytes()); // three stray bits at the end
    f.extend(4096u32.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(b"data");
    f.extend((12 + (blocks * 4096 * channels.len()) as u64).to_le_bytes());
    for b in 0..blocks {
        for c in channels {
            let mut block: Vec<u8> = c[b * 4096..].iter().take(4096).copied().collect();
            if bits_per_sample == 1 { block.iter_mut().for_each(|x| *x = x.reverse_bits()) }
            block.resize(4096, 0);
            f.extend(block);
        }
    }
    f
}

fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut c = id.to_vec();
    c.extend((body.len() as u64).to_be_bytes());
    c.extend(body);
    if body.len() % 2 == 1 { c.push(0) }
    c
}

fn dsdiff(channels: &[Vec<u8>], compression: &[u8; 4]) -> Vec<u8> {
    let mut properties = b"SND ".to_vec();
    properties.extend(chunk(b"FS  ", &5_644_800u32.to_be_bytes()));
    let mut ids = (channels.len() as u16).to_be_bytes().to_vec();
    for k in 0..channels.len() { ids.extend(format!("C{k:03}").bytes()) }
    properties.extend(chunk(b"CHNL", &ids));
    properties.extend(chunk(b"CMPR", &[compression as &[u8], &[3], b"raw"].concat()));
    let sound: Vec<u8> = (0..channels[0].len()).flat_map(|i| channels.iter().map(move |c| c[i])).collect();
    let mut body = b"DSD ".to_vec();
    body.extend(chunk(b"FVER", &[1, 5, 0, 0]));
    body.extend(chunk(b"PROP", &properties));
    body.extend(chunk(b"COMT", b"odd")); // padded to even length
    body.extend(chunk(b"DSD ", &sound));
    chunk(b"FRM8", &body)
}

fn read_all(file: Vec<u8>) -> std::io::Result<(u32, Vec<Vec<u8>>)> {
    let mut f = DsdFile::open(Cursor::new(file))?;
    let mut out = vec![Vec::new(); f.channels];
    while f.read(&mut out)? > 0 {}
    Ok((f.dsd_hz, out))
}

fn music(channels: usize, bytes: usize) -> Vec<Vec<u8>> { (0..channels).map(|c| Random(9 + c as u64).bytes(bytes)).collect() }

#[test]
fn dsf_both_bit_orders() {
    for (channels, bytes) in [(1, 4096), (2, 10_001), (6, 5)] {
        let m = music(channels, bytes);
        for bits in [1, 8] { assert_eq!(read_all(dsf(&m, bits)).unwrap(), (2_822_400, m.clone())) }
    }
}

#[test]
fn dsdiff_interleaved_bytes() {
    for (channels, bytes) in [(1, 4097), (2, 9000), (5, 1001)] {
        let m = music(channels, bytes);
        assert_eq!(read_all(dsdiff(&m, b"DSD ")).unwrap(), (5_644_800, m));
    }
}

#[test]
fn damaged_files_give_errors_not_panics() {
    assert!(read_all(dsdiff(&music(2, 100), b"DST ")).unwrap_err().to_string().contains("DST"));
    assert!(read_all(b"RIFF".to_vec()).is_err());
    let (a, b) = (dsf(&music(2, 9000), 1), dsdiff(&music(2, 9000), b"DSD "));
    let mut random = Random(77);
    for good in [&a, &b] {
        for cut in 0..200 { let _ = read_all(good[..cut].to_vec()); }
        assert!(read_all(good[..good.len() - 5000].to_vec()).is_ok(), "a file cut short plays to where it ends");
        for _ in 0..3000 {
            let mut broken = good.clone();
            for _ in 0..3 { broken[(random.next() % 180) as usize] = random.next() as u8 }
            let _ = read_all(broken);
        }
    }
}

fn dop(channels: &[Vec<u8>], markers: [u8; 2], from: usize) -> Vec<Vec<i32>> {
    (0..channels[0].len() / 2).map(|i| {
        let word = |c: &Vec<u8>| i32::from_be_bytes([markers[(i + from) % 2], c[2 * i], c[2 * i + 1], 0]);
        channels.iter().map(word).collect()
    }).collect()
}

#[test]
fn dop_is_found_followed_and_left() {
    let m = music(2, 400);
    let (mut reader, mut out) = (DopReader::default(), vec![Vec::new(); 2]);
    let states: Vec<_> = dop(&m, [0x05, 0xFA], 1).iter().map(|f| reader.push(f, &mut out)).collect();
    assert!(states[..31].iter().all(|s| *s == DopFrame::Pcm) && states[31..].iter().all(|s| *s == DopFrame::Dsd));
    assert_eq!(out, [&m[0][62..], &m[1][62..]]);
    assert_eq!(reader.push(&[0x0512_3400, 0x1112_3400], &mut out), DopFrame::Pcm, "one wrong marker ends it");
    assert_eq!(reader.push(&[0x0512_3400, 0x0512_3400], &mut out), DopFrame::Pcm, "and it must be found anew");
    // A marker that does not alternate is PCM that happens to look like it.
    assert!((0..100).all(|_| reader.push(&[0x0512_3400, 0x0512_3400], &mut out) == DopFrame::Pcm));
}

#[test]
fn dop_over_two_wires() {
    let m = music(2, 800);
    // Wires 0 and 1 carry the older and newer 16 bits of channel 0, wires 2 and 3 those of channel 1.
    let wires: Vec<Vec<u8>> = (0..4).map(|w| m[w / 2].chunks(4).flat_map(|c| c[2 * (w % 2)..][..2].to_vec()).collect()).collect();
    let (mut reader, mut out) = (DopReader::default(), vec![Vec::new(); 2]);
    let last = dop(&wires, [0x06, 0xF9], 0).iter().map(|f| reader.push(f, &mut out)).last();
    assert_eq!(last, Some(DopFrame::DsdDualWire));
    assert_eq!(out, [&m[0][124..], &m[1][124..]]);
    assert_eq!(reader.push(&[0], &mut out), DopFrame::Pcm);
    assert_eq!(reader.push(&[], &mut out), DopFrame::Pcm);
}
