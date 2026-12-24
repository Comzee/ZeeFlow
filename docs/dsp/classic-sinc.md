# Classic sinc filters in three phases

`Status: built and measured by us` (the filters; digital measurements). Code: [`host/engine/crates/dsp-classic-sinc`](../../host/engine/crates/dsp-classic-sinc/src/lib.rs), phase conversion in [`dsp-fir-tools`](../../host/engine/crates/dsp-fir-tools/src/phase.rs).

These filters are 1 to 13 ms long and take 0.13 to 0.32 % of a core at 705.6 kHz. There are seven responses. Each is a sinc (the textbook filter) faded out by a Kaiser window, and is made of three numbers.
Six of them also come in minimum phase, which moves all ringing behind the sound, and one in a phase between the two. Each response has a second length, `-trim-` or `-long-`. Details and what we tried: [classic-sinc-notes.md](classic-sinc-notes.md).

**Start within this family: `deep-linear`**, −0.04 dB at 20 kHz and −146 dB at 22.05 kHz from a CD, with 1.8 ms of ringing on each side; it is also [the start of the whole list](../sound-settings.md). `closed-linear` is within 0.1 dB to 19.8 kHz and −200 dB at 22.05 kHz from a CD, with 1.6 ms of ringing, −0.46 dB at 20 kHz. Each takes 0.2 % of a core. For hi-res `gentle-linear` rings a third as long; from 96 kHz it falls from 36 kHz. [Long](long-sinc.md) and [edge sincs](edge-sinc.md) are steeper.

## The choices

From 44.1 kHz to 705.6 kHz. The recording's own band ends at 22.05 kHz (Nyquist); what a filter leaves above that is an image, a mirrored copy above the audible band that the converter has to handle.

| Name | −0.1 / −3 dB at, kHz | Under −100 dB from, kHz | At Nyquist | Stopband | What sets it apart |
| --- | --- | --- | --- | --- | --- |
| `balanced-` | 19.8 / 20.7 | 23.2 | −30 dB | −216 dB | 0.9 ms of ringing above −100 dB; lets −30 dB through at Nyquist |
| `quick-` | 18.5 / 20.0 | 24.1 | −27 dB | −212 dB | 0.6 ms of ringing with a stopband below −200 dB; treble falls from 18.5 kHz |
| `closed-` | 19.8 / 20.3 | 21.7 | −200 dB | −200 dB | closed at Nyquist; rings nearly twice as long as `balanced-` |
| `crisp-` | 20.1 / 20.8 | 22.4 | −48 dB | −123 dB | a steeper fall for the length of `balanced-`, paid with a shallower stopband |
| `steep-` | 21.5 / 21.7 | 22.3 | −34 dB | −255 dB | the latest fall here; five times the length and four times the ringing of `balanced-` |
| `deep-` | 20.1 / 20.6 | 21.9 | −146 dB | −254 dB | −146 dB at Nyquist, −254 dB beyond; 1.8 ms of ringing |
| `gentle-` | 16.7 / 18.4 | 22.5 | −66 dB | −115 dB | 0.5 ms of ringing, the shortest here; from a CD −3 dB at 18.4 kHz, from 96 kHz at 40 kHz |

| Name | Delay, ms | Ringing before the main lobe above −60 / −100 / −140 dB, ms | The same, after |
| --- | --- | --- | --- |
| `balanced-linear` | 1.36 | 0.6 / 0.9 / 1.1 | the same |
| `balanced-minimum` | 0.18 | none | 1.4 / 1.8 / 2.1 |
| `quick-linear` | 0.82 | 0.4 / 0.6 / 0.7 | the same |
| `quick-minimum` | 0.17 | none | 0.8 / 1.0 / 1.2 |
| `closed-linear` | 2.30 | 1.0 / 1.6 / 2.0 | the same |
| `closed-intermediate` | 4.38 | 0.6 / 1.3 / 1.8 | 1.3 / 2.0 / 2.4 |
| `closed-minimum` | 0.18 | none | 2.3 / 3.1 / 3.6 |
| `crisp-linear` | 1.36 | 0.8 / 1.2 / 1.3 | the same |
| `steep-linear` | 6.62 | 2.0 / 3.8 / 5.0 | the same |
| `steep-minimum` | 0.19 | none | 5.8 / 8.0 / 9.5 |
| `deep-linear` | 2.90 | 1.1 / 1.8 / 2.3 | the same |
| `deep-minimum` | 0.19 | none | 2.7 / 3.6 / 4.2 |
| `gentle-linear` | 0.52 | 0.3 / 0.5 / 0.5 | the same |
| `gentle-minimum` | 0.14 | none (0.03 above −140 dB) | 0.6 / 0.8 / 0.9 |

