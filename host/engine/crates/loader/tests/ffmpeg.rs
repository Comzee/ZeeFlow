// SPDX-License-Identifier: MIT
//! The FLAC decoder against an independent one: ffmpeg's.
//!
//! The loader's decoder (src/decode.rs) is written here, so its tests alone would only prove that it agrees with the encoder
//! of tests/common/flac.rs, also written here. This file closes that: (1) ffmpeg ENCODES a corpus (compression levels 0-12, every
//! stereo mode, block sizes, LPC types, partition orders, 16 and 24 bit, 44.1-192 kHz, mono and stereo, tone, noise, silence,
//! wasted bits, a short last block) and the loader's decode must equal the source samples AND ffmpeg's own decode of the file;
//! (2) ffmpeg DECODES what the test encoder writes for every frame-header and subframe form (escaped partitions, LPC with a
//! shift, wasted bits, variable block sizes, side coding, ...), which proves those streams are valid FLAC to a second
//! implementation, and the loader's decode must equal ffmpeg's.
//!
//! The audio is generated here and lives in a temporary directory removed at the end: none is in git. Where `ffmpeg` is not
//! installed the tests print `SKIP` and pass, unless `ZF_REQUIRE_FFMPEG=1` makes a missing
//! ffmpeg a failure.
mod common;
use common::flac::{Spec, Stereo, Style};
use common::*;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn have_ffmpeg() -> bool {
    let ok = Command::new("ffmpeg").arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        if std::env::var("ZF_REQUIRE_FFMPEG").is_ok_and(|v| v == "1") {
            panic!("ffmpeg is required here (ZF_REQUIRE_FFMPEG=1) and is not installed");
        }
        eprintln!("SKIP: ffmpeg is not installed: the FLAC decoder was NOT compared with ffmpeg's");
    }
    ok
}

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let p = std::env::temp_dir().join(format!("loader-ffmpeg-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn ffmpeg(args: &[&str]) -> Vec<u8> {
    let out = Command::new("ffmpeg").args(["-nostdin", "-loglevel", "error", "-y", "-threads", "1"]).args(args).stdin(Stdio::null()).output().expect("run ffmpeg");
    assert!(out.status.success(), "ffmpeg {args:?} failed: {}", String::from_utf8_lossy(&out.stderr));
    out.stdout
}

/// ffmpeg's decode of `file`: interleaved samples at the file's own width.
fn ffmpeg_decode(file: &Path, bits: u32) -> Vec<i32> {
    let (codec, fmt) = if bits == 16 { ("pcm_s16le", "s16le") } else { ("pcm_s32le", "s32le") };
    let raw = ffmpeg(&["-i", file.to_str().unwrap(), "-c:a", codec, "-f", fmt, "-"]);
    if bits == 16 {
        raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as i32).collect()
    } else {
        // ffmpeg widens 24 bit to 32 by shifting up 8
        raw.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) >> 8).collect()
    }
}

fn raw_input(samples: &[i32], bits: u32) -> Vec<u8> {
    if bits == 16 {
        samples.iter().flat_map(|s| (*s as i16).to_le_bytes()).collect()
    } else {
        samples.iter().flat_map(|s| (s << 8).to_le_bytes()).collect()
    }
}

/// Four kinds of signal inside `bits`.
fn pcm(kind: usize, spec: &Spec) -> Vec<i32> {
    let n = spec.frames * spec.channels as usize;
    let max = (1i64 << (spec.bits - 1)) - 1;
    let mut x = 0x9E3779B97F4A7C15u64 ^ spec.seed;
    let mut rnd = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    match kind % 4 {
        0 => flac::signal(spec),
        // full-scale noise: nothing predicts it (verbatim and wide Rice)
        1 => (0..n).map(|_| ((rnd() >> 11) as i64 % (2 * max + 2) - max - 1) as i32).collect(),
        // silence, a constant, then the tone: constant subframes next to coded ones
        2 => {
            let tone = flac::signal(spec);
            tone.iter().enumerate().map(|(i, v)| if i < n / 3 { 0 } else if i < n / 2 { (max / 3) as i32 } else { *v }).collect()
        }
        // low bits all zero: wasted bits
        _ => flac::signal(spec).iter().map(|v| v & !0xFF).collect(),
    }
}

