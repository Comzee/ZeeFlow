# Classic sinc filters in three phases

`Status: built and measured by us` (the filters; digital measurements). Code: [`host/engine/crates/dsp-classic-sinc`](../../host/engine/crates/dsp-classic-sinc/src/lib.rs), tapers and phase conversion in [`low_pass.rs`](../../host/engine/crates/dsp-classic-sinc/src/low_pass.rs).

These filters are 1 to 13 ms long and take 0.13 to 0.32 % of a core at 705.6 kHz. There are seven responses. Each is a sinc (the textbook filter) faded out by a taper, and is made of three things: a cut, a length and the taper.
Six of them also come in minimum phase, which moves all ringing behind the sound, and one in a phase between the two. Each response has a second length, `-trim-` or `-long-`. Details and what we tried: [classic-sinc-notes.md](classic-sinc-notes.md).

**Start within this family: `deep-linear`**, −0.04 dB at 20 kHz and −145 dB at 22.05 kHz from a CD, with 1.8 ms of ringing on each side; it is also [the start of the whole list](../sound-settings.md). `closed-linear` is within 0.1 dB to 19.8 kHz and −208 dB at 22.05 kHz from a CD, with 1.6 ms of ringing, −0.46 dB at 20 kHz. Each takes 0.2 % of a core. For hi-res `gentle-linear` rings a third as long; from 96 kHz it falls from 36 kHz. [Long](long-sinc.md) and [edge sincs](edge-sinc.md) are steeper.

## The choices

From 44.1 kHz to 705.6 kHz. The recording's own band ends at 22.05 kHz (Nyquist); what a filter leaves above that is an image, a mirrored copy above the audible band that the converter has to handle.

| Name | −0.1 / −3 dB at, kHz | Under −100 dB from, kHz | At Nyquist | Stopband | What sets it apart |
| --- | --- | --- | --- | --- | --- |
| `balanced-` | 19.8 / 20.7 | 23.2 | −30 dB | −208 dB | 0.9 ms of ringing above −100 dB; lets −30 dB through at Nyquist |
| `quick-` | 18.5 / 20.0 | 24.1 | −27 dB | −208 dB | 0.6 ms of ringing with a stopband below −200 dB; treble falls from 18.5 kHz |
| `closed-` | 19.8 / 20.3 | 21.7 | −208 dB | −208 dB | closed at Nyquist; rings nearly twice as long as `balanced-` |
| `crisp-` | 20.1 / 20.8 | 22.4 | −47 dB | −112 dB, falling | a steeper fall for the length of `balanced-`, paid with a shallower stopband, which falls by 18 dB per octave |
| `steep-` | 21.5 / 21.7 | 22.3 | −34 dB | −256 dB | the latest fall here; five times the length and four times the ringing of `balanced-` |
| `deep-` | 20.1 / 20.6 | 21.9 | −145 dB | −255 dB | −145 dB at Nyquist, −255 dB beyond; 1.8 ms of ringing |
| `gentle-` | 16.7 / 18.4 | 22.5 | −66 dB | −112 dB, falling | 0.5 ms of ringing, the shortest here; from a CD −3 dB at 18.4 kHz, from 96 kHz at 40 kHz |

| Name | Delay, ms | Ringing before the main lobe above −60 / −100 / −140 dB, ms | The same, after |
| --- | --- | --- | --- |
| `balanced-linear` | 1.33 | 0.6 / 0.9 / 1.1 | the same |
| `balanced-minimum` | 0.11 | none | 1.3 / 1.8 / 2.1 |
| `quick-linear` | 0.80 | 0.4 / 0.6 / 0.7 | the same |
| `quick-minimum` | 0.11 | none | 0.8 / 1.0 / 1.2 |
| `closed-linear` | 2.35 | 1.0 / 1.6 / 2.0 | the same |
| `closed-intermediate` | 4.43 | 0.6 / 1.3 / 1.9 | 1.3 / 2.0 / 2.4 |
| `closed-minimum` | 0.12 | none | 2.4 / 3.1 / 3.7 |
| `crisp-linear` | 1.33 | 0.8 / 1.2 / 1.3 | the same |
| `steep-linear` | 6.54 | 2.0 / 3.8 / 5.0 | the same |
| `steep-minimum` | 0.15 | none | 6.0 / 8.2 / 9.6 |
| `deep-linear` | 2.89 | 1.0 / 1.8 / 2.3 | the same |
| `deep-minimum` | 0.15 | none | 2.7 / 3.6 / 4.2 |
| `gentle-linear` | 0.53 | 0.3 / 0.5 / 0.5 | the same |
| `gentle-minimum` | 0.08 | none | 0.6 / 0.8 / 0.9 |

