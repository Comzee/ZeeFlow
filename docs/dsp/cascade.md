# Recursive, plain and cascade filters

`Status: built and measured by us` (digital measurements). Code: [`host/engine/crates/dsp-cascade`](../../host/engine/crates/dsp-cascade/src/lib.rs). More detail, dead ends and open questions: [cascade-notes.md](cascade-notes.md).

An upsampling filter works out the points between the samples of a recording and removes the mirror images that lie above the music. This page holds the classic ways of doing it, from before computers were fast:

- **Recursive** filters feed their output back into themselves, as an analogue circuit does. They ring only after a sound and answer at once.
- **Plain** filters are a weighted sum of about 130 neighbouring samples, in three phases: ringing evenly, mostly after, or only after a sound.
- A **cascade** is one filter that doubles the rate, used again and again. Its length is yours to choose; it sets how steep the edge is.

**What they are for:** the recursive ones for live sound, video and games, where every millisecond of waiting counts, or for nothing before a click and everything gone above 22.05 kHz. The cascade puts steepness on one knob.
**What others do differently:** [`bell-long`](gauss.md) has the edge of `plain-even` at −0.1 dB, is 238 dB instead of 41 dB down at 22.05 kHz, and rings 1.3 instead of 0.7 ms.

## The choices

| If you want | Take | You pay |
| --- | --- | --- |
| **Files. Start within this family** | `cascade-512`: −0.1 dB at 20.3 kHz, −100 dB from 21.8 kHz, no change of phase, 0.5 % of a core | rings 1.2 ms on each side; 23 ms of waiting |
| The shortest wait, or nothing before a sound | `recursive-steep`: 0.2 ms; flat to 20 kHz, closed at 22 kHz | rings 4 ms after a sound; 20 kHz arrives 0.8 ms after the bass, 10 kHz 0.02 ms |
| The same, softer | `recursive-smooth`: rings 2.7 ms | −0.06 dB at 20 kHz; images 12 dB stronger (−120 dB) |
| Not even a trace before a sound | `recursive-steep-throughout`, `recursive-smooth-throughout`: feedback all the way up | 7 and 10 times the computing, 1.7 and 3.4 % of a core; the steep one's images at −120 instead of −132 dB |
| Short ringing, treble kept | `plain-even`: 0.7 ms on each side | a hundredth of what lies at 22.05 kHz passes |
| Less before, more after | `plain-leaning`: 0.6 and 0.9 ms | twice the overshoot |
| Nothing before, short | `plain-minimum`: 1.6 ms after | twice the overshoot; 20 kHz 0.4 ms late |
| A gentler edge | `cascade-256`, `cascade-128` | −0.4 and −1.5 dB at 20 kHz with CDs |
| A steeper edge | `cascade-1024` to `cascade-65536` | longer ringing and waiting; at 20 kHz all from 512 on are flat |

**By DAC.** All keep the images of audible sound at least 120 dB down. The plain ones, `cascade-128` and `cascade-256` pass a little just above 22.05 kHz; a DAC without a filter plays it. **By recording.** The recursive filters and the cascade from 512 on close before 22.05 kHz:
they remove the ringing that a steep converter left there and put their own in its place. After a steep converter a click rings above −60 dB for 1.7 ms on each side; behind `plain-even` 0.84 ms, `cascade-512` 1.2 ms, `recursive-steep` 0.07 ms before and 4.2 ms after.

**Which rates.** Any to any, up and down, DSD rates included.

### Sound figures, 44.1 → 705.6 kHz

Measured on a click through the finished filter (`cargo run --release -p dsp-cascade --example cascade`). Ringing in ms above −60 / −100 dB. For 48 kHz multiply frequencies by 1.088, for 88.2 kHz by 2, and halve the times. "Images" is the strongest image of any tone up to 20 kHz.