fn serve_all(files: &[(String, Vec<u8>)]) -> (Server, engine_loader::Config) {
    let server = Server::start();
    for (name, bytes) in files {
        server.ok(&format!("/t/{name}"), bytes);
    }
    let mut cfg = config(&[&server.origin()]);
    cfg.body_timeout = std::time::Duration::from_secs(30);
    (server, cfg)
}

#[test]
fn ffmpeg_encoded_corpus_decodes_sample_for_sample() {
    if !have_ffmpeg() {
        return;
    }
    let dir = Dir::new("enc");
    let formats = [(44_100u32, 16u32, 2u32), (48_000, 16, 1), (96_000, 24, 2), (192_000, 24, 2), (88_200, 24, 1), (176_400, 16, 2)];
    let levels = [0, 1, 2, 3, 4, 5, 6, 7, 8, 12];
    let sizes = [4096, 1152, 576, 1000, 4608, 16, 2304];
    let mut cases = Vec::new();
    let mut n = 0usize;
    for (fi, (rate, bits, channels)) in formats.iter().enumerate() {
        for (li, level) in levels.iter().enumerate() {
            let k = fi * levels.len() + li;
            // a short last block always: the frame count is not a multiple of the block size
            let size = sizes[k % sizes.len()];
            let mut spec = Spec::new(*rate, *bits, *channels, size * 3 + 37 + k);
            spec.seed = k as u64 + 1;
            let ch_mode = ["-1", "0", "1", "2", "3"][k % 5];
            let lpc_type = ["-1", "0", "1", "2", "3"][(k / 2) % 5];
            let order_method = ["-1", "0", "1", "2", "3", "4", "5"][k % 7];
            let part = ["-1", "2", "3", "8", "5"][(k / 3) % 5]; // (not 0: ffmpeg 8.0 segfaults at level 0 with max_partition_order 0)
            cases.push((spec, pcm(k, &spec), level.to_string(), size.to_string(), ch_mode, lpc_type, order_method, part));
            n += 1;
        }
    }
    // every stereo mode at two levels, both widths
    for bits in [16u32, 24] {
        for (mi, mode) in ["0", "1", "2", "3"].iter().enumerate() {
            for level in ["5", "8"] {
                let spec = Spec::new(48_000, bits, 2, 4096 * 2 + 5 + mi);
                cases.push((spec, pcm(0, &spec), level.to_string(), "4096".to_string(), mode, "-1", "-1", "-1"));
                n += 1;
            }
        }
    }
    let mut files = Vec::new();
    let mut want = Vec::new();
    for (i, (spec, samples, level, size, ch_mode, lpc_type, order_method, part)) in cases.iter().enumerate() {
        let raw = dir.0.join(format!("{i}.raw"));
        let out = dir.0.join(format!("{i}.flac"));
        std::fs::write(&raw, raw_input(samples, spec.bits)).unwrap();
        let fmt = if spec.bits == 16 { "s16le" } else { "s32le" };
        let (ar, ac) = (spec.rate.to_string(), spec.channels.to_string());
        ffmpeg(&[
            "-f", fmt, "-ar", &ar, "-ac", &ac, "-i", raw.to_str().unwrap(), "-c:a", "flac", "-compression_level", level, "-frame_size", size, "-ch_mode", ch_mode,
            "-lpc_type", lpc_type, "-prediction_order_method", order_method, "-max_partition_order", part, out.to_str().unwrap(),
        ]);
        let bytes = std::fs::read(&out).unwrap();
        let oracle = ffmpeg_decode(&out, spec.bits);
        assert!(&oracle == samples, "case {i} {spec:?} level {level}: ffmpeg's own decode is not the source (the oracle is broken)");
        files.push((format!("{i}.flac"), bytes));
        want.push((i, *spec, samples.clone(), format!("level {level} size {size} ch_mode {ch_mode} lpc_type {lpc_type} order_method {order_method} max_partition {part}")));
    }
    let (server, cfg) = serve_all(&files);
    for (i, spec, samples, what) in &want {
        let track = load(&cfg, &server.url(&format!("/t/{i}.flac"))).unwrap_or_else(|e| panic!("case {i} {spec:?} {what}: {e}"));
        let f = track.format();
        assert_eq!((f.rate, f.bits, f.channels), (spec.rate, spec.bits, spec.channels), "case {i}");
        assert!(&read_all(&track) == samples, "case {i} {spec:?} {what}: the loader's samples differ from ffmpeg's decode");
    }
    assert!(n >= 60, "the corpus is {n} files");
    eprintln!("ffmpeg corpus: {n} files encoded by ffmpeg, decoded sample for sample by the loader and by ffmpeg");
}

