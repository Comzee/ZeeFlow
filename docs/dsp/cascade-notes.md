# Recursive, plain and cascade filters: notes

The long version of [cascade.md](cascade.md): what we measured, tried and gave up, and what is open. "Version A" and "version B" are our two sets ([compared](cascade.md#two-versions)). Scripts are in [`host/engine/crates/dsp-cascade/design`](../../host/engine/crates/dsp-cascade/design); `clicks.py` needs
`cargo build --release -p dsp-cascade --example cascade` first. "The atlas" is the [Sautium HQPlayer atlas](https://sautium.net/hqplayer/atlas/), dataset v1 (2026), CC BY 4.0. "Nyquist" is half the lower of the two rates.

## Recursive filters

**Which textbook filter is it?** The atlas prints for each filter where it is 0.1, 3 and 100 dB down, how deep it gets and how long it rings. `fit_public_curves.py` tries the textbook designs against that:

| | −0.1 dB, kHz | −100 dB, kHz | Rings above −60 / −100 / −140 dB, ms |
| --- | --- | --- | --- |
| published, steep | 20.111 | 21.803 | 4.2 / 8.4 / 12.6 |
| elliptic, order 15 | 20.061 | 22.238 | 3.3 / 6.5 / 9.9 |
| **order 16** | 20.111 | 21.797 | 4.1 / 8.3 / 12.6 |
| order 17 | 20.149 | 21.456 | 5.1 / 10.6 / 15.9 |
| *ours: order 18, smaller ripple* | 20.11 | 21.78 | 4.1 / 8.2 / 12.3 |
| published, smooth | 20.059 | 21.980 | 2.7 / 4.9 / 7.2 |
| inverse Chebyshev, order 28 | 20.004 | 22.195 | 2.4 / 4.3 / 6.3 |
| **order 30** (ours) | 20.059 | 21.981 | 2.7 / 4.9 / 7.1 |
| order 32 | 20.106 | 21.804 | 2.9 / 5.5 / 8.0 |

With order 30 the stop band of the smooth one starts exactly at Nyquist, which explains the number. For the steep one two more orders buy 12 dB of depth and a twentieth of the ripple with the same edge and the same ringing. The cost is 0.005 dB at 20 kHz and 16 µs more delay there.

Version B's numbers, for who wants the order 16: ripple 0.001 dB, stop band 120.25 dB, pass band to 20/22.05 of Nyquist. It stores the analogue prototype as a table instead of computing elliptic functions.

### One feedback stage

The textbook way is one feedback filter at the output rate, fed with zeros between the samples. Then every image comes out equally strong, and there are 15 or 255 of them. The sum of all images of a full-scale tone at a quarter of the source rate, in dB:

| | 2x | 16x | 256x |
| --- | --- | --- | --- |
| one step, elliptic order 18 | −140 | −112 | −97 |
| one step, inverse Chebyshev order 38 | −155 | −115 | −100 |
| one feedback stage at 2x, then sums | −133 | −133 | −133 |

Version B used a feedback stage at every doubling. That repeats the phase shift and the rounding noise, and each stage's sharp edge costs as much as the first. The author of the published filters calls a cascade of them ["not so great"](https://community.roonlabs.com/t/244185/224).

**The sums after it.** They were in minimum phase at first, to keep the filter free of anything before the click. Now they are the engine's shared second stage, which is linear. It passes everything below 22.05 kHz untouched and the feedback stage has removed the rest, so it changes the tone by nothing and waits 0.1 ms.
A trace does come before the first swing now, 0.1 ms long and 92 dB (smooth) or 100 dB (steep) below the peak; in exchange all filters share one second stage. Between the 44.1 and 48 kHz families the same two parts work, which the public filters do not offer.

### Order of the sections

An 18th-order filter runs as nine small ones in a row. Error of the whole against 80-bit arithmetic, full-scale noise in, dBFS:

| | steep | smooth |
| --- | --- | --- |
| **sharpest resonance first** | −303.9 | −314.4 |
| sharpest last | −298.4 | −309.6 |
| all side by side (partial fractions) | −299.2 | −249.9 |
| version B: each section as a turning vector | −302.9 | −315.2 |

Side by side looks attractive for going down, since dropped samples need no work. We built it first and gave it up: the parts of the smooth filter are up to 3088 times larger than their sum. The turning vector ("coupled form") is just as quiet and stays quiet when poles crowd near zero frequency, at 127x and more in one stage; at 2x it only costs more.

**Silence.** After the music the memories fade towards numbers so small that some processors become a hundred times slower. Each section sets **both** its memories to zero together at −600 dB. Zeroing them one by one kept a tiny oscillation alive for ever; the test for bad input found it.

### Poles

Of the 2x stage for a 44.1 kHz source; each has a mirror image.

| Steep: radius at kHz | Smooth: radius at kHz |
| --- | --- |
| 0.98723 at 20.28, 0.95976 at 20.15, 0.92554 at 19.86, 0.87919 at 19.35, 0.81483 at 18.51, 0.72727 at 17.14, 0.61563 at 14.87, 0.49202 at 10.97, 0.39749 at 4.31 | 0.97686 at 20.48, 0.93169 at 20.60, 0.88717 at 20.84, 0.84248 at 21.21, 0.79690 at 21.72, 0.74987 at 22.37, 0.70098 at 23.20, 0.65004 at 24.22, 0.59718 at 25.47, 0.54297 at 27.01, 0.48865 at 28.91, 0.43639 at 31.27, 0.38966 at 34.19, 0.35335 at 37.76, 0.33312 at 41.91 |

### Start and end

A stream starts as if silence came before. Music that starts at full level overshoots by a quarter and settles within −100 dB in 7.2 ms (steep) or 4.5 ms (smooth). At the end the ringing is played out.
A track cut in two and joined, with the tail of the first part added to the start of the second, equals the uncut one within −252 dBFS. Without that tail the second part starts wrong by up to −3 dBFS. So a player must not reset between tracks that belong together.

## Plain filters

**Shape.** The three published filters share one tone curve. A Kaiser-windowed sinc fits all four printed points within 3 to 5 Hz with 256, 261, 266 or 267 taps at 2x and 160 to 170 dB. So the public figures do not settle the original's length. The deepest good fit was taken.

**Other windows** at the same length: an equal-ripple design keeps the treble to 20.35 instead of 20.04 kHz, with 0.0004 dB of ripple and longer ringing (1.46 instead of 1.16 ms above −100 dB). A prolate window is as good as Kaiser and harder to compute. Dolph-Chebyshev loses 0.2 kHz of treble.
Gauss and Blackman-Harris stop at 113 and 111 dB at this length.

### Leaning phase

`phase_study.py`, for the 2x filter:

| Share of the minimum phase | Rings before / after above −60 dB, ms | 20 kHz comes late by |
| --- | --- | --- |
| 0 | 0.71 / 0.71 | 0 µs |
| 0.1 | 0.61 / 0.78 | 39 |
| **0.2** | 0.54 / 0.87 | 78 (published: 78) |
| 0.3 | 0.45 / 0.98 | 117 |
| 0.5 | 0.31 / 1.12 | 207 |
| 0.7 | 0.05 / 1.33 | 285 |

- A leaning filter is longer than the one it is made from. Cut to 1.0 and 1.2 halves of the original length its stop band ends at 148 dB, with 1.3 and 1.5 at 169 dB. The public one is printed with 147 dB where its even sister has 160; a cut a little too short would explain it.
- The logarithm needs a floor. At −160 dB it costs 11 dB of stop band; −200 and −220 give the same. Adding 2e-9 to the magnitude instead gives the same result.
- To try another share: `Plain { name: "mine", share: 0.35 }`.

## Cascade

**512 or 256?** The manual gives 512 as the default, "per each 2x cascade filter". The atlas measured an edge that is that of 256 taps per doubling, and quotes "FFT (256)" from the program's log. Either 256 was set, or 512 counts the transform and 256 the filter. We follow the words of the manual; who wants the measured curve takes `cascade-256`.

**The cut stays where it is** at every length, so the length changes only the steepness. The other way, holding the end of the edge at Nyquist, would move the −0.1 dB point of length 64 from 16.4 down to about 10 kHz.

### Short lengths

Version A used one window (200 dB) for all lengths, version B a gentler one below 189 taps, beta = 0.112 × length, so that the first image always falls into the stop band. Four doublings, `clicks.py`:

| Length | One window: at 20 kHz, images | Gentler: at 20 kHz, images |
| --- | --- | --- |
| 32 | −4.7 dB, −14 dB | −3.2 dB, −41 dB |
| 64 | −3.6, −26 | −2.4, −73 |
| 96 | −2.7, −44 | −1.8, −107 |
| 128 | −1.9, −72 | −1.45, −139 |
| 192 | −0.9, −199 | the same filter |

The gentler one keeps more treble and has weaker images, for 0.05 to 0.1 ms more ringing. The code starts at 32; version B went down to 3 taps.

**Long lengths.** At 1,048,576 the filter of one doubling alone delays by 6 seconds, and the block it works in comes on top.

**After four doublings** the shared short stage takes over. A cascade of the full length all the way to DSD2048 would cost one core per channel and change nothing below 700 kHz: the edge is made by the first doubling.

## Defects found and fixed

- The room promise for a block (`max_output`) included the tail, which is safe but large. It now says what a block needs, and a test holds it to that.
- One short stage from 2x straight to 98.3 MHz needed 5.5 million taps and was refused. Beyond 16x it now goes in two steps, which also halved the cost at DSD rates.

## Open

- What the public recursive filters do at high ratios. Their printed sum of images at 16x (−119 and −117 dB) is better than one feedback step gives and worse than ours.
- A leaning recursive filter: part of its phase can be undone by a second filter running backwards over a file. Not built yet.
- Listening comparisons: [how to make one](../research/dsp/05-psychoacoustics-audibility/listening-test-methodology.md).
