# From DSD to PCM: notes

What we found out beyond [from-dsd.md](from-dsd.md). Frequencies are for DSD64 and double with each DSD rate.

## Why the filters look as they do

**What folds.** Keeping one bit in 16 folds everything above 88.2 kHz back down. What lies at 156 to 196 kHz lands on 0 to 20 kHz, and there DSD noise is strongest. So every conversion but `recursive` and `smooth` has its full depth from 88.2 kHz on: 120 dB for the weakest, 253 dB for the deepest that was built. What that does to the audio-band noise of a recording by a good modulator (`seven-follow`; its own noise at DSD64, 256 and 1024 is −160, −177 and −191 dBFS), in silence:

| Conversion | DSD64 | DSD256 | DSD1024 |
| --- | --- | --- | --- |
| `compact` with 110 dB: 65 kHz | +5.4 dB | +14.0 | +22.6 |
| **`compact` with 150 dB**: 62 kHz | 0.0 | 0.0 | +0.2 |
| `recursive` | +4.6 | 0.0 | 0.0 |
| `smooth` | −0.1 | +2.7 | +10.2 |
| `steep`, 120 dB | 0.0 | +0.8 | +2.5 |
| `gentle-lin`, `-min` | 0.0 | +0.2 | +1.3 |
| all others | 0.0 | 0.0 | 0.0 |

110 dB are not enough, because the noise of a one-bit stream is as strong as its music and the audio band of the best ones is 160 dB down. By the Kaiser rule 150 dB at the same length would begin to fall at 56 kHz; from 62 kHz on it takes a fifth more taps and rings 111 µs instead of 108. `steep` stays: what it adds lies at −188 dBFS. `recursive` stays too: one average more would put 15 dB between (table below), but take another 0.1 dB at 20 kHz.

**The recursive one** rolls off slowly, so it needs help: seven two-point averages, each with a zero at 176.4 kHz, keep what folds 115 dB down. The way there:

| Design | 20 kHz | −3 dB | Folding | Overshoot |
| --- | --- | --- | --- | --- |
| Bessel, 8th order, 50 kHz, bilinear | −0.4 dB | 50 kHz | −125 dB | 6.1 % |
| Bessel, 4th order, 30 kHz, bilinear | −1.2 | 30 | −90 | 1.8 |
| 4 equal poles, 8 averages | −1.4 | 30 | −127 | 0 |
| Bessel, 4th, 60 kHz, poles by exp(sT), 6 averages | −1.0 | 35 | −100 | 0.12 |
| **the same, 7 averages** | −1.1 | 33 | −115 | 0.06 |
| the same, 8 averages | −1.2 | 31 | −130 | 0.02 |

The bilinear transform bends the phase near half the rate and brings the overshoot; mapping each pole by exp(sT) does not. The response is over after 24 samples, so it runs as a finite filter.

Another recursive filter we tried (a Gaussian-windowed guard, then four Butterworth poles at 55 kHz) is flat, −0.01 dB at 20 kHz, but overshoots by 10 % and rings 65 / 81 µs. `soft-min` does the same with 24 / 84 µs and more depth, so it is not here. Its first try, 16 poles, overshot by 21 %.

**`matched`.** Eighteen Gaussian edges and two Butterworth filters were compared for noise left against ringing (−60 dB), by the simple linear noise theory for a 5th / 7th-order modulator:

| Edge | 20 kHz | Rings | Noise left |
| --- | --- | --- | --- |
| Butterworth 5, 30 kHz | −0.07 dB | 94 µs | −76 / −61 dBFS |
| Butterworth 8, 30 kHz | −0.01 | 141 | −84 / −73 |
| Gauss 20 to 64 kHz, 100 dB | 0.00 | 81 | −70 / −58 |
| Gauss 16 to 52, 100 dB | 0.00 | 100 | −82 / −74 |
| **Gauss 12 to 52, 100 dB** | −0.04 | 91 | −85 / −78 |
| Gauss 10 to 52, 100 dB | −0.10 | 91 | −87 / −79 |
| Gauss 12 to 52, 120 dB | −0.01 | 105 | −85 / −78 |

