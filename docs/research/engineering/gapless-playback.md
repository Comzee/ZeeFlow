# Gapless playback through a long upsampler

## What is established

**Exact track lengths.** STREAMINFO stores the total number of inter-channel samples in 36 bits (0 = unknown); the
last block may be shorter than the minimum block size "to be able to match the length of the encoded audio without
using padding" [I-rfc9639 §4.1, §8.2]. FLAC frames are "completely independent of each other" [§10], so a FLAC
decoder has no encoder delay, priming samples or end padding to trim (unlike MP3/AAC/Opus, where pre-skip must be
removed, cf. Opus pre-skip in [I-rfc7845]). Gapless FLAC playback is therefore purely a *player* property: decode
each track to its exact sample count and present consecutive tracks to the DSP as one uninterrupted sample stream.

**Linear-phase delay.** A symmetric FIR of length N has phase and group delay "(N−1)/2 samples of plain delay at every
frequency" [I-jos-linphase]. For an L-fold polyphase interpolator designed as one prototype of N taps at the output
rate, the delay is (N−1)/2 output samples = (N−1)/(2L) input samples.

**Library practice for stream ends** (how established resamplers expose filter state):
- libsamplerate: `SRC_DATA.end_of_input` "Equal to 0 if more input data is available and 1 otherwise" [I-lsr-api].
- libsoxr: "End-of-input (i.e. no data is available nor shall be available) may be indicated by seting `in' to
  NULL"; `soxr_delay` reports "current delay in output samples"; `soxr_clear` makes it "Ready for fresh signal,
  same config" [I-soxr-h].
- r8brain-free-src: "the resampler removes the initial processing latency automatically"; overall latency via
  `CDSPResampler::getInputRequiredForOutput` [I-r8brain-readme].
All three distinguish *continuing* a stream (state kept) from *ending* it (tail flushed with implicit zeros) and
*restarting* (state cleared). That is exactly the gapless decision.

## Formulas

```
delay_out  = (N - 1) / 2                      output samples (linear phase)
delay_in   = (N - 1) / (2 L)                  input samples
integer alignment in both domains:  N = 2 L K + 1  ->  delay_out = L K, delay_in = K
flush (drain) length after the last input sample of a stream: (N - 1) / 2 output samples carry the tail
  (i.e. feed ceil((N-1)/(2L)) zero input samples, or (N-1)/L zeros to empty the whole delay line)
start of stream (zero state): discard the first (N-1)/2 outputs to time-align, or play them (latency = delay)
```

Continuous convolution across a track boundary (same input rate): with y = h * (x_A ++ x_B) the output equals the
upsampled concatenation exactly; there is no edge at the join. If instead each track is processed separately
(flush A with zeros, start B from zero state), then y_A + y_B (overlapped by the delay) equals the continuous result
by linearity, but only if the two outputs are **summed with the correct overlap**; playing them back-to-back without
overlap inserts (N−1)/2 output samples of extra signal and truncates B's pre-ringing — an audible gap/click on
continuous material (live albums, classical, DJ mixes). This is inference from linearity, not from a cited source.

## Numbers

| Output rate | L | N taps (=2LK+1) | delay (out samples) | delay (input samples) | delay (ms) | full impulse (ms) |
|---|---|---|---|---|---|---|
| 705.6 kHz | 16 | 65,537 | 32,768 | 2,048 | 46.44 | 92.88 |
| 705.6 kHz | 16 | 262,145 | 131,072 | 8,192 | 185.76 | 371.52 |
| 705.6 kHz | 16 | 1,048,577 | 524,288 | 32,768 | 743.04 | 1486.08 |
| 705.6 kHz | 16 | 4,194,305 | 2,097,152 | 131,072 | 2972.15 | 5944.31 |
| 768 kHz | 16 | 1,048,577 | 524,288 | 32,768 | 682.67 | 1365.33 |

Ramp lengths: 5 ms = 3,528 samples at 705.6 kHz, 3,840 at 768 kHz; 10 ms = 7,056 / 7,680.

## What it means for a build

- Model playback as **segments of constant input rate**. Within a segment, concatenate tracks sample-exactly and
  run one continuous convolution, one noise-shaper state, one dither sequence, one volume ramp state: gapless is then
  bit-identical to upsampling the album as one file (a good regression test: render tracks 1+2 gaplessly vs the
  concatenated file and compare hashes).
- Use **N = 2LK+1** so the linear-phase delay is an integer number of input samples; then a seek or start can be
  primed with exactly K real input samples and the first output sample is time-aligned with no zero-state ringing.
- At a true stream end (stop, or the last track before a rate change) flush (N−1)/2 output samples so the last
  transient's post-ringing is played, then ramp/mute ([rate changes](rate-changes.md)).
- At the very first start with no history (track begins at sample 0 of the file), zero state is correct: the input
  before t=0 really is unknown; with a linear-phase filter the pre-ringing of the first sample falls before the first
  output only if the delay is played; discarding the first (N−1)/2 outputs instead truncates it (inaudible if the
  track starts with near-silence; inference).
