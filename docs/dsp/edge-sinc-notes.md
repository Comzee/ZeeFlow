# Sinc filters that keep the band to its edge: notes

The long version of [edge-sinc.md](edge-sinc.md): how windows, lengths and edges were found, what we tried, and what is open. Published figures are those of the [Sautium atlas](https://sautium.net/hqplayer/atlas/) (dataset hqp-atlas v1, 2026-11-19, CC BY 4.0).

## Which window

We computed what the atlas's decay plots should show for each candidate and compared all bins in all four pairs of rates:

| Candidate | For | Error, dB rms | Bins outside the plot's own rounding |
| --- | --- | --- | --- |
| **lobe, half a bin under Nyquist** | the seven "average attenuation" names | 0.038 to 0.040 | 0 of 1765 |
| lobe, exactly at Nyquist | the same | 0.050 to 0.193 | 21 to 44 per name |
| **Hann, at Nyquist** | the two "high attenuation" names | 0.040 | 0 of 520 |
| Hann, half a bin under | the same | 0.054 | 21 of 260 each |
| lobe squared, the next best for those two | the same | 1.2 | 69 of 260 each |
| lobe and Hann exchanged | all nine | 2.3 to 4.2 | |

A second public source agrees: a noise plot of the longest filter, read off a graph to ±2 dB, fits the lobe within 0.9 dB rms over 53 points and misses Hann by about 53 dB.

## Length and edge

- **The span is one less than the round number.** On `lobe-1k` the largest error rises from 0.07 to 2.4 dB with a span of 1024 and to 3.3 dB with 1022. On the longer ones the difference cannot be seen.
- **The longest.** The manual says 131,070 taps per sample. With 131,071 all four published lengths fit; with 131,070 one is off by 0.06 ms. We use 131,071, the rule of the others; the difference is one tap in 131,071.
- **Half a bin of the span**, not of the tap count: then the first dip of `lobe-4k` under −100 dB is at 22,099.3 Hz (published 22,099), otherwise at 22,109.9.
- **First dip and last crossing** are far apart in the lobe filters. `lobe-1k` first touches −100 dB at 22,085 Hz, in a dip 0.01 Hz wide, and stays below from 24,466 Hz on. The first number depends on how finely one looks; the second tells from where on everything is under −100 dB.

## What a doubling of length buys

12 dB on the images of 0 to 20 kHz, half the gap between the band and −100 dB, and twice the wait. Hann at 16,000 samples has 54 dB less image than the lobe of the same length, for the same cost; what it gives up is 7 dB exactly at Nyquist.

**Original samples.** At whole ratios `hann-16k` gives them back exactly, because its response at f and at (rate − f) adds up to one. The lobe filters miss that near Nyquist only: with white noise over the whole band the error is −34 dB (`lobe-1k`) to −55 dB (`lobe-128k`); music has little energy there, and with it we have not measured the error.

## The second stage

A Kaiser window with beta 26.3 and a length fitted to the ratio, 145 to 30,000 taps, 240 dB down. It is used whenever the ratio is no power of two up to 16. With it 44.1 → 768 kHz takes 2.1 MB of taps for `hann-16k`; one table would take 336 MB.

**Two stages against one**: a 19,997 Hz tone's nearest image is at −106 dB both ways for `lobe-1k` to DSD64, and at −114 against −106 dB to 48 kHz. Images around the middle rate are 48 dB lower in two stages.

**Rates that nearly meet.** The second filter grows as the rates approach: 30 thousand taps for 44.1 to 48 kHz, 65 thousand million for 44.1 to 44.101. Above 4 million we refuse.

## Ends of a stream

The host's convolver takes out delay and trims each result to its input duration. Doing this between two filters loses part of the ringing needed to compute the first and last outputs. For the five samples 1, −0.1, 0.24, 0.34, −1 with `lobe-1k`, the largest change compared with the same samples between silences was 0.208 at 44.1 to 48 kHz and 0.190 in the other direction.

Only the overlap of the two impulses matters. Let *k* be the shorter of the two full spans in middle-rate samples, rounded up. At a greater distance either the first filter has nothing there or the second cannot reach it. For ratios a/b and c/d, one period of both grids occupies lcm(a,d) middle samples, b·d/gcd(a,d) input samples and a·c/gcd(a,d) output samples. Pad with enough whole periods of zeros to cover *k*. This preserves the phase at the first real input. Discard the corresponding output prefix, then keep exactly ⌈N·a·c/(b·d)⌉ samples. The counters are integers.

[`playback.rs`](../../host/engine/crates/dsp-edge-sinc/src/playback.rs) applies this at the start and end only. A convolver that leaves the full delay and tail already retains the overlap. A reset discards any pending padding. `tests/ends.rs` compares against a single convolver plan containing both filters, with lengths from zero to 4,097 frames and calls as short as a single sample.

## Nine names, six filters

The published list has nine names: five for powers of two and four for any ratio. Three pairs measure the same: sinc-Ls and sinc-medium, sinc-Lm and sinc-long, sinc-Lh and sinc-long-h. A separate list for powers of two only saves memory at odd ratios; two stages do that, so the six filters here take every ratio.

## Open

- Whether the outermost one or two taps are stored in the published filters, and how these scale their taps. A 32-bit recording cannot show it.
- What they do at any rate but 8x and 16x.
- A long Hann (65,535 samples) would be under −100 dB 11.5 Hz past Nyquist. It is one line in `ALL`; not measured for cost.