#[test]
fn ffmpeg_decodes_what_the_test_encoder_writes_and_the_loader_agrees() {
    if !have_ffmpeg() {
        return;
    }
    let dir = Dir::new("dec");
    let mut specs: Vec<Spec> = Vec::new();
    for bits in [16u32, 24] {
        for channels in [1u32, 2] {
            for style in flac::style_variants() {
                let mut spec = Spec::new(48_000, bits, channels, 3 * 1024 + 11);
                spec.block = 1024;
                spec.style = style;
                if channels == 2 {
                    spec.style.stereo = Stereo::Mid;
                }
                specs.push(spec);
            }
        }
    }
    // frame-header forms
    for bits in [16u32, 24] {
        for stereo in [Stereo::Independent, Stereo::Left, Stereo::Right, Stereo::Mid] {
            for variable in [false, true] {
                for std_block_codes in [false, true] {
                    for inherit in [false, true] {
                        let mut spec = Spec::new(96_000, bits, 2, 10_000 + 77);
                        spec.block = if std_block_codes { 2048 } else { 1000 };
                        spec.style = Style { stereo, variable, std_block_codes, inherit_rate: inherit, inherit_bps: inherit, ..Default::default() };
                        specs.push(spec);
                    }
                }
            }
        }
    }
    // metadata the decoder skips
    let mut spec = Spec::new(44_100, 16, 2, 5000);
    spec.style.vorbis = 70_000;
    spec.style.application = 4000;
    spec.style.padding = 300;
    specs.push(spec);
    let mut files = Vec::new();
    let mut flacs = Vec::new();
    for (i, spec) in specs.iter().enumerate() {
        let f = flac::encode(spec);
        let path = dir.0.join(format!("{i}.flac"));
        std::fs::write(&path, &f.bytes).unwrap();
        let oracle = ffmpeg_decode(&path, spec.bits);
        assert!(oracle == f.samples, "ffmpeg does not decode the test encoder's stream {i} {spec:?} to its source: the stream is not valid FLAC to ffmpeg");
        files.push((format!("{i}.flac"), f.bytes.clone()));
        flacs.push(f);
    }
    let (server, cfg) = serve_all(&files);
    for (i, f) in flacs.iter().enumerate() {
        let track = load(&cfg, &server.url(&format!("/t/{i}.flac"))).unwrap_or_else(|e| panic!("stream {i} {:?}: {e}", f.spec));
        assert!(read_all(&track) == f.samples, "stream {i} {:?}: the loader's samples differ from ffmpeg's", f.spec);
    }
    eprintln!("ffmpeg cross-check: {} streams of the test encoder decoded by ffmpeg and by the loader, identical", specs.len());
}

#[test]
fn ffmpeg_oracle_can_fail() {
    // a comparison that cannot fail proves nothing: one flipped sample in the loader's output is seen
    if !have_ffmpeg() {
        return;
    }
    let dir = Dir::new("neg");
    let spec = Spec::new(44_100, 16, 2, 3000);
    let f = flac::encode(&spec);
    let path = dir.0.join("a.flac");
    std::fs::write(&path, &f.bytes).unwrap();
    let mut oracle = ffmpeg_decode(&path, 16);
    assert!(oracle == f.samples);
    oracle[1234] ^= 1;
    assert!(oracle != f.samples, "a flipped sample compared equal");
    // and ffmpeg itself refuses a flipped byte in a frame (so a corrupt stream is not "decoded" by the oracle either)
    let mut bad = f.bytes.clone();
    let at = f.frame_starts[0] + 30;
    bad[at] ^= 0x40;
    std::fs::write(dir.0.join("b.flac"), &bad).unwrap();
    let out = Command::new("ffmpeg").args(["-nostdin", "-loglevel", "error", "-i", dir.0.join("b.flac").to_str().unwrap(), "-f", "s16le", "-"]).output().unwrap();
    let damaged: Vec<i32> = out.stdout.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as i32).collect();
    assert!(damaged != f.samples, "ffmpeg decoded a damaged frame to the original samples");
}