`cargo test -p dsp-classic-sinc -- --nocapture` prints these, and those from 96 kHz. There every frequency is 2.18 times higher and every time that much shorter: the lowest −0.1 dB point is at 36 kHz.

### The second lengths

Each response comes in two sets of numbers, with the −0.1 and −3 dB points within 40 Hz, the −100 dB point within 90 Hz and the ringing within 0.08 ms. They differ in how deep they go. The stopband here is that of the linear phase; the other phases, and the first table, are up to 7 dB less deep:

| Name | Length, samples | Stopband | What else changes |
| --- | --- | --- | --- |
| `crisp-linear` / `crisp-long-linear` | 120 / 130 | −123 / −141 dB | 1.21 instead of 1.18 ms of ringing |
| `gentle-` / `gentle-long-` | 46 / 52 | −116 / −137 dB | 0.02 ms more ringing |
| `balanced-` / `balanced-trim-` | 120 / 116 | −216 / −201 dB | edges and ringing as above |
| `quick-` / `quick-trim-` | 72 / 70 | −212 / −201 dB | edges and ringing as above |
| `closed-` / `closed-long-` | 203 / 212 | −201 / −216 dB | edges and ringing as above |
| `steep-` / `steep-trim-` | 584 / 570 | −261 / −246 dB | edges and ringing as above |
| `deep-` / `deep-trim-` | 256 / 252 | −257 / −247 dB, at Nyquist −146 / −150 | edges and ringing as above |

For scale: the data sheet of a [PCM1792A converter](../research/dsp/08-dac-architecture/chip-dac-signal-chains.md) states 127 dB of dynamic range, 132 in mono. The first two pairs differ around that level, the others below −146 dB. The cost of each pair is the same.

### Which phase

- **Linear**: every frequency is delayed alike. Ringing lies evenly before and after a click.
- **Minimum**: the same loudness at every frequency, nothing before the click, more after it. The treble arrives a little later than the rest: at 10 kHz by 18 to 36 µs, at 20 kHz by 0.3 to 0.8 ms. The delay is 0.14 to 0.19 ms.
  **Headroom:** a jump overshoots by 26 to 27 % instead of 12 to 14 %, and loud, clipped music comes out 4.7 to 6 dB higher instead of 2.6 to 3.8 dB.
- **Intermediate**: three quarters linear, one quarter minimum. What rings before the click is 18 dB weaker in energy than in linear phase (−32 instead of −13.5 dB of the whole), and the treble is late by a quarter of the above. Loud music comes out 4.3 dB higher.

The ringing is at the frequency of the cut, 20 kHz and higher. A steeper cut always rings longer; no window or phase changes that.

### Which response

- **Closed at Nyquist** (`closed-`, `deep-`, in practice `gentle-`): these also remove the ringing which the recording's own filter left at 22.05 kHz, and put their own, shorter one in its place. The others let part of it through.
- **For the converter**, a lower image leaves less ultrasonic signal to intermodulate in its analogue stage. At 24 bits the smallest step is −144 dB.
- **Files made from lossy or folded sources** often carry noise in the top octave. `gentle-` at 88.2 kHz or more fades it out gradually.
- **Down**, the cut follows the lower rate, and what lies above it is removed as in the table. `closed-` and `deep-` let the least fold.
- **Equal rates**: the samples pass through untouched.