| Name | −0.1 / −3 / −100 dB at, kHz | At 20 kHz | At 22.05 kHz | Images | Rings before | Rings after | Overshoot |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `recursive-steep` | 20.11 / 20.30 / 21.78 | −0.005 dB | −133 dB | −132 dB | none | 4.14 / 8.21 | 26 % |
| `recursive-steep-throughout` | 20.11 / 20.28 / 21.80 | 0.002 | −120 | −120 | none | 4.19 / 8.39 | 26 % |
| `recursive-smooth` | 20.06 / 20.47 / 21.98 | −0.06 | −120 | −120 | none | 2.70 / 4.92 | 26 % |
| `recursive-smooth-throughout` | 20.06 / 20.47 / 21.98 | −0.06 | −120 | −120 | none | 2.73 / 4.95 | 27 % |
| `plain-even` | 20.04 / 20.78 / 22.67 | −0.08 | −41 | −160 | 0.73 / 1.14 | the same | 13 % |
| `plain-leaning` | 20.04 / 20.78 / 22.67 | −0.08 | −41 | −161 | 0.57 / 0.98 | 0.88 / 1.33 | 23 % |
| `plain-minimum` | 20.04 / 20.78 / 22.67 | −0.08 | −41 | −160 | none | 1.59 / 2.11 | 27 % |
| `cascade-128` | 19.00 / 20.38 / 23.83 | −1.50 | −23 | −138 | 0.40 / 0.59 | the same | 13 % |
| `cascade-256` | 19.73 / 20.57 / 22.75 | −0.40 | −43 | −201 | 0.64 / 1.02 | the same | 13 % |
| **`cascade-512`** | 20.29 / 20.71 / 21.79 | −0.001 | −198 | −205 | 1.17 / 2.01 | the same | 13 % |
| `cascade-1024` | 20.57 / 20.77 / 21.32 | 0 | −207 | −213 | 2.03 / 3.88 | the same | 13 % |
| `cascade-2048` | 20.70 / 20.81 / 21.08 | 0 | −210 | −220 | 3.28 / 7.35 | the same | 13 % |
| `cascade-4096` | 20.77 / 20.83 / 20.96 | 0 | −223 | −224 | 4.81 / 13.8 | the same | 13 % |
| `cascade-16384` | 20.83 / 20.84 / 20.87 | 0 | −226 | −235 | 7.11 / 47.0 | the same | 13 % |
| `cascade-65536` | 20.84 / 20.84 / 20.85 | 0 | −246 | −249 | 7.57 / 147 | the same | 13 % |

Overshoot is the peak of a jump in the music from 0 to full scale. Leave 3 dB of headroom before the filter for it. For scale: one step of 24 bits is −138 dB of full scale.

**What the length does.** Each doubling halves the width of the edge and doubles the wait. The faint part of the ringing doubles too; the part above −60 dB stops growing near 8 ms, because it is the edge itself that rings. Any even length from 32 to 1,048,576 works in the code (`Cascade { length }`);
the eight above have names. 512 is the shortest power of two that keeps 20 kHz whole *and* is closed at 22.05 kHz.

### Cost

One channel, share of one core of an i9-12900K, and how much music must come in before the first sample goes out:

| | to 705.6 kHz | to 22.6 MHz (DSD512 rate) | Waits |
| --- | --- | --- | --- |
| `recursive-steep` / `-smooth` | 0.3 / 0.4 % | 2 % | **0.2 ms** |
| the same, `-throughout` | 1.7 / 3.4 % | 4 / 5 % | none |
| `plain-*` | 0.2 % | 2 % | 24 ms |
| `cascade-128`, `-256` | 0.4 % | 2 % | 6, 12 ms |
| `cascade-512` | 0.5 % | 2 % | 23 ms |
| `cascade-4096` | 0.6 % | 2 % | 190 ms |
| `cascade-65536` | 1.1 % | 3 % | 1.1 s |

Not measured on an ARM board. "Waits" is how much music the filter must have before its first sample goes out; a track already in memory starts without it. The figures hold for our [convolver](resampling.md) as set for files; it can be told to work in shorter blocks. A design takes 0.1 to 30 ms.
The feedback stage cannot be split over cores, but each channel can have its own.

## How it works

**Recursive.** One feedback stage doubles the rate at the low end, where work is cheapest, and removes everything above 22 kHz. Then a short sum does the rest of the way in one or two steps. That sum rings evenly, but what reaches it has nothing left near its edge: all that comes before a click is 92 dB down. The two `-throughout` filters repeat the feedback stage at every doubling up to 16x instead, and nothing comes before a click.
`recursive-steep` is an *elliptic* filter of order 18, the steepest edge a given number of feedback steps can make, with a pass-band ripple of 0.00005 dB. `recursive-smooth` is an *inverse Chebyshev* filter of order 30, with no ripple at all. Of the `-throughout` pair the steep one has order 16 and 0.001 dB of ripple in each stage.