/// One EBML element: the id, the size in as many bytes as it needs, the payload.
fn ebml(id: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut w = 1usize;
    while payload.len() as u64 >= (1u64 << (7 * w)) - 1 {
        w += 1;
    }
    let mut out = id.to_vec();
    out.extend_from_slice(&((payload.len() as u64) | (1u64 << (7 * w))).to_be_bytes()[8 - w..]);
    out.extend_from_slice(payload);
    out
}

/// `flac` (a one-frame mono 44.1 kHz 16 bit stream of `common::flac`) with its frame as the one packet of a Matroska file.
/// ffmpeg's FLAC parser (the raw .flac demuxer's) finds no frame in a file whose frame is longer than about 256 KiB and says
/// nothing; its decoder has no such limit, and Matroska hands the decoder the packet whole.
fn matroska_one_packet(flac: &[u8]) -> Vec<u8> {
    let mut streaminfo = flac[4..4 + 4 + 34].to_vec();
    streaminfo[0] = 0x80; // the last metadata block
    let frame = &flac[4 + 4 + 34..];
    let mut private = b"fLaC".to_vec();
    private.extend_from_slice(&streaminfo);
    let mut audio = ebml(&[0xB5], &44_100f64.to_be_bytes());
    audio.extend(ebml(&[0x9F], &[1]));
    audio.extend(ebml(&[0x62, 0x64], &[16]));
    let mut entry = ebml(&[0xD7], &[1]);
    entry.extend(ebml(&[0x73, 0xC5], &[1]));
    entry.extend(ebml(&[0x83], &[2]));
    entry.extend(ebml(&[0x86], b"A_FLAC"));
    entry.extend(ebml(&[0x63, 0xA2], &private));
    entry.extend(ebml(&[0xE1], &audio));
    let tracks = ebml(&[0x16, 0x54, 0xAE, 0x6B], &ebml(&[0xAE], &entry));
    let mut block = vec![0x81, 0, 0, 0x80];
    block.extend_from_slice(frame);
    let mut cluster = ebml(&[0xE7], &[0]);
    cluster.extend(ebml(&[0xA3], &block));
    let mut out = ebml(&[0x1A, 0x45, 0xDF, 0xA3], &ebml(&[0x42, 0x82], b"matroska"));
    out.extend_from_slice(&[0x18, 0x53, 0x80, 0x67, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]); // Segment, size unknown
    out.extend(tracks);
    out.extend(ebml(&[0x1F, 0x43, 0xB6, 0x75], &cluster));
    out
}

#[test]
fn ffmpeg_decodes_the_long_unary_residual_and_the_loader_agrees() {
    // 16 bit, Rice parameter 0, one residual whose folded value is 268,468,223 (a 32 MiB unary run): a legal FLAC stream
    // (ffmpeg's decoder decodes it), which a fixed cutoff of 2^28 zero bits refused (limits.rs has the self-contained form)
    if !have_ffmpeg() {
        return;
    }
    let dir = Dir::new("unary");
    let (bytes, expected) = flac::long_unary_stream();
    // the oracle's own ability to see: a smaller run (8 KiB) of the same shape decodes through the plain .flac path too
    let (small, small_expected) = flac::unary_stream(16);
    let small_path = dir.0.join("s.flac");
    std::fs::write(&small_path, &small).unwrap();
    assert!(ffmpeg_decode(&small_path, 16) == small_expected, "ffmpeg does not decode the short-unary control stream");
    let path = dir.0.join("u.mkv");
    std::fs::write(&path, matroska_one_packet(&bytes)).unwrap();
    let oracle = ffmpeg_decode(&path, 16);
    assert!(oracle == expected, "ffmpeg decodes the long-unary stream to {} samples starting {:?}, not to the samples it was written for", oracle.len(), &oracle[..oracle.len().min(4)]);
    let (server, cfg) = serve_all(&[("u.flac".to_string(), bytes)]);
    let track = load(&cfg, &server.url("/t/u.flac")).unwrap_or_else(|e| panic!("the loader refused the long-unary stream ffmpeg decodes: {e}"));
    assert!(read_all(&track) == oracle, "the loader's samples differ from ffmpeg's on the long-unary stream");
    eprintln!("ffmpeg long unary: a 32 MiB residual decoded by ffmpeg and by the loader, identical");
}