### What they cost

One channel; share of one core, and what one channel holds and waits for. Channels are independent, so each can have its own core.

| | 176.4 kHz | 705.6 kHz | 768 kHz from 44.1 | DSD256 |
| --- | --- | --- | --- | --- |
| all 28 filters | 0.04 to 0.06 % | 0.13 to 0.32 % | 0.4 to 0.7 % | 1 to 1.7 % |

- **Length and cost**: `steep-linear`, five times as long as `balanced-linear`, takes 4.5 instead of 2.7 ns per output sample. A channel holds at most 3 MB.
- **To start**: linear phase under 3 ms, the others 10 to 70 ms, `steep-minimum` 0.3 to 0.5 s.
- **Music held back**, filter and convolver together, at 705.6 kHz: `gentle-` 0.5 ms, `quick-` 8 ms, `balanced-` and `crisp-` 13 ms, `closed-` 21 ms (`-intermediate` 52 ms), `deep-` 26 ms, `steep-` 63 ms. This is the lag against a picture.

All measured on one core of an i9-12900K that was busy with other work, best of several runs, with [our convolver](convolver.md); print them with `cargo run --release -p dsp-fir-tools --example options -- cost`. Not measured on a small ARM board or an old PC.

## How it works

With t in samples of the lower rate, each tap is `sinc(cut·t) · I0(beta·√(1 − (2t/length)²)) / I0(beta)`, scaled so that a constant keeps its level.

- `cut` places the point 6 dB down.
- `length` sets steepness, ringing and cost: twice the length, half the width of the fall.
- `beta` trades steepness for depth.

Three measured points of a curve settle the three numbers. [`fit.py`](../../host/engine/crates/dsp-classic-sinc/design/fit.py) solves for them from the published −0.1, −3 and −100 dB points: for the first response it finds 119.9 samples and beta 22.99, where 120 and 23 ship.

| Response | Cut at 44.1 kHz | Length, samples | Beta |
| --- | --- | --- | --- |
| balanced | 21,025 Hz | 120 | 23.0 |
| quick | 20,513 Hz | 72 | 22.55 |
| closed | 20,515 Hz | 203 | 21.27 |
| crisp | 21,022 Hz | 120 | 12.55 |
| steep | 21,792 Hz | 584 | 28.1 |
| deep | 20,723 Hz | 256 | 27.6 |
| gentle | 19,007 Hz | 46 | 11.67 |

**To make your own**, add a `Response` and a line in `ALL`. For a stopband of A dB start with beta = 0.11·(A − 9); the fall from full level to full depth is about (A − 8) / 14.4 / length of the lower rate wide.

### The change of phase

Loudness over frequency fixes the phase of a minimum-phase filter: it is the Hilbert transform of the logarithm of the loudness. So the program takes the spectrum of the linear filter, its logarithm, and from that the new phase; then it goes back. Three points make it exact:

1. **The lift.** At the zeros of the stopband the logarithm is infinite. A constant 6 dB under the stopband, added in power, keeps it finite and smooth. Without room for it the result converges slowly: with a lift 20 dB under the stopband the taps of `closed-intermediate` were wrong by
   −155 dB of the peak, with 6 dB they are right to −314 dB.
2. **Wide numbers.** At −250 dB, rounding noise in 64 bits is as large as the signal, and the logarithm turns it into phase. In 64 bits the taps of `deep-minimum` are wrong by −151 dB. So the first transform, and only that, runs in pairs of numbers (106 bits).
3. **One curve for all rates.** The conversion runs at four times the lower rate. The other rates are read off that curve with a 28-point kernel (flat, and free of images, to −283 dB). So a filter is the same at every output rate, and even 584 samples take 0.4 s; the others take under 0.1 s.

