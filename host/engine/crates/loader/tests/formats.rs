// SPDX-License-Identifier: MIT
//! Every format the loader passes on, decoded sample for sample, MD5 checked, nothing changed on the way.
mod common;
use common::*;
use engine_loader::SUPPORTED_RATES;

pub fn roundtrip(spec: Spec) {
    let flac = flac::encode(&spec);
    let server = Server::start();
    server.ok("/t/1.flac", &flac.bytes);
    let cfg = config(&[&server.origin()]);
    let track = load(&cfg, &server.url("/t/1.flac")).unwrap_or_else(|e| panic!("{spec:?}: {e}"));
    let f = track.format();
    assert_eq!((f.rate, f.bits, f.channels), (spec.rate, spec.bits, spec.channels), "{spec:?}");
    assert_eq!(track.frames(), spec.frames as u64);
    assert_eq!(track.source_bytes(), flac.bytes.len() as u64);
    assert!((track.duration_s() - spec.frames as f64 / spec.rate as f64).abs() < 1e-9);
    let got = read_all(&track);
    assert!(got == flac.samples, "{spec:?}: decoded samples differ");
    let width = if spec.bits == 16 { 2 } else { 4 };
    assert_eq!(track.ram_bytes(), spec.frames as u64 * spec.channels as u64 * width);
}

#[test]
fn every_supported_rate_width_and_channel_count() {
    let mut n = 0;
    for rate in SUPPORTED_RATES {
        for bits in [16, 24] {
            for channels in [1, 2] {
                // 0.25 s: several frames and a short last one
                roundtrip(Spec::new(rate, bits, channels, rate as usize / 4 + 37));
                n += 1;
            }
        }
    }
    assert_eq!(n, 24);
}

#[test]
fn a_long_hires_track() {
    // 8 s of 192 kHz / 24-bit stereo: 1.5 M frames, 375 frames of FLAC
    let mut spec = Spec::new(192_000, 24, 2, 192_000 * 8);
    spec.seed = 9;
    roundtrip(spec);
}

#[test]
fn block_sizes_and_tiny_tracks() {
    for (block, frames) in [(4096, 4096), (4096, 4097), (1152, 5000), (65_535 - 1, 70_000), (16, 100), (16, 1), (16, 2), (16, 3), (16, 5), (16, 15), (16, 17)] {
        let mut spec = Spec::new(44_100, 16, 2, frames);
        spec.block = block;
        roundtrip(spec);
    }
}

#[test]
fn silence_and_full_scale() {
    for bits in [16u32, 24] {
        let spec = Spec::new(48_000, bits, 2, 9000);
        let max = (1i32 << (bits - 1)) - 1;
        let min = -(1i32 << (bits - 1));
        // digital silence (constant subframes), then a full-scale square wave between the extremes
        let mut samples = vec![0i32; 4096 * 2];
        for i in 0..(9000 - 4096) {
            let v = if (i / 5) % 2 == 0 { max } else { min };
            samples.push(v);
            samples.push(if (i / 7) % 2 == 0 { min } else { max });
        }
        let flac = flac::encode_samples(&spec, samples, Lies::default());
        let server = Server::start();
        server.ok("/t/1.flac", &flac.bytes);
        let cfg = config(&[&server.origin()]);
        let track = load(&cfg, &server.url("/t/1.flac")).unwrap();
        assert!(read_all(&track) == flac.samples, "{bits} bit");
    }
}

#[test]
fn reads_past_the_end_give_nothing_and_a_short_buffer_gives_whole_frames() {
    let spec = Spec::new(44_100, 24, 2, 100);
    let flac = flac::encode(&spec);
    let server = Server::start();
    server.ok("/t/1.flac", &flac.bytes);
    let track = load(&config(&[&server.origin()]), &server.url("/t/1.flac")).unwrap();
    let mut out = [0i32; 7];
    assert_eq!(track.read(0, &mut out), 3, "7 slots hold 3 whole stereo frames");
    assert_eq!(&out[..6], &flac.samples[..6]);
    assert_eq!(track.read(98, &mut out), 2);
    assert_eq!(&out[..4], &flac.samples[196..200]);
    assert_eq!(track.read(100, &mut out), 0);
    assert_eq!(track.read(u64::MAX, &mut out), 0);
    assert_eq!(track.read(0, &mut []), 0);
}

#[test]
fn the_request_is_a_plain_get_without_range_or_credentials() {
    let flac = flac::encode(&Spec::new(44_100, 16, 2, 500));
    let server = Server::start();
    server.ok("/t/7.flac", &flac.bytes);
    load(&config(&[&server.origin()]), &server.url("/t/7.flac")).unwrap();
    let reqs = server.requests();
    assert_eq!(reqs.len(), 1);
    let head = &reqs[0].head;
    assert!(head.starts_with("GET /t/7.flac HTTP/1.1\r\n"), "{head:?}");
    assert!(head.contains(&format!("Host: {}\r\n", server.origin().trim_start_matches("http://"))), "{head:?}");
    assert!(head.contains("Connection: close\r\n") && head.contains("Accept-Encoding: identity\r\n"), "{head:?}");
    let lower = head.to_ascii_lowercase();
    for banned in ["range:", "authorization:", "cookie:"] {
        assert!(!lower.contains(banned), "{banned} in {head:?}");
    }
}

#[test]
fn every_frame_header_form() {
    // stereo coding (independent, left/side, right/side, mid/side), fixed and variable block sizes, standard and explicit
    // block size codes, rate and width named in the frame or left to STREAMINFO
    let mut n = 0;
    for bits in [16u32, 24] {
        for stereo in [flac::Stereo::Independent, flac::Stereo::Left, flac::Stereo::Right, flac::Stereo::Mid] {
            for variable in [false, true] {
                for std_block_codes in [false, true] {
                    for inherit in [false, true] {
                        let mut spec = Spec::new(96_000, bits, 2, 10_000 + 77);
                        spec.block = if std_block_codes { 2048 } else { 1000 };
                        spec.style = flac::Style { stereo, variable, std_block_codes, inherit_rate: inherit, inherit_bps: inherit, ..Default::default() };
                        roundtrip(spec);
                        n += 1;
                    }
                }
            }
        }
    }
    assert_eq!(n, 64);
}

#[test]
fn metadata_blocks_are_skipped() {
    let mut spec = Spec::new(44_100, 16, 2, 5000);
    spec.style.vorbis = 1 << 20;
    spec.style.application = 70_000;
    spec.style.padding = 5000;
    roundtrip(spec);
}

#[test]
fn every_subframe_and_residual_form() {
    // fixed predictors 0-4, two LPC predictors (one with a shift), verbatim subframes, wasted bits, Rice and Rice2 residuals,
    // partitions of order 0-5, escaped partitions
    let mut n = 0;
    for bits in [16u32, 24] {
        for channels in [1u32, 2] {
            let variants = flac::style_variants();
            for style in variants {
                let mut spec = Spec::new(48_000, bits, channels, 3 * 1024 + 11);
                spec.block = 1024;
                spec.style = style;
                if channels == 2 {
                    spec.style.stereo = flac::Stereo::Mid;
                }
                roundtrip(spec);
                n += 1;
            }
        }
    }
    assert_eq!(n, 4 * 21);
}
