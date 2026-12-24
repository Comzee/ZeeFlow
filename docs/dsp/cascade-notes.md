# Recursive, plain and cascade filters: notes

The long version of [cascade.md](cascade.md): what we measured, tried and gave up, and what is open. Scripts are in [`host/engine/crates/dsp-cascade/design`](../../host/engine/crates/dsp-cascade/design); they take the published curves from [`published.csv`](../../host/engine/crates/dsp-classic-sinc/design/published.csv). `clicks.py` needs
`cargo build --release -p dsp-cascade --example cascade` first. "The atlas" is the [Sautium HQPlayer atlas](https://sautium.net/hqplayer/atlas/), dataset v1 (2026), CC BY 4.0. "Nyquist" is half the lower of the two rates.

## Recursive filters

**Which textbook filter is it?** The atlas prints for each filter where it is 0.1, 3 and 100 dB down, how deep it gets and how its ringing dies away, sixteen numbers per decade of time. [`fit_public_curves.py`](../../host/engine/crates/dsp-cascade/design/fit_public_curves.py) tries the textbook designs against all of that, with the feedback stage at every doubling up to 16x or only at the first:

| | Best fit misses the three edges by, Hz | Decay misses by, dB rms / largest |
| --- | --- | --- |
| steep: elliptic, order 15, every doubling | 1 / 26 / 19 | 4.3 / 16 |
| **order 16, every doubling** | 0.2 / 0.3 / 0.3 | 0.28 / 1.6 |
| order 17, every doubling | 11 / 17 / 24 | 5.7 / 21 |
| order 16, first doubling only | 101 / 58 / 16 | 3.2 / 11 |
| smooth: inverse Chebyshev, order 28, every doubling | 103 / 116 / 85 | 4.9 / 18 |
| **order 30, every doubling** | 0.5 / 0.6 / 1.1 | 0.17 / 1.1 |
| order 32, every doubling | 119 / 36 / 370 | 4.1 / 15 |
| order 30, first doubling only | 247 / 103 / 19 | 0.85 / 1.4 |

With order 30 the stop band of the smooth one starts exactly at Nyquist, which explains the number.

### Feedback at every doubling

`recursive-steep-throughout` and `recursive-smooth-throughout` are the two bold rows. The steep one has a pass band to 20/22.05 of Nyquist with 0.001 dB of ripple in each stage and is 120.1 dB down from 0.99384 on; the smooth one is 3 dB down at 0.928435 and 120 dB from Nyquist on. They meet every published edge within 1.2 Hz, all 48 ringing times to the printed 0.1 ms and the delay of the treble within 4 µs of 775 (steep) and 2 of 543 (smooth).
The published sum of all images of a tone at a quarter of the source rate, −119 and −117 dB at 16x, is what they give too (−119.2 and −117.0), and neither a single step nor one feedback stage does.

**The numbers.** The ripple tells two designs with nearly the same edge apart. The gains of the four stages multiply, and 0.001 dB in each gives 0.0034 dB from peak to peak at 16x, as printed. The smooth one gives the printed 0.0605 dB, which is its loss at 20 kHz. With the pass band and the ripple set, the stop edge of the steep one follows from the published −100 dB point, 21,803 Hz (here 21,802). The smooth one has its first stop-band peak at Nyquist, 120 dB down, and with that its half-power point is fixed: cosh(30·acosh(1/w)) = √(10¹² − 1), and 4·atan(w)/π = 0.92843476.

Every stage takes part in every sample, so they cost 25 and 49 ns per output sample, seven and ten times as much as one feedback stage. In exchange the whole way is causal: nothing at all comes before a sound. After four doublings the shared short filter takes over.

### The deeper ones

`recursive-steep` has order 18: two more orders buy 12 dB of depth and a twentieth of the ripple with the same ringing and with edges within 40 Hz. The cost is 0.005 dB at 20 kHz and 9 µs more delay there. `recursive-smooth` is the published order 30.

### One feedback stage

The textbook way is one feedback filter at the output rate, fed with zeros between the samples. Then every image comes out equally strong, and there are 15 or 255 of them. The sum of all images of a full-scale tone at a quarter of the source rate, in dB:

| | 2x | 16x | 256x |
| --- | --- | --- | --- |
| one step, elliptic order 18 | −140 | −112 | −97 |
| one step, inverse Chebyshev order 38 | −155 | −115 | −100 |
| one feedback stage at 2x, then sums (`recursive-steep`) | −133 | −133 | −133 |
| feedback at every doubling, order 16 / 30 | −122 / −120 | −119 / −117 | the same |

A feedback stage at every doubling repeats the phase shift and the rounding noise, and each stage's sharp edge costs as much as the first. The author of the published filters calls a cascade of them ["not so great"](https://community.roonlabs.com/t/244185/224). So one stage is the start here, and `-throughout` is there for the published behaviour.

**The sums after it.** They are the engine's shared second stage, which is linear. It passes everything below 22.05 kHz untouched and the feedback stage has removed the rest, so it changes the tone by nothing and waits 0.1 ms.
A trace does come before the first swing, 0.1 ms long and 92 dB (smooth) or 100 dB (steep) below the peak; in exchange all filters share one second stage. Between the 44.1 and 48 kHz families the same two parts work, which the public filters do not offer.

### Order of the sections

An 18th-order filter runs as nine small ones in a row. Error of the whole against 80-bit arithmetic, full-scale noise in, dBFS:

| | steep | smooth |
| --- | --- | --- |
| **sharpest resonance first** | −303.9 | −314.4 |
| sharpest last | −298.4 | −309.6 |
| all side by side (partial fractions) | −299.2 | −249.9 |
| each section as a turning vector | −302.9 | −315.2 |

Side by side looks attractive for going down, since dropped samples need no work. We built it first and gave it up: the parts of the smooth filter are up to 3088 times larger than their sum. The turning vector ("coupled form") is just as quiet and stays quiet when poles crowd near zero frequency, at 127x and more in one stage; at 2x it only costs more.

**Silence.** After the music the memories fade towards numbers so small that some processors become a hundred times slower. Each section sets **both** its memories to zero together at −600 dB. Zeroing them one by one kept a tiny oscillation alive for ever; the test for bad input found it.

### Broken samples

A feedback filter remembers. A single infinity, or a number far beyond full scale, would ring on as a loud pulse after the bad sample has passed. So the stage takes only what a recording can hold, by the same rule as the [convolver](convolver.md): magnitudes from 10⁻¹⁰⁰ to 10¹². Everything else counts as silence, NaN included. The −600 dB at which the memories are cleared serve another purpose, the end of a decay.
A stream without a single sample has no tail either: nothing comes out of it at the end.

### Poles

Of the 2x stage for a 44.1 kHz source; each has a mirror image.

| Steep: radius at kHz | Smooth: radius at kHz |
| --- | --- |
| 0.98723 at 20.28, 0.95976 at 20.15, 0.92554 at 19.86, 0.87919 at 19.35, 0.81483 at 18.51, 0.72727 at 17.14, 0.61563 at 14.87, 0.49202 at 10.97, 0.39749 at 4.31 | 0.97686 at 20.48, 0.93169 at 20.60, 0.88717 at 20.84, 0.84248 at 21.21, 0.79690 at 21.72, 0.74987 at 22.37, 0.70098 at 23.20, 0.65004 at 24.22, 0.59718 at 25.47, 0.54297 at 27.01, 0.48865 at 28.91, 0.43639 at 31.27, 0.38966 at 34.19, 0.35335 at 37.76, 0.33312 at 41.91 |

### Start and end

A stream starts as if silence came before. Music that starts at full level overshoots by a quarter and settles within −100 dB in 7.2 ms (steep) or 4.5 ms (smooth). At the end the ringing is played out.
A track cut in two and joined, with the tail of the first part added to the start of the second, equals the uncut one within −252 dBFS. Without that tail the second part starts wrong by up to −3 dBFS. So a player must not reset between tracks that belong together.

## Plain filters

### The plain filter

The three published filters share one tone curve. `fit.py`, shared with the [classic sincs](classic-sinc-notes.md#two-sets-of-numbers), finds it: a filter of **255 taps that doubles the rate**, a sinc 6 dB down at 0.95352 of Nyquist under a Dolph-Chebyshev window of 144.49 dB (20·log₁₀ 2²⁴), run again at every doubling. It meets the three edges within 1 Hz and the decay within 0.04 dB rms, 0.07 dB at most.

The code works the repeats out beforehand, so one table does the whole conversion and costs what any filter of its length costs. Between the 44.1 and 48 kHz families it goes to 16x first, or down from there.

**Other windows**, for a single filter of this length: an equal-ripple design keeps the treble to 20.35 instead of 20.04 kHz, with 0.0004 dB of ripple and longer ringing (1.46 instead of 1.16 ms above −100 dB). A prolate window is as good as Kaiser and harder to compute.
Gauss and Blackman-Harris stop at 113 and 111 dB at this length.

### Leaning phase

[`phase_study.py`](../../host/engine/crates/dsp-cascade/design/phase_study.py), at 705.6 kHz:

| Share of the minimum phase | Rings before / after above −60 dB, ms | Above −140 dB | 20 kHz comes late by | Decay after the peak misses the published one by |
| --- | --- | --- | --- | --- |
| 0 | 0.73 / 0.73 | 1.37 / 1.37 | 0 µs | 11 dB rms |
| 0.1 | 0.65 / 0.80 | 1.36 / 1.49 | 42 | 5.1 |
| **0.2** | 0.57 / 0.88 | 1.38 / 1.59 | 84 (published: 84) | 0.21 |
| 0.3 | 0.46 / 0.98 | 1.33 / 1.69 | 126 | 4.5 |
| 0.5 | 0.32 / 1.16 | 1.31 / 1.90 | 210 | 11 |
| 0.7 | 0.11 / 1.32 | 1.17 / 2.13 | 294 | 15 |

- A leaning filter does not end by itself. The one of a single doubling is kept from 15/16 of its length before the peak to 21/16 after it. In the finished table the ends below −200 dB of the peak go. That is 3849 instead of 8581 taps from 44.1 to 705.6 kHz, which fit one block of the convolver: 24 instead of 57 ms of waiting, and the images stay at −160 dB.
- The published one is printed with 147 to 152 dB of image rejection where its even sister has 160, and it is 3.4 ms long. Cut to 127 taps of the doubling before the peak and 170 after it, ours reads 145 to 152 dB and 3.5 ms. We kept the longer one.
- The published minimum-phase one is printed with 0.003 dB of ripple and its −0.1 dB point 6 Hz lower; its even sister has neither. A transform of 4096 points for the 255 taps gives exactly that: 0.0028 dB and 20.035 kHz. With 128 points per tap ours has the tone of the even one.
- To try another share: `Plain { name: "mine", share: 0.35 }`.

## Cascade

### The cascade

**The published numbers.** `fit.py` finds 255 taps for each doubling, a sinc 6 dB down at 0.94527 of Nyquist and a Kaiser window with beta 20.795: the three edges within 1.3 Hz, the decay within 0.08 dB rms, 0.3 dB at most. That is `cascade-256`. A length of N has N − 1 taps, so that the middle falls on one.

**512 or 256?** The manual gives 512 as the default, "per each 2x cascade filter". The atlas measured the edge of 256 per doubling, and quotes "FFT (256)" from the program's log. So it measured a setting of 256, or 512 counts the transform and 256 the filter. We follow the words of the manual; who wants the measured curve takes `cascade-256`.

**The cut stays where it is** at every length, so the length changes only the steepness. The other way, holding the end of the edge at Nyquist, would move the −0.1 dB point of length 64 from 16.4 down to about 10 kHz.

### Short lengths

One window for all lengths would leave short filters with strong images. Below 186 samples the window is gentler, beta = 0.112 × length, so that the first image always falls into the stop band. Four doublings, `clicks.py`:

| Length | One window: at 20 kHz, images | Gentler: at 20 kHz, images |
| --- | --- | --- |
| 32 | −4.8 dB, −13 dB | −3.5 dB, −36 dB |
| 64 | −3.6, −25 | −2.5, −73 |
| 96 | −2.7, −43 | −1.9, −107 |
| 128 | −2.0, −71 | −1.50, −138 |
| 192 | −1.0, −197 | the same filter |

The gentler one keeps more treble and has weaker images, for 0.05 to 0.1 ms more ringing. The code starts at 32.

**Long lengths.** At 1,048,576 the filter of one doubling alone delays by 6 seconds, and the block it works in comes on top.

**After four doublings** the shared short stage takes over. A cascade of the full length all the way to DSD2048 would cost one core per channel and change nothing below 700 kHz: the edge is made by the first doubling.

**The first millisecond of a stream.** Each step starts on its own, so what the first one rings before the first sample does not reach the next. Noise that begins at full level with the very first sample is wrong by up to −26 dB there and by less than −100 dB after 0.8 ms (`cascade-512`), 1.5 ms (`-1024`) or 31 ms (`-65536`). After a pause inside a stream nothing of this is left: the same second of noise comes back within −288 dB. The same holds for all filters that go from 44.1 to 48 kHz in two steps. One filter for the whole way would avoid it.

## Defects found and fixed

- The room promise for a block (`max_output`) included the tail, which is safe but large. It now says what a block needs, and a test holds it to that.
- One short stage from 2x straight to 98.3 MHz needed 5.5 million taps and was refused. Beyond 16x it now goes in two steps, which also halved the cost at DSD rates.

## Open

- Why the published smooth recursive filter reads 119.5 dB of stop band at one place and 120.6 at another; ours has 120.0 at both.
- A leaning recursive filter: part of its phase can be undone by a second filter running backwards over a file. Not built yet.
- Listening comparisons: [how to make one](../research/dsp/05-psychoacoustics-audibility/listening-test-methodology.md).