`cargo test -p dsp-classic-sinc -- --nocapture` prints these, and those from 96 kHz. There every frequency is 2.18 times higher and every time that much shorter: the lowest −0.1 dB point is at 36 kHz.

### The second lengths

Each response comes in a second length, with the −0.1 and −3 dB points within 40 Hz, the −100 dB point within 50 Hz and the ringing above −60 and −100 dB within 0.06 ms. The two differ in how deep they go. The stopband here is that of the linear phase; the other phases are up to 3 dB less deep:

| Name | Length, samples | Stopband | What else changes |
| --- | --- | --- | --- |
| `crisp-linear` / `crisp-long-linear` | 117 / 130 | −112 / −141 dB | 1.21 instead of 1.16 ms of ringing |
| `gentle-` / `gentle-long-` | 47 / 52 | −112 / −137 dB | 0.02 ms more ringing |
| `balanced-` / `balanced-trim-` | 117 / 116 | −208 / −201 dB | edges and ringing as above |
| `quick-` / `quick-trim-` | 71 / 70 | −208 / −201 dB | edges and ringing as above |
| `closed-` / `closed-long-` | 207 / 212 | −208 / −215 dB | edges and ringing as above |
| `steep-` / `steep-trim-` | 577 / 570 | −256 / −246 dB | edges and ringing as above |
| `deep-` / `deep-trim-` | 255 / 252 | −255 / −247 dB, at Nyquist −145 / −150 | edges and ringing as above |

For scale: the data sheet of a [PCM1792A converter](../research/dsp/08-dac-architecture/chip-dac-signal-chains.md) states 127 dB of dynamic range, 132 in mono. The first two pairs differ around that level, the others below −146 dB. The cost of each pair is the same.

### Which phase

- **Linear**: every frequency is delayed alike. Ringing lies evenly before and after a click.
- **Minimum**: the same loudness at every frequency, nothing before the click, more after it. The treble arrives a little later than the rest: at 10 kHz by 20 to 39 µs, at 20 kHz by 0.3 to 0.8 ms. The delay is 0.08 to 0.15 ms.
  **Headroom:** a jump overshoots by 26 to 27 % instead of 12 to 14 %, and loud, clipped music comes out 4.7 to 6.2 dB higher instead of 2.6 to 3.8 dB.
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

- **Length and cost**: `steep-linear`, five times as long as `balanced-linear`, takes 3.7 instead of 2.8 ns per output sample. A channel holds at most 3 MB.
- **To start**: linear phase under 3 ms, the others 20 to 150 ms, `steep-minimum` 0.3 to 0.6 s.
- **Music held back**, filter and convolver together, at 705.6 kHz: `gentle-` 0.5 ms, `quick-` 8 ms, `balanced-` and `crisp-` 13 ms, `closed-` 21 ms (`-intermediate` 52, `closed-long-` 27), `deep-linear` 3 ms (`deep-minimum` and `deep-trim-` 23 to 26), `steep-` 63 ms. This is the lag against a picture.

All measured on one core of an i9-12900K that was busy with other work, best of several runs, with [our convolver](convolver.md); print them with `cargo run --release -p dsp-fir-tools --example options -- cost`. Not measured on a small ARM board or an old PC.

## How it works

With t in samples of the lower rate, each tap is `sinc(cut·t) · taper(2t / length)`, scaled so that a constant keeps its level.

- `cut` places the point 6 dB down.
- `length` sets steepness, ringing and cost: twice the length, half the width of the fall.
- The taper trades steepness for depth. A Dolph-Chebyshev window has equal lobes of a chosen depth; a Kaiser window falls towards its ends as `I0(beta·√(1 − u²))`; four cosines end more smoothly, so the stopband begins higher and falls faster.

| Response | Cut at 44.1 kHz | Length, samples | Taper |
| --- | --- | --- | --- |
| balanced | 21,025 Hz | 117 | Dolph-Chebyshev, 192.66 dB |
| quick | 20,513 Hz | 71 | Dolph-Chebyshev, 192.66 dB |
| closed | 20,513 Hz | 207 | Dolph-Chebyshev, 192.66 dB |
| crisp | 21,025 Hz | 117 | four cosines (Nuttall, smooth first derivative) |
| steep | 21,792 Hz | 577 | Kaiser, beta 27.48 |
| deep | 20,724 Hz | 255 | Kaiser, beta 27.46 |
| gentle | 19,000 Hz | 47 | four cosines, as crisp |

