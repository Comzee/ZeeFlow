// SPDX-License-Identifier: MIT
//! The arithmetic limits of the FLAC decoder, each with a hand-crafted frame (tests/common/flac.rs `crafted_frame`: the
//! stream's MD5 is the one of the samples a WRONG decoder would produce, so a decoder that accepts the frame loads it and the
//! test sees the load succeed; nothing else in the stream is off):
//!
//! * a prediction that leaves the subframe's range is `Corrupt`, never wrapped into another valid sample (2^32 is 0 in an i32);
//! * the Rice residual -2^31 does not exist (RFC 9639 section 9.2.7.3);
//! * a legal residual may be as long as 2^32 - 1 folded: a 16-bit stream whose Rice-0 residual is 32 MiB of zero bits loads.
mod common;
use common::flac::{crafted_frame, long_unary_stream, lpc1_body};
use common::*;
use engine_loader::LoadError;

const P: &str = "/t/1.flac";

/// `bytes` served, loaded.
fn run(bytes: &[u8]) -> Result<Vec<i32>, LoadError> {
    let server = Server::start();
    server.ok(P, bytes);
    let mut cfg = config(&[&server.origin()]);
    cfg.body_timeout = std::time::Duration::from_secs(30);
    load(&cfg, &server.url(P)).map(|t| read_all(&t))
}

/// A 16-sample mono 24-bit frame: order-1 LPC with coefficient `coef` (shift 0), warm-up `s0`, residuals `r` for samples 1.. (the
/// rest zero). `wrong` is what a decoder that wraps or accepts would produce.
fn lpc24(s0: i64, coef: i64, r: &[i64], wrong: &[i32], k: u32) -> Vec<u8> {
    let mut res = r.to_vec();
    res.resize(15, 0);
    let mut expected = wrong.to_vec();
    expected.resize(16, 0);
    crafted_frame(44_100, 24, &expected, |w| lpc1_body(w, 24, s0, coef, 12, &res, k))
}

#[test]
fn an_lpc_result_of_two_to_the_32_is_corrupt_not_zero() {
    // 1024 * 2^22 = 2^32: an i32 holds it as 0, a valid sample; the stream's MD5 is the one of that wrong answer
    let wrong = lpc24(1 << 22, 1024, &[0], &[1 << 22, 0], 0);
    assert_eq!(run(&wrong), Err(LoadError::Corrupt), "UNEXPECTED SUCCESS: the wrapped sample 0 was accepted");
    // the same frame shape with a result that is in range loads: 1024 * 2^12 - 2^22 = 0
    let right = lpc24(1 << 12, 1024, &[-(1 << 22)], &[1 << 12, 0], 0);
    let mut want = vec![0i32; 16];
    want[0] = 1 << 12;
    assert_eq!(run(&right), Ok(want));
}

#[test]
fn an_lpc_result_just_outside_the_range_is_corrupt() {
    // 24 bit: 1024 * 2^13 = 2^23 is one past the largest sample
    let bad = lpc24(1 << 13, 1024, &[0], &[1 << 13, 0], 0);
    assert_eq!(run(&bad), Err(LoadError::Corrupt));
    // and -2^23 - 1
    let bad = lpc24(-(1 << 13), 1024, &[-1], &[-(1 << 13), 0], 0);
    assert_eq!(run(&bad), Err(LoadError::Corrupt));
}

#[test]
fn the_rice_residual_minus_two_to_the_31_is_corrupt() {
    // 1024 * 2^21 = 2^31, cancelled by the residual -2^31: sample 1 would be 0, in range, MD5 matching
    let bad = lpc24(1 << 21, 1024, &[i32::MIN as i64], &[1 << 21, 0], 24);
    assert_eq!(run(&bad), Err(LoadError::Corrupt), "UNEXPECTED SUCCESS: the residual -2^31 was accepted");
    // -2^31 + 1 is the smallest legal residual: sample 1 = 1, then -1024 brings sample 2 to 0
    let ok = lpc24(1 << 21, 1024, &[-(i32::MAX as i64), -1024], &[1 << 21, 1, 0], 24);
    let mut want = vec![0i32; 16];
    want[0] = 1 << 21;
    want[1] = 1;
    assert_eq!(run(&ok), Ok(want));
    // and the largest, 2^31 - 1 (from a negative prediction): sample 1 = -1, then +1024 brings sample 2 to 0
    let ok = lpc24(-(1 << 21), 1024, &[i32::MAX as i64, 1024], &[-(1 << 21), -1, 0], 24);
    let mut want = vec![0i32; 16];
    want[0] = -(1 << 21);
    want[1] = -1;
    assert_eq!(run(&ok), Ok(want));
}

#[test]
fn a_legal_residual_of_32_mib_of_unary_loads() {
    let (bytes, expected) = long_unary_stream();
    assert!(bytes.len() > 32 * 1024 * 1024 && bytes.len() < 33 * 1024 * 1024, "the stream is {} bytes", bytes.len());
    assert_eq!(run(&bytes), Ok(expected), "the legal long residual was refused or decoded to other samples");
}

#[test]
fn an_unterminated_unary_run_is_corrupt_at_the_end_of_the_frame() {
    // the same frame, but the run never ends: 1 MiB of zeros where the terminator should be, then the frame's CRC. The run is
    // bounded by what is left of the frame, not by a count, and costs no allocation.
    let expected = vec![0i32; 16];
    let bytes = crafted_frame(44_100, 16, &expected, |w| {
        w.put(0, 1);
        w.put(32, 6);
        w.put(0, 1);
        w.put_signed(0, 16);
        w.put(14, 4);
        w.put_signed(0, 5);
        w.put_signed(1, 15);
        w.put(1, 2);
        w.put(0, 4);
        w.put(0, 5);
        w.put_zero_bytes(1 << 20);
    });
    assert_eq!(run(&bytes), Err(LoadError::Corrupt));
}
