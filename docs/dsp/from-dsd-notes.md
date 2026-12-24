# From DSD to PCM: notes

What we found out beyond [from-dsd.md](from-dsd.md). Frequencies are for DSD64 and double with each DSD rate.

## Why the filters look as they do

**What folds.** Keeping one bit in 16 folds everything above 88.2 kHz back down. What lies at 156 to 196 kHz lands on 0 to 20 kHz, and there DSD noise is strongest. So every conversion but `recursive` has its full depth from 88.2 kHz on: 108 dB for the weakest, 253 dB for the deepest that was built. Folded noise on the music band, for our
test modulators: −153 dBFS or lower with every conversion, far under the modulators' own −127 (5th order), −139 (7th) and −153 (8th).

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

**The slopes.** The noise of an N-th order modulator rises by 6 N dB per octave, so a filter falling by as much makes it even. With 5th-order DSD `flat-floor` leaves −128 and −129 dBFS/Hz at 40 and 60 kHz. With 7th or 8th order it still rises by 6 to 10 dB; `steep-floor` is for those.

**The averages.** A filter with only positive weights cannot overshoot, and pays with treble: its response bends down from 0 Hz on, always. 52.5 bits with cos⁴ weights give −3 dB at 50 kHz, like the SACD's measuring filter, but only that point agrees; at 100 kHz it is far weaker.

**Minimum phase.** The usual way takes a logarithm of the response, which fails where that is zero. A smooth floor 10 dB under the stop band goes in first. The magnitude then stays within 0.05 dB wherever it is above −100 dB. The depth suffers by up to 7 dB when the edge is wide.

## Noise by output rate

Behind the `gentle-lin` conversion, 20 kHz to half the output rate, dBFS, for test modulators of 5th / 7th / 8th order:

| Output | `sacd-50k` | `matched` |
| --- | --- | --- |
| 44.1 kHz | −127 / −136 / −147 | −127 / −136 / −147 |
| 88.2 | −77 / −68 / −70 | −92 / −86 / −90 |
| 176.4 | −63 / −46 / −45 | −92 / −86 / −90 |

(This 7th-order modulator, with a noise gain of 1.4, is noisier than the one on the page, with 1.5.)

## Noise of a commercial player's modulators

[`published_modulators.py`](../../host/engine/crates/dsp-from-dsd/design/published_modulators.py) fetches four public plots of the noise of HQPlayer's modulators, reads the curves back into numbers, multiplies them with our filters' responses and sums from 20 kHz to half the output rate. DSD256, dBFS:

| Modulator | `open-gentle-lin` | `sacd-50k` | `flat-floor` | `steep-floor` | `matched` | `fast-lin` | `wall` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ASDM5 | −53 | −61 | −81 | −88 | −89 | −87 | −104 |
| ASDM5EC, 7th generation | −44 | −50 | −67 | −72 | −73 | −70 | −87 |
| ASDM7 | −43 | −54 | −75 | −87 | −91 | −89 | −122 |
| ASDM7EC, 7th generation | −34 | −41 | −62 | −75 | −81 | −80 | −115 |