[`fit.py`](../../host/engine/crates/dsp-classic-sinc/design/fit.py) holds each against the published decay in every bin of time and against the three edges, and prints how close other tapers come ([table](classic-sinc-notes.md#two-sets-of-numbers)).

**To make your own**, add a `Response` and a line in `ALL`. For a stopband of A dB start with `Taper::Even(A − 15)`, or a Kaiser window with beta = 0.11·(A − 9); the fall from full level to full depth is about (A − 8) / 14.4 / length of the lower rate wide.

### The change of phase

Loudness over frequency fixes the phase of a minimum-phase filter: it is the Hilbert transform of the logarithm of the loudness. So the program takes the spectrum of the linear filter, its logarithm, and from that the new phase; then it goes back. Three points make it right:

1. **The floor.** At the zeros of the stopband the logarithm is infinite. A constant 300 dB under the pass band, added in power, keeps it finite.
2. **Wide numbers.** At −250 dB, rounding noise in 64 bits is as large as the signal, and the logarithm turns it into phase. So the first transform, and only that, runs in pairs of numbers (106 bits).
3. **The whole stopband.** The conversion runs on the taps as they will run, up to half the output rate, with 128 points of the transform for each tap. How late the treble comes depends on all of the stopband: with a quarter of it, 20 kHz comes 2.7 µs too early.

The gain differs from the linear filter's by less than −130 dB of full scale at every frequency, a few millionths of a dB. Why these numbers: [notes](classic-sinc-notes.md#other-phases).

### Two stages

A named filter runs between the lower rate and at most 16 times that; a short second filter does the rest. This is the same as for the [edge sincs](edge-sinc.md#two-stages), and any two rates work.

Taps are computed with `+ − × ÷` and square roots only, so a table has the same bits on every machine. The linear ones are right to 7.8·10⁻¹⁶ of full scale against 60-digit values.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Windowed sinc, Kaiser window | textbook; the rules for depth and width are Kaiser's of 1974, [our survey](../research/dsp/02-fir-design-long-filters/window-method.md) |
| Dolph-Chebyshev window | C. L. Dolph, *Proc. IRE* 34(6), 1946; the sum that makes it without loss of digits: [notes](classic-sinc-notes.md#the-taper-between-two-taps) |
| Four cosines | A. H. Nuttall, *IEEE Trans. ASSP* 29(1), 1981 |
| Cut, length and taper of the seven | solved here from published curves of the [Sautium atlas](https://sautium.net/hqplayer/atlas/) (CC BY 4.0): `fit.py` |
| The second lengths | new here: the shortest for a depth of 200 (246) dB, or a deeper one, [notes](classic-sinc-notes.md#two-sets-of-numbers) |
| Minimum phase from the logarithm of the loudness | [Damera-Venkata, Evans, McCaslin, 2000](https://users.ece.utexas.edu/~bevans/papers/2000/minPhase/minPhase.pdf) |
| A constant under the logarithm | Herrmann and Schüssler, *Electronics Letters* 6(11), 1970; [our survey, section 5](../research/dsp/04-phase-time-domain-apodizing/phase-and-minimum-phase.md); its size, −300 dB, is new here |
| Mixing the two phases | textbook; the share 0.75 is new here: it gives the published −32 dB before the main lobe |
| Pairs of numbers | [Hida, Li, Bailey, 2008](https://www.davidhbailey.com/dhbpapers/qd.pdf) |
| Conversion at the output rate, 128 transform points per tap | new here: [notes](classic-sinc-notes.md#other-phases) |
| Published figures in the tests | Sautium atlas, CC BY 4.0 |

They do the same job as HQPlayer's publicly documented poly-sinc-lp and -mp (`balanced-`), -shrt-lp and -mp (`quick-`), -long-lp, -ip and -mp (`closed-`), -ext (`crisp-`), -xtr-lp and -mp (`steep-`), -xtr-short-lp and -mp (`deep-`), and -mqa/mp3-lp and -mp (`gentle-`).
How that program computes them is not published. Ours are fitted to public measurements of its output: from 44.1, 48, 88.2 and 96 kHz every published −0.1, −3 and −100 dB point is met within 1 Hz, all 336 ringing times agree with the printed 0.1 ms, and the decay in every bin of time down to −150 dB within 0.04 to 0.24 dB rms in linear phase.

One published detail is left out: the measured linear filters stand half an output sample off centre, 0.7 µs at 705.6 kHz. Ours are exactly even, so all frequencies are delayed alike.

## Why two lengths

The plain names are the numbers closest to the measured filters. The second ones are for more depth (`-long-`) or for fewer samples (`-trim-`).

`crisp-` and `gentle-` have the shallowest stopbands here, as published. `crisp-long-linear` and `gentle-long-` are 25 to 29 dB deeper for 10 % more length. The published counterpart of `crisp-`, poly-sinc-ext, takes whole factors only (HQPlayer's [manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.6, column "Ratio"); ours take all.

## What is not known

- Below about −165 dB the public measurements stop. How deep the published stopbands really are is unknown; ours follow from the taper. `steep-` and `deep-` fit a Kaiser and a Dolph-Chebyshev window equally well.
- Listening comparisons of the filters and of the phases: open; all are there to try.