[`phase.py`](../../host/engine/crates/dsp-fir-tools/design/phase.py) repeats the conversion in 126 bits with separate code. The largest difference to the taps of the crate is 1.5·10⁻¹⁶. Below 20 kHz the gain differs from the linear filter's by −222 dB of
full scale at most (`gentle-` −138 dB), in the stopband by about its depth, which the lift costs.

### Two stages

A named filter runs between the lower rate and at most 16 times that; a short second filter does the rest. This is the same as for the [edge sincs](edge-sinc.md#two-stages), and any two rates work.

Taps are computed with `+ − × ÷` and square roots only, so a table has the same bits on every machine. The linear ones are right to 4.4·10⁻¹⁶ of full scale against 40-digit values.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Windowed sinc, Kaiser window | textbook; the rules for depth and width are Kaiser's of 1974, [our survey](../research/dsp/02-fir-design-long-filters/window-method.md) |
| Cut, length and beta of the seven | solved here from published points of the [Sautium atlas](https://sautium.net/hqplayer/atlas/) (CC BY 4.0), then the length and beta set by its ringing times: `fit.py` |
| Minimum phase from the logarithm of the loudness | [Damera-Venkata, Evans, McCaslin, 2000](https://users.ece.utexas.edu/~bevans/papers/2000/minPhase/minPhase.pdf) |
| The lift | Herrmann and Schüssler, *Electronics Letters* 6(11), 1970; [our survey, section 5](../research/dsp/04-phase-time-domain-apodizing/phase-and-minimum-phase.md) |
| Its size, 6 dB under the stopband | new here: `phase.py` |
| Mixing the two phases | textbook; the share 0.75 is new here: `fit.py`, part 2, gives the published −32 dB before the main lobe |
| Pairs of numbers | [Hida, Li, Bailey, 2008](https://www.davidhbailey.com/dhbpapers/qd.pdf) |
| Conversion at 4 times the rate, 256 transform points per tap, the 28-point kernel | new here: `phase.py`; reading between points is textbook, [J. O. Smith](https://ccrma.stanford.edu/~jos/resample/) |
| Published figures in the tests | Sautium atlas, CC BY 4.0 |

They do the same job as HQPlayer's publicly documented poly-sinc-lp and -mp (`balanced-`), -shrt-lp and -mp (`quick-`), -long-lp, -ip and -mp (`closed-`), -ext (`crisp-`), -xtr-lp and -mp (`steep-`), -xtr-short-lp and -mp (`deep-`), and -mqa/mp3-lp and -mp (`gentle-`).
How that program computes them is not published. Ours are fitted to public measurements of its output: from 44.1 and 96 kHz all −0.1 dB points lie within 26 Hz, all −3 dB points within 16 Hz and all −100 dB points within 110 Hz (six of the seven within 21), and of 168 ringing times 12 differ from the printed value,
the largest by 0.2 ms (`steep-minimum`).

## Two versions of the numbers

A Kaiser window has three numbers, and three points of a measured curve leave a little room for them. One version takes the shortest length that keeps a depth of 200 (or 246) dB, the other the round length nearest to the best fit. The first is `closed-`, `crisp-`, `gentle-` and the `-trim-` filters, the second `balanced-`,
`quick-`, `steep-`, `deep-` and the `-long-` filters.

| Mean miss over 14 filters and 4 rate pairs | Shortest length | Best fit | The plain names here |
| --- | --- | --- | --- |
| −0.1 / −3 / −100 dB points | 12.5 / 6.3 / 47 Hz | 15.8 / 6.3 / 26 Hz | 5.6 / 3.7 / 24 Hz |
| Ringing times off the printed value, of 336 | 26 | 54 | 27 |

So the plain names are, response by response, the numbers closer to the measured filters. The published counterpart of `crisp-`, poly-sinc-ext, takes whole factors only (HQPlayer's [manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.6, column "Ratio"); ours take all.

## What is not known

- Below about −165 dB the public measurements stop. How deep the published stopbands really are is unknown; ours follow from their steepness and length.
- Listening comparisons of the filters and of the phases: open; all are there to try.