In the simulation the noise is about 7 dB lower than this theory says.

**The slopes.** The noise of an N-th order modulator rises by 6 N dB per octave, so a filter falling by as much makes it even. In real modulators it rises more slowly the higher it gets. Spread of the noise density between 30 and 80 kHz, 0 for a level floor, over the seven published modulators named below, moved to DSD64; the noise is the sum from 20 to 88 kHz of the noisiest and the quietest of them:

| Butterworth | 20 kHz | Spread, worst / mean | Noise, dBFS | Rings |
| --- | --- | --- | --- | --- |
| 5, 30 kHz (`flat-floor`) | −0.08 dB | 30 / 15 dB | −73, −84 | 92 µs |
| 6, 27 kHz | −0.12 | 19 / 10 | −84, −94 | 120 |
| **6, 29 kHz** (`even-floor`) | −0.05 | 20 / 10 | −80, −91 | 112 |
| 6, 30 kHz | −0.03 | 21 / 11 | −79, −89 | 108 |
| 7, 29 kHz | −0.02 | 16 / 12 | −86, −94 | 116 |
| 8, 30 kHz (`steep-floor`) | −0.01 | 23 / 18 | −87, −95 | 128 |

The sixth order is the most even on average and the gentlest that is even for both kinds of recording. 5th-order recordings are levelled to 5 to 9 dB, with `flat-floor` to 7 to 8; 7th-order ones to 11 to 20, with `steep-floor` to 11 to 14.

*The conversion before them* must not fall off by itself. Behind `gentle-lin`, which begins to fall at 44 kHz and is 49 dB down at 80, the same filters leave a spread of 38 to 55 dB (`flat-floor`) and 54 to 77 (`steep-floor`). `clean-lin` is flat to 80 kHz. The ringing is the same, the noise up to 7 dB more: it is the part that `gentle-lin` cuts out.

The same holds for `sacd-50k`, 30 dB per octave from 50 kHz. Behind `clean-lin` it is 8.6 dB down at 60 kHz and 20.5 at 80, as the slope asks, within 0.05 dB. `gentle-lin` would add 1.2 and 49 dB to that. The price is 4 to 8 dB more noise, −57 / −47 dBFS, and the ringing of `clean-lin`'s edge at 84 kHz, 134 µs instead of 67.

*Made at the bit rate.* At 1/8 of it, where the filter runs behind a conversion, a bilinear transform crowds the slope towards half the rate: at 80 kHz the 5th order at 50 kHz is 5.3 dB too low, the 5th at 30 kHz 7.3, the 9th 13.8. So the response is made at the bit rate and every eighth tap is kept. What folds by that is 50 dB below the response itself, and all of them are within 0.2 dB of their slope up to 80 kHz.

**The averages.** A filter with only positive weights cannot overshoot, and pays with treble: its response bends down from 0 Hz on, always. 52.5 bits with cos⁴ weights give −3 dB at 50 kHz, like the SACD's measuring filter, but only that point agrees; at 100 kHz it is far weaker.

The three presets need a conversion that has no negative weight either: the next section.

**Minimum phase.** The usual way takes a logarithm of the response, which fails where that is zero. A smooth floor 10 dB under the stop band goes in first. The magnitude then stays within 0.05 dB wherever it is above −100 dB. The depth suffers by up to 7 dB when the edge is wide.

## Positive conversion

`smooth` is the conversion of `dsd-average`, `dsd-hann-average` and `dsd-sacd-average`. Behind it no weight of the whole filter is negative, the ones in the byte table included, and the filter is symmetric: the step rises without turning back, and the phase is linear. `recursive`, the other conversion without ringing, bends the phase and overshoots by 0.06 %.

