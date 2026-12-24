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

| | Kept | Other version |
| --- | --- | --- |
| Window | Kaiser, beta 26.3 | Hann to the 8th power |
| Length | fitted to the ratio, 145 to 30,000 taps | always 48 samples of the middle rate |
| Depth | 240 dB | 280 dB |
| Used | whenever the ratio is no power of two up to 16 | above 16x only |
| 44.1 → 768 kHz, `hann-16k` | 2.1 MB of taps | 336 MB in one table |

The other window was found by a sweep: 48 samples and power 8 are the shortest and lowest that pass 280 dB; 32 samples give 231. It costs three squarings and is simple to program; it needs the wide gap that a first stage of 16x leaves.

**Two stages against one**: a 19,997 Hz tone's nearest image is at −106 dB both ways for `lobe-1k` to DSD64, and at −114 against −106 dB to 48 kHz. Images around the middle rate are 48 dB lower in two stages.

**Rates that nearly meet.** The second filter grows as the rates approach: 30 thousand taps for 44.1 to 48 kHz, 65 thousand million for 44.1 to 44.101. Above 4 million we refuse.

## Nine names, six filters

There were nine: five for powers of two and four for any ratio. Three pairs were the same table under two names. A stream needs either list only because of memory, and two stages solve that, so there are six that take every ratio.

## Open

- Whether the outermost one or two taps are stored in the published filters, and how these scale their taps. A 32-bit recording cannot show it.
- What they do at any rate but 8x and 16x.
- A long Hann (65,535 samples) would be under −100 dB 11.5 Hz past Nyquist. It is one line in `ALL`; not measured for cost.
