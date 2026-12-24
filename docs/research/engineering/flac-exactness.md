# FLAC decoding exactness

## What is established

**Format and lossless guarantee.** RFC 9639 (Standards Track, December 2024) is now the FLAC specification
[I-rfc9639]; libFLAC 1.5.0 (11 Feb 2025) records "The FLAC format is now specified in RFC 9639" [I-libflac-changelog].
FLAC codes PCM with 1 to 8 channels, 1 to 1,048,575 Hz and 4 to 32 bits per sample [I-rfc9639 §1]. Lossless
behaviour rests on integer arithmetic only: "all arithmetic used in encoding and decoding sample values must be done
with integer data types to eliminate the possibility of introducing rounding errors associated with floating-point
arithmetic" [I-rfc9639 App. A]. So a conforming decoder is bit-exact by construction; differences between decoders
are bugs, overflow, or unsupported features, never rounding.

**Pipeline a decoder must get exactly right** [I-rfc9639 §4, §9]:

1. Frame header: sync, blocking strategy, block size, sample rate, channel assignment, bit depth, coded
   frame/sample number, CRC-8 (polynomial x^8+x^2+x+1, init 0, covers the header including sync) [§9.1.8].
2. Per subframe: type (constant, verbatim, fixed order 0-4, LPC order 1-32), wasted-bits flag and unary k.
3. Subframe bit depth = frame bit depth − k (wasted bits), **+1 if it is a side channel** [§9.2.3].
4. Residual: partitioned Rice with 4-bit (method 0b00) or 5-bit (0b01) parameters; escape code 0b1111 / 0b11111
   means fixed-width unencoded residual with a 5-bit width (width 0 = all zeros) [§9.2.7, §9.2.7.1].
   Zigzag ("folded") mapping; first partition holds (blocksize >> order) − predictor order samples.
5. Prediction: fixed predictors (Table 20) or LPC: sum of coefficient × past sample, then arithmetic right shift by
   a non-negative shift (negative shift forbidden since 2007, App. B.4); coefficient precision 1..15 bits (0b1111
   forbidden). Decoding is strictly sequential within a subframe [§9.2.6].
6. Undo wasted bits (shift left by k) **before** stereo decorrelation [§9.2.2].
7. Stereo decorrelation: left-side, side-right, mid-side. Mid-side decode: mid <<= 1; if side is odd, mid += 1;
   left = (mid + side) >> 1; right = (mid − side) >> 1 [§4.2].
8. Frame footer CRC-16 (x^16+x^15+x^2+1, init 0, covers the whole frame including sync) [§9.3].
9. After the stream: compare the MD5 of the decoded PCM with STREAMINFO.

**Residual limit and integer widths.** Every residual must satisfy |r| < 2^31 (32-bit two's complement minus the most
negative value); encoders must fall back to verbatim otherwise [§9.2.7.3, added during IETF work, App. B.2]. The
prediction itself is *not* bounded: "decoders must be sure to execute the addition of each residual sample to its
accompanying prediction with a signed integer data type that is wide enough" [App. A.4]. Required width for an LPC
prediction = subframe bit depth + coefficient precision + ceil(log2(order)); e.g. 24-bit side channel, order 12,
15-bit coefficients needs (24+1)+15+4 = 44 bits [App. A.3]. Most decoders hold decoded samples in 32-bit, which is
enough "for files with bit depths up to (and including) 31 bits" [App. A.2]; **a 32-bit stereo file needs a 33-bit
side channel**, so 32-bit support needs 64-bit storage on that path.

**Wasted bits.** k least-significant zero bits are signalled per subframe and may vary between frames and between
subframes (DVD-A MLP material, lossyWAV) [§9.2.2]. Decoder must pad k zeros back before decorrelation.

**Mid-stream property changes.** Each frame header carries sample rate, bit depth and channel count, so they *can*
change mid-stream; the RFC advises encoders not to do it and notes many decoders cannot handle it [App. C.8].