- **The table stage** is a sliding average of 8 bits, six times in a row: 43 weights. Around 352.8 kHz and its multiples, which fold onto the music, it is 146 dB down. Four averages leave 98 dB.
- **The halving to 176.4 kHz** needs zeros near 176.4 kHz. Six ordinary two-point averages put all six in one place and leave 108 dB at 156.4 kHz. Spread over the 20 kHz to either side they do better: the polynomial with the smallest peak in an interval is Chebyshev's, and its roots are δ = 20 cos(π(j + ½)/6) kHz, j = 0, 1, 2. The pair of zeros at 176.4 ± δ is the filter [1, 2c, 1] / (2 + 2c), c = cos(2πδ/352.8), at 352.8 kHz.
- **Together** what folds onto 0 to 20 kHz is 138 dB down. Spread over 22 or 24 kHz it is 133 or 129 dB. The loss at 20 kHz is 1.12 dB, with `recursive` 1.10.

At DSD64 this adds nothing to the audio-band noise. The best recordings at higher rates are quieter than what folds: +2.7 dB at DSD256, to −174 dBFS, and +10 at DSD1024, to −181. A filter without negative weights has no steep edge, so noise above 20 kHz also folds onto 20 to 88 kHz.

[`study_smooth.py`](../../host/engine/crates/dsp-from-dsd/design/study_smooth.py) prints these depths.

## Noise by output rate

20 kHz to half the output rate, dBFS, for the page's test modulators of 5th / 7th order (`cargo run --release -p dsp-from-dsd --example table -- rates`):

| Output | `dsd-sacd-50k` | `dsd-matched` |
| --- | --- | --- |
| 44.1 kHz | −127 / −145 | −127 / −145 |
| 88.2 | −77 / −77 | −92 / −95 |
| 176.4 | −57 / −47 | −92 / −95 |

## Noise of a commercial player's modulators

[`published_modulators.py`](../../host/engine/crates/dsp-from-dsd/design/published_modulators.py) fetches four public plots of the noise of HQPlayer's modulators, reads the curves back into numbers, multiplies them with our filters' responses and sums from 20 kHz to half the output rate. DSD256, dBFS:

| Modulator | `open-gentle-lin` | `sacd-50k` | `flat-floor` | `even-floor` | `steep-floor` | `matched` | `fast-lin` | `wall` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ASDM5 | −53 | −57 | −77 | −83 | −87 | −89 | −87 | −104 |
| ASDM5EC, 7th generation | −44 | −48 | −66 | −70 | −72 | −73 | −70 | −87 |
| ASDM7 | −43 | −47 | −68 | −76 | −84 | −91 | −89 | −122 |
| ASDM7EC, 7th generation | −34 | −39 | −59 | −66 | −72 | −81 | −80 | −115 |