Source of the plots: Sautium, [HQPlayer atlas](https://sautium.net/hqplayer/atlas/), dataset hqp-atlas v1, HQPlayer engine 6.2.3, published 2026-11-19, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); the pages [ASDM5](https://sautium.net/hqplayer/modulators/asdm5/), [ASDM5EC](https://sautium.net/hqplayer/modulators/asdm5ec-gen7/), [ASDM7](https://sautium.net/hqplayer/modulators/asdm7/) and
[ASDM7EC](https://sautium.net/hqplayer/modulators/asdm7ec-gen7/). The two 7th-generation rows are the mean of four variants each. Levels read from a plot are good to about 1 dB. With the plots for DSD128 and DSD512 the figures moved by up to 6 dB (`wall`), mostly by less than 1. The order of the filters is the same as with our own modulators.

## What was left out of the other version

All measured with the same program; "rings" at −60 dB, noise for 5th / 7th order at noise gains 1.5 / 1.4:

| Its filter | Twin here | Difference |
| --- | --- | --- |
| `edge`, 77 kHz | `steep`, 81 | 4 kHz, deeper stop band (−199) |
| `brief`, 49 | `soft-lin`, 46 | noise 3 dB higher |
| `even`, `early`, 63 | `gentle-lin`, `-min`, 63 | rings 90 for 71 µs |
| `fine64`, `fine1m` | `sinc-64k`, `sinc-1m` | same edge, 50 dB deeper |
| `razor`, `razor-lite`, `wide` | `deep`, `deep-short`, `wide` | edges within 2 kHz |
| `base`, 35 kHz | between `sacd-50k` and `flat-floor` | −75 / −60 dBFS |
| `lower` | `flat-floor` | 8 dB less noise for 119 instead of 94 µs; `matched`: less noise than both at 91 µs |
| `level`, `level-plus` | `matched` | −94 / −81 and −96 / −85 for 125 and 130 µs; −0.14 dB at 20 kHz |
| `boxcar` | `average` | none |
| `tent`, 45 kHz | `hann-average`, 42 | 1 dB more noise |
| `disc`, 50 kHz | `sacd-average`, 50 | none in the table |
| `ease`, `ease-early`, 35 kHz | `fast-lin`, `-min`, 33 | 5 to 7 dB more noise |
| `gate` | `wall` | same noise, rings 1270 for 2069 µs |

`soft-gauss`, `soft-*`, `narrow-*` and `deep-floor` were rebuilt with this crate's routines from the other version's edges; stop bands are 200 dB deep or less instead of 225.

## Running it

- **Why 240 bits for the table stage.** It must be flat to 88.2 kHz and stop what would fold there from 264.6 kHz on. 240 bits reach −218 dB in a 61 kB table, and their delay is exactly 14 output samples, so it can be taken off without a fraction.
- **Why not straight to 1/16.** We tried that with 608 bits and a 160 kB table; it cost 2.3 times as much per bit.
- **One filter instead of two.** Conversion and noise filter are merged. It saves a pass and changes nothing: a chain of filters is one filter.
- **Without a conversion** a filter must run at 2.8 MHz and more, on unpacked bits: 7 ns per bit against 1.3.
- **Stream ends.** The table stage's own rise before the first bit and fall after the last are cut (15 samples). That touches the first and last 41 output samples, by up to 0.016 of full scale in our test, and no other.
- **Samples as input.** The `Resampler` side packs samples of exactly ±1 into bytes again. Anything else (a stream turned down, a gap of zeros, an end inside a byte) goes through the same filter by multiplication, with the same result.

**DSF files** fill the last block of a channel with zeros. Read as DSD that is a full-scale click, so reading stops at the sample count in the header. Up to 7 last bits that do not fill a byte are dropped. Files cut short play to where they end; 6,000 randomly damaged headers gave errors and no crash.

**DoP** needs 32 right markers in a row to be believed and one wrong one to be left, as the standard asks.

## Checks

- Every filter against a sum with 32 digits from the definition: within 3·10⁻¹⁵, a million taps included.
- A stereo DSF file through `convert` against SciPy's convolution of the bits: within 2·10⁻¹⁵, but for the ends.
- Any cut into pieces, bytes or samples: identical to the last bit. No allocation while running or flushing.
- Ten DSD rates to 13 output rates each.
- The music band: a 1 kHz tone keeps its level and place; what is left beside it is the modulator's own noise.

## Open

- The engine core takes PCM sources only. A DSD source could hand the bits as samples (works now, eight bytes of memory per bit) or packed (needs a word in the core's interface).
- DST decompression.
- Taps could differ in the last digit on another system's maths library. Nothing here depends on that.