**Streamable subset** [§7]: frame header must carry rate and bit depth itself; block size ≤ 16384 (≤ 4608 at
≤ 48 kHz); LPC order ≤ 12 at ≤ 48 kHz; Rice partition order ≤ 8. The frame header can code sample rates only up to
655,350 Hz (tens-of-Hz code 0b1110), so **705.6 kHz and 768 kHz FLAC files are necessarily non-subset** (testbench
"uncommon" file 06 is a 768 kHz file for this reason) [I-rfc9639 §9.1.2; I-flac-test-files].

**Resource bounds / security.** A 49-byte frame (8 constant subframes, block 65535, 32-bit) decodes to > 2 MB of PCM;
decoders must not trust STREAMINFO (max block/frame size, channels, bit depth, total samples) without checking each
frame, and must bound metadata allocations [I-rfc9639 §8.2, §11].

**The MD5 rule (exact).** "The message to this algorithm consists of all the samples of all channels interleaved,
represented in signed, little-endian form ... Before computing the checksum, all samples must be byte-aligned. If the
bit depth is not a whole number of bytes, the value of each sample is sign-extended to the next whole number of
bytes." [I-rfc9639 §8.2]. A value of 0 means "not known". libFLAC implements exactly this: it calls
`FLAC__MD5Accumulate(..., (bits_per_sample+7)/8)` per decoded frame and packs each sample into 1, 2, 3 or 4 bytes
little-endian [I-libflac-md5-excerpts]. Consequences:

| Stream bit depth | MD5 bytes per sample | Packing |
|---|---|---|
| 4-8 | 1 | sign-extended to 8 bits |
| 9-16 | 2 | sign-extended to 16 bits, LE |
| 17-24 (e.g. 20, 24) | 3 | sign-extended to 24 bits, LE (3 bytes, not 4) |
| 25-32 | 4 | sign-extended to 32 bits, LE |

The MD5 covers the *native-width* sample values (right-justified), **not** a left-justified 32-bit container, and
wasted bits do not matter (they are zero bits inside the sample value).

**libFLAC's MD5 check is off by default** (`FLAC__stream_decoder_set_md5_checking`, "\default false"), is checked
in `FLAC__stream_decoder_finish`, and is silently turned off "if there is no signature in the STREAMINFO block or
when a seek is attempted" and when no STREAMINFO was seen [I-libflac-md5-excerpts]. Since 1.1.3 the `flac` tool
treats an MD5 mismatch as an error; 1.5.0's `flac` re-encode path also compares the MD5 of input and output
[I-libflac-changelog].

**32-bit PCM.** "Encoding and decoding of 32-bit PCM is now possible" in FLAC 1.4.0 (9 Sep 2022); the same release
removed all assembler/intrinsics from the *decoder* "to improve fuzzing", added a residual-fits-32-bit check on
decode, and published the decoder testbench [I-libflac-changelog]. Licence: libFLAC/libFLAC++ under Xiph's
BSD-3-style licence (COPYING.Xiph), tools and plugins GPL, docs GFDL [I-libflac-readme, I-libflac-copying].

**Other decoders.**

| Decoder | Licence | 32-bit FLAC | MD5 verify built in | Notes |
|---|---|---|---|---|
| libFLAC ≥ 1.4.0 (current 1.5.0) | BSD-3 (Xiph) | yes | yes, opt-in, off after seek | reference |
| FFmpeg `flac` decoder | LGPL-2.1-or-later | yes: commit 909cfdc205 "Implement decoding of 32 bit-per-sample PCM", 2022-10-11 (so FFmpeg ≥ 6.0, inference from the date) with a 33-bit side-channel path (`decoded_33bps`, `lpc33`, `wasted33`) | no (use the `md5`/`hash` muxer on correctly shifted output) | output is **left-justified**: `sample_shift = 32 − bps` into S32/S32P, `bits_per_raw_sample = bps` [I-ffmpeg-flacdec-excerpt, I-ffmpeg-flacdec-commits-2022] |
| dr_flac v0.13.x (single header) | public domain (Unlicense) **or** MIT-0, at the user's choice | asserts subframe bps ≤ 33 (side channel of 32-bit) | no: reads the STREAMINFO MD5 but does not check it; CRC checks unless `DR_FLAC_NO_CRC` | `read_pcm_frames_s32` left-justifies (shift by `32 − bps + wasted`); "does not support changing the sample rate nor channel count mid stream" [I-dr_flac] |
| claxon 0.4.3 (Rust, last release 2020-08-09) | Apache-2.0 | no (decodes into i32; side channel of 32-bit needs 33 bits; `debug_assert!(bps <= 32)`) | no | "fuzzed and verified against the reference decoder"; returns `Unsupported("unencoded binary is not yet implemented")` on a Rice **escape code**, and refuses negative LPC shift [I-claxon] |

