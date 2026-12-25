# dsp-basic: a plain set to start with

One good upsampling filter in two lengths, a volume, a limiter, three ways to round and a simple DSD modulator. All from textbooks, short enough to read in an evening. The host works with
these alone; better or stranger ones can stand beside them ([how](../dsp-api/README.md#add-a-part)).

`Status: built by us, not measured`: the figures below come from the tests, by calculation. No DAC and no listening test was involved.

| Name in the config | What it does | File |
| --- | --- | --- |
| filter `kaiser` | upsamples by 2, 4, 8 or 16. Flat to 20 kHz at 44.1 kHz, silent from 22.05 kHz | [`kaiser.rs`](src/kaiser.rs) |
| filter `kaiser-long` | the same, flat to 21.6 kHz: a filter five times as long, which rings five times as long | same |
| process `limiter` | looks 1.5 ms ahead and turns peaks down smoothly, back up in about 50 ms | [`limiter.rs`](src/limiter.rs) |
| dither `round` | rounds, nothing else | [`quantise.rs`](src/quantise.rs) |
| dither `tpdf` | adds a little noise before rounding: the error becomes an even hiss instead of distortion | same |
| dither `shaped` | `tpdf` with most of the hiss moved above 20 kHz. From 176.4 kHz up | same |
| modulator `simple-2` | makes DSD, second order. Quiet from DSD256 up | [`dsd.rs`](src/dsd.rs) |

In the whole host `round` and `tpdf` are not in the player's list: [`rounding` and `triangular`](../../../../docs/dsp/dither.md) do the same in less time, and the old names in a config or a saved choice mean those.

`gain.rs` is the volume with its ramp, `convolve.rs` the filter's engine by FFT, `fft.rs` the FFT.

## Which to take

- DAC that takes 352.8 kHz or more: `kaiser`, `shaped`, and the `limiter`. **Why a limiter?** Loud modern music has peaks *between* its samples that are above full
  scale. They appear when you upsample, and would be cut off. With the volume a few dB down it has nothing to do.
- No upsampling but a volume: `tpdf`.
- Bit for bit: `filter = "none"`, `dither = "none"`, 0 dB.

The limiter works on each channel by itself. While it holds a peak on one side, the stereo image can move a little.

## Figures the tests hold

| What | Value |
| --- | --- |
| Rejection from half the source rate up | 137 dB or more, at the very edge; deeper beyond |
| Noise of `shaped` below 20 kHz against `tpdf` | at least 44 dB lower at 705.6 kHz, 20 dB at 176.4 kHz |
| Audible noise of `simple-2` at DSD256, at single frequencies | below 1/50,000 of full scale |
| Allocations while music runs | none ([`core/tests/alloc.rs`](../core/tests/alloc.rs)) |

## Test

`cargo test -p dsp-basic` in `host/engine`: response against the table, tones, levels, silence, block sizes, start and end.

## Ask your LLM

- "Read `host/engine/crates/dsp-basic/src/kaiser.rs`. Explain Kaiser's window with my numbers: what do I gain and lose with 100 dB, or with a pass band to 18 kHz?"
- "Read `host/engine/crates/dsp-basic/src/quantise.rs`. Plot the noise spectrum of `tpdf` and `shaped` at 705.6 kHz with 24 and 16 bits, and tell me which my DAC needs."