Source of the plots: Sautium, [HQPlayer atlas](https://sautium.net/hqplayer/atlas/), dataset hqp-atlas v1, HQPlayer engine 6.2.3, published 2026-11-19, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); the pages [ASDM5](https://sautium.net/hqplayer/modulators/asdm5/), [ASDM5EC](https://sautium.net/hqplayer/modulators/asdm5ec-gen7/), [ASDM7](https://sautium.net/hqplayer/modulators/asdm7/) and
[ASDM7EC](https://sautium.net/hqplayer/modulators/asdm7ec-gen7/). The two 7th-generation rows are the mean of four variants each. Levels read from a plot are good to about 1 dB. With the plots for DSD128 and DSD512 the figures moved by up to 6 dB (`wall`), mostly by less than 1. The order of the filters is the same as with our own modulators.

The seven modulators of "The slopes" are DSD5, DSD5v2, ASDM5, ASDM5EC, DSD7, ASDM7 and ASDM7EC from the same source, plots for DSD128, moved to DSD64: half the frequency, twice the density.

## Running it

- **Why 240 bits for the table stage.** It must be flat to 88.2 kHz and stop what would fold there from 264.6 kHz on. 240 bits reach −218 dB in a 61 kB table, and their delay is exactly 14 output samples, so it can be taken off without a fraction.
- **Why not straight to 1/16.** We tried that with 608 bits and a 160 kB table; it cost 2.3 times as much per bit.
- **One filter instead of two.** Conversion and noise filter are merged. It saves a pass and changes nothing: a chain of filters is one filter.
- **Without a conversion** a filter must run at 2.8 MHz and more, on unpacked bits: 7 ns per bit against 1.3.
- **Stream ends.** The table stage's own rise before the first bit and fall after the last are cut (15 samples). That touches the first and last 41 output samples, by up to 0.016 of full scale in our test, and no other. With fades nothing of that is left.
- **Samples as input.** The `Resampler` side packs samples of exactly ±1 into bytes again. Anything else (a stream turned down, a gap of zeros, an end inside a byte) goes through the same filter by multiplication, with the same result.

## Starts and ends

A stream that stops leaves the balance of its noise open, as every cut of DSD does ([why](dsd-to-dsd-notes.md#joining-two-bit-streams)), and the filter turns that into a click below 20 kHz. A piece cut out of a running recording, less the same place of the whole one, with fades `3u² − 2u³` of several lengths, dBFS, median / worst of 24 cuts at DSD64:

| | none | 1 ms | 2 ms | **5 ms** | 10 ms |
| --- | --- | --- | --- | --- | --- |
| `dsd-matched` | −37 / −28 | −114 / −110 | −126 / −122 | −142 / −138 | −154 / −150 |
| `dsd-narrow-min`, the one that rings on for longest | −28 / −22 | −74 / −71 | −86 / −82 | −101 / −98 | −113 / −110 |
| `dsd-wall` | −35 / −27 | −85 / −84 | −94 / −92 | −107 / −105 | −118 / −117 |
| `dsd-open-clean-min` | −34 / −24 | −123 / −117 | −135 / −129 | −151 / −145 | −163 / −157 |

5 ms bring every option to −95 dBFS or below, and are the length of [all other fades](dsd-to-dsd-notes.md#fades): the fade of a steady full level then leaves −74 dB above 2 kHz. The fades work on the finished samples: before the filter they would leave the noise of the last bits as it is.

The last samples are only known as such when `flush` comes, so 5 ms are always held back. In their place 5 ms of zeros come first, and `delay()` counts them: who drops that many samples has every sample in its place. A filter that is exchanged in the middle of the music with zeros fed before and behind it, as [`Seam`](chain-changes.md) does for 20 ms, spends its fades on those zeros and nothing dips.

**DSF files** fill the last block of a channel with zeros. Read as DSD that is a full-scale click, so reading stops at the sample count in the header. Up to 7 last bits that do not fill a byte are dropped. Files cut short play to where they end; 6,000 randomly damaged headers gave errors and no crash.

The data chunk has a size too, and reading stops at whichever ends first: in a file whose sample count is too high the tags behind the music would play as noise.

**DoP** needs 32 right markers in a row to be believed and one wrong one to be left, as the standard asks. The markers must hold on all channels, so the count starts again when the number of channels changes.

## Checks

- Every filter against a sum with 32 digits from the definition: within 3·10⁻¹⁵, a million taps included.
- A stereo DSF file through `convert` against SciPy's convolution of the bits: within 2·10⁻¹⁵, but for the ends.
- Any cut into pieces, bytes or samples: identical to the last bit. No allocation while running or flushing.
- Twelve DSD rates to 13 output rates each.
- `NaN`, infinity and 1e300 in the samples: the output stays finite. An hour and a half of DSD64: no drift beyond 2·10⁻¹⁰, and silence after it is at −243 dBFS.
- The music band: a 1 kHz tone keeps its level and place; what is left beside it is the modulator's own noise.

## Open

- The engine core takes DSD64 inside FLAC and no DSD files. It hands the bits to the filter as samples, eight bytes of memory per bit; handing them over packed needs a word in the core's interface.
- A file of zero bytes only is a steady level at full scale, and comes out as that.
- DST decompression.
- Taps could differ in the last digit on another system's maths library. Nothing here depends on that.