*Is feedback safe?* A feedback filter can run away if its poles reach the unit circle. The outermost here lies at a radius of 0.988 and 0.977; the rounding of a 64-bit number would have to be 10¹⁴ times larger to matter. Its rounding noise is at −304 and −314 dBFS. A broken sample, such as an infinity, counts as silence ([notes](cascade-notes.md#broken-samples)).
In theory it rings for ever; we stop it 240 dB down, after 22 and 13 ms.

**Plain.** `sinc × Dolph-Chebyshev window` with 255 taps doubles the rate, −6 dB at 0.95352 of Nyquist and 144.49 dB deep; the same filter is run at every doubling up to 16x. All of them together are worked out beforehand and run as one table. The other two phases have the same tone: the phase is computed from the logarithm of the tone curve, and one fifth or all of it is applied.

**Cascade.** Every stage is the same `sinc × Kaiser window`, −6 dB at 0.94527 of its own Nyquist. Below a length of 186 the window becomes gentler with the length, which keeps more treble and leaves far weaker images than one window for all. After four doublings the short sum takes over.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| That these six kinds are of use; a cascade of 2x filters with a length the user sets, default 512 | [HQPlayer Desktop manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.7 |
| Elliptic and inverse Chebyshev filters, bilinear transform | textbook; S. J. Orfanidis, *Lecture Notes on Elliptic Filter Design* |
| That the published recursive filters have these shapes | new here: [`fit_public_curves.py`](../../host/engine/crates/dsp-cascade/design/fit_public_curves.py), from the figures of the [Sautium atlas](https://sautium.net/hqplayer/atlas/) (CC BY 4.0) |
| Orders 16 and 30 and their edges, feedback at every doubling | new here: the same script, [notes](cascade-notes.md#feedback-at-every-doubling) |
| 255 taps, windows and cuts of the plain filter and the cascade | new here, from the same atlas: [`fit.py`](../../host/engine/crates/dsp-classic-sinc/design/fit.py), [notes](cascade-notes.md#the-plain-filter) |
| One fifth of the minimum phase | new here: [`phase_study.py`](../../host/engine/crates/dsp-cascade/design/phase_study.py) |
| Dolph-Chebyshev window | C. L. Dolph, *Proc. IRE* 34(6), 1946 |
| Order 18 with a smaller ripple | new here: [notes](cascade-notes.md#the-deeper-ones) |
| One feedback stage only, then short sums | relaxed later stages: Crochiere and Rabiner, *Multirate Digital Signal Processing*; one stage instead of many: new here, [notes](cascade-notes.md#one-feedback-stage) |
| Sharpest resonance first; both memories cleared together | new here: [notes](cascade-notes.md#order-of-the-sections) |
| Kaiser window; minimum phase from the cepstrum | textbook; [Damera-Venkata, Evans, McCaslin 2000](https://users.ece.utexas.edu/~bevans/papers/2000/minPhase/minPhase.pdf) |
| Blending two phases | the SoX `rate` effect, as [our survey](../research/dsp/04-phase-time-domain-apodizing/phase-and-minimum-phase.md) describes it |
| Gentler window for short lengths | new here: [notes](cascade-notes.md#short-lengths) |

They do the same job as HQPlayer's publicly documented IIR (`recursive-steep-throughout`), IIR2 (`recursive-smooth-throughout`), FIR (`plain-even`), asymFIR (`plain-leaning`), minphaseFIR (`plain-minimum`) and FFT (`cascade-`, with the length as its setting). How that program does it is not published. [Patents](../research/engineering/patents.md) lists the neighbours we looked at.
Of the published figures at four source rates, all 144 ringing times are met to the printed 0.1 ms; the −0.1, −3 and −100 dB points within 3 Hz, but for the −0.1 dB point of `plain-minimum`, 6 to 14 Hz higher ([why](cascade-notes.md#leaning-phase)).

## One feedback stage or many

| | `recursive-steep`, `-smooth` | the same, `-throughout` |
| --- | --- | --- |
| Feedback | at the first doubling, then short sums | at every doubling up to 16x |
| Images, steep / smooth | −132 / −120 dB | −120 / −120 dB |
| Before a click | 0.1 ms, 92 to 100 dB down | nothing |
| Computing to 705.6 kHz | 0.3 and 0.4 % of a core | 1.7 and 3.4 % |
| For | everyday use, small computers | the published behaviour, and nothing before a sound to the last bit |

## Open

- Listening comparisons; `cascade-*` with its one knob is suited to them.
- The published length setting is 512, but the published measurement has the figures of `cascade-256`.
- How ringing after a sound and ringing before it compare to the ear at these frequencies: [the evidence](../research/dsp/05-psychoacoustics-audibility/filter-phase-and-ringing-audibility.md) so far.