**Conformance material.** The IETF CELLAR "FLAC decoder testbench" (CC0, by M. van Beurden) has three groups
[I-flac-test-files]: *subset* (64 files, revision 7: block sizes incl. 16 and 16384 and non-standard 13456,
variable block size, 8/12/20/24-bit, 32nd-order predictors, escape codes and partition order 8, 192/384 kHz,
multichannel, extreme metadata, file 64 "rice codes with escape code zero", files 61-63 "signals with rather extreme
characteristics that might trigger overflow if a decoder uses 32-bit integers to calculate the predictor where 64-bit
integers are appropriate"); *uncommon* (rate/channel/bit-depth changes mid-stream, 32-bit, 768 kHz, 15-bit, block
65535, partition order 15, streams starting at a frame header); *faulty* (lying STREAMINFO, missing or misplaced
STREAMINFO, block size 65536 or 1, bad Vorbis comment counts, wrong block lengths). The Hydrogenaudio results table
[I-ha-testbench] records "Plays/Fails" playback outcomes per player; it is **not** a bit-exactness test (it records
e.g. ffplay as "Fails" on the block-size group with the remark "File 03: playback broken in every Windows build
tried"). Bit-exactness must be proven by MD5, by us.

## Formulas

```
MD5_input = concat over n = 0..N-1, over ch = 0..C-1 of  LE_bytes(sext(x[ch][n], 8*ceil(bps/8)), ceil(bps/8))
native value from a left-justified container:  x = y >> (W - bps)   (arithmetic shift; W = 16 or 32)
LPC decode:  x[n] = r[n] + (sum_{i=1..p} c[i] * x[n-i]) >> shift        (accumulate in >= bps+1+prec+ceil(log2 p) bits)
mid/side:    m' = (m << 1) | (s & 1);  L = (m' + s) >> 1;  R = (m' - s) >> 1
Rice:        folded = (q << k) | low_k_bits;  r = (folded >> 1) ^ -(folded & 1)
```

## Numbers

Random full-scale stereo PCM (48,000 frames, seed 1) encoded with the local FFmpeg 8.0.1 FLAC encoder and decoded
with its FLAC decoder:

| bps | STREAMINFO MD5 = MD5 over native ceil(bps/8)-byte LE? | = MD5 over decoder's container output? | decoded == input |
|---|---|---|---|
| 16 | yes | yes (container is s16) | yes |
| 24 | yes | **no** (S32 left-justified, 4 bytes) | yes |
| 32 | yes | yes (container width = bps) | yes |

This confirms the RFC rule and the trap: with FFmpeg or dr_flac you must right-shift by `W − bps` and pack 24-bit
(and 17-23-bit) samples into 3 bytes before hashing.

## What it means for a build

- Decode with **libFLAC ≥ 1.4.0** (BSD-3, 32-bit capable, residual-overflow checks, fuzzed decoder) or an equivalent
  decoder held to it; keep 64-bit accumulation on the LPC and side-channel paths.
- Because a track is loaded whole into RAM, decode it **linearly from sample 0 with MD5 checking on** and refuse
  (or flag) a track whose MD5 mismatches before it is played; never seek before the check finishes (seeking disables
  libFLAC's check). A zero MD5 = "unknown": log it, do not fail.
- In an independent verifier, hash native-width values (3 bytes for 24-bit), never the engine's 32-bit or float
  buffer.
- CI: run the CC0 testbench (subset, uncommon, faulty) against the decoder and compare per-file MD5 to libFLAC's;
  faulty files must fail cleanly, not crash.
- Treat 705.6/768 kHz FLAC input as legal but non-subset; reject or handle mid-stream format changes explicitly.
