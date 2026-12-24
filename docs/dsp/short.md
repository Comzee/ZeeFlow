# Short filters

`Status: built and measured by us` (digital measurements). Code: [`host/engine/crates/dsp-short`](../../host/engine/crates/dsp-short/src/lib.rs). More detail, dead ends and open questions: [short-notes.md](short-notes.md).

An upsampling filter works out the points between the samples of a recording and removes the mirror images that lie above the music. These eleven do it with 2 to 256 samples of the recording for each new point, where a [long filter](long-sinc.md) uses thousands.
A click therefore stays short: they ring for a third of a millisecond to two milliseconds. The price is a wide edge: just above the music some mirror images get through.

**What they are for:** little ringing, little delay (video, live sources, games), a small computer. **What others do differently:** [`bell-long`](gauss.md) and the [long filters](long-sinc.md) let nothing through above 22.05 kHz with CDs. From 88.2 kHz sources on there is room for the wide edge: even the shortest half-band keeps
the images of audible sound 110 dB down.

## The choices

| If you want | Take | You pay |
| --- | --- | --- |
| **CDs and high rates alike. Start within this family** | `half-band-128`: −0.1 dB at 21.1 kHz, images of audible sound at −159 dB, every sample of the recording kept, 0.2 % of a core | rings 0.7 ms on each side, above −60 dB |
| Shorter ringing with CDs, treble kept | `least-ringing-44`: 0.38 ms, flat to 20 kHz | images at −60 dB; sound at 20 to 22 kHz passes with its image |
| The same, with a cleaner edge | `early-fall-52`: 13 instead of 6 dB down at 22.05 kHz | 0.48 ms; images at −48 dB |
| Nothing before the click | `least-ringing-44-min` or `early-fall-52-min` | nearly twice the ringing after it, twice the overshoot, 20 kHz arrives 0.13 to 0.15 ms after the bass (10 kHz: 0.01 ms) |
| Least ringing with 88.2 kHz and up | `half-band-34`, 0.13 ms | with CDs: −0.5 dB at 20 kHz and strong images |
| Between those | `half-band-64`: −0.03 dB at 20 kHz, 0.42 ms | with CDs images at −49 dB |
| The steepest here | `half-band-248`, or its twin `-256` | 1.15 ms at −60 dB, 2 ms at −100 dB |
| No ringing at all | `crossfade-2`, `cubic-4` | with CDs −4.9 and −4.4 dB at 20 kHz, and images only 7 to 8 dB down |

**By DAC.** A delta-sigma chip has its own filter and removes what the shorter ones leave; more so the higher the rate it gets. A DAC without a filter plays everything it gets: with CDs `half-band-128` and longer keep the images of audible sound at −159 dB or lower there. **The two interpolators put strong ultrasound into any
amplifier** (images 7 to 8 dB down with CDs); they are here to compare with. **By recording.** None of these removes ringing or folded sound that is already in a recording; `bell-clean` in [gauss.md](gauss.md) is made for that.

**Which rates.** The half-bands go from any rate to any other, up and down, DSD rates included. The other six go up by whole numbers only: 44.1 to 705.6 kHz, not to 768.

### Sound figures, 44.1 → 705.6 kHz

Measured from the taps (`cargo run --release -p dsp-short --example short`). Ringing in ms above −60 / −100 dB. For 48 kHz multiply frequencies by 1.088, for 88.2 kHz by 2, and halve the times. "Images" is the strongest image of any tone up to 20 kHz.

| Name | −0.1 / −3 / −100 dB at, kHz | At 20 kHz | At 22.05 kHz | Images | Images, 96 kHz source | Rings before | Rings after | Overshoot |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `half-band-34` | 19.22 / 21.32 / 26.2 | −0.50 dB | −6.0 dB | −25 dB | −110 dB | 0.27 / 0.36 | the same | 14 % |
| `half-band-64` | 20.27 / 21.60 / 24.9 | −0.03 | −6.0 | −49 | −145 | 0.42 / 0.61 | the same | 14 % |
| **`half-band-128`** | 21.07 / 21.80 / 23.7 | 0 | −6.0 | −159 | −174 | 0.72 / 1.13 | the same | 14 % |
| `half-band-248` | 21.48 / 21.91 / 23.0 | 0 | −6.0 | −198 | −212 | 1.15 / 1.97 | the same | 14 % |
| `half-band-256` | 21.48 / 21.91 / 23.0 | 0 | −6.0 | −209 | −223 | 1.15 / 1.99 | the same | 14 % |
| `least-ringing-44` | 20.45 / 21.57 / 31.7 | +0.04 | −6.2 | −60 | −104 | 0.38 / 0.46 | the same | 14 % |
| `least-ringing-44-min` | 20.45 / 21.57 / 31.7 | +0.04 | −6.2 | −60 | −104 | none | 0.69 / 0.86 | 27 % |
| `early-fall-52` | 20.43 / 21.23 / 42.0 | +0.07 | −13.0 | −48 | −82 | 0.48 / 0.54 | the same | 14 % |
| `early-fall-52-min` | 20.43 / 21.23 / 42.0 | +0.07 | −13.0 | −48 | −82 | none | 0.84 / 1.03 | 26 % |
| `crossfade-2` | 2.94 / 15.86 / no | −4.88 | −6.0 | −7 | −18 | none | none | 0 % |
| `cubic-4` | 7.02 / 17.82 / no | −4.44 | −6.1 | −8 | −29 | 0.02 | the same | 7 % |

Overshoot is the peak of a jump in the music from 0 to full scale. Leave headroom before the filter: 3 dB covers these jumps; a made-up worst case reaches +7 to +11 dB. For scale: one step of 24 bits is −138 dB of full scale.

Whatever is flat to 20 kHz and closes soon after overshoots and rings. What is known about hearing it at 22 kHz: [the evidence](../research/dsp/05-psychoacoustics-audibility/filter-phase-and-ringing-audibility.md).

### A short filter does not shorten an old ringing

A click recorded through a converter filter already rings. After our filter it rings above −60 dB for so long on each side ([`old_ringing.py`](../../host/engine/crates/dsp-short/design/old_ringing.py)):

| The recording's converter | `half-band-34` | `-128` | `-256` | `least-ringing-44` | `early-fall-52` | `crossfade-2` |
| --- | --- | --- | --- | --- | --- | --- |
| steep, closed at 22.05 kHz | 1.64 ms | 1.71 | 1.69 | 1.64 | 1.48 | 1.70 |
| usual chip, −6 dB at 22.05 kHz | 0.63 | 0.89 | 1.27 | 0.68 | 0.71 | 0.62 |

With a steeply filtered recording all of them lie between 1.48 and 1.71 ms, the interpolators included; [`bell-gentle-linear`](gauss.md#the-recordings-own-ringing) gives 0.77 ms there. With gently filtered and with high-rate recordings the length of the filter shows.

### Cost

One channel through [our convolver](resampling.md), share of one core of an i9-12900K:

| | to 352.8 kHz | to 705.6 kHz | to 22.6 MHz (DSD512 rate) |
| --- | --- | --- | --- |
| interpolators | 0.01 % | 0.02 % | 2 % |
| `half-band-34`, both 44s, both 52s | 0.1 % | 0.10 to 0.14 % | 2 % for the half-band, 7 to 9 % for the others |
| `half-band-64` to `-256` | 0.1 % | 0.2 % | 2 to 3 % |

Not measured on an ARM board. Tables take up to 33 kB at 705.6 kHz, a design 0.1 to 3 ms. The filter's own delay is half its length: 0.4 ms (`half-band-34`) to 2.9 ms (`-256`), and 0.06 ms for the two `-min`; long ones run in blocks, which adds to it.

## How it works

**Half-bands.** Every tap is `sinc × Kaiser window`. The sinc is zero at every whole sample, so at the instants of the old samples only the old sample itself counts and comes out bit for bit. Such a filter must be exactly 6 dB down at the lower Nyquist frequency; the images just above it are the price of keeping the samples.
Each output phase is divided by its own sum, so a constant input gives a constant output with no faint tone on it. Between the 44.1 and 48 kHz families, and to DSD, a second short filter does the rest ([how](resampling-notes.md)).

**The two shaped pairs.** The kernel is a sum of cosines that ends softly after 22 or 26 samples. Its response depends on the amplitudes in a linear way, so "the best amplitudes" is a question with one answer that a computer finds:

- `least-ringing-44`: the smallest spread of energy in time, while audio stays flat to 20 kHz and images stay 60 dB down.
- `early-fall-52`: the flattest pass band, while the level at 22.05 kHz is 13 dB down and the slope follows a drawn mask.

Asking for 13 dB at 22.05 kHz as well is what makes the second one ring longer. The `-min` versions have the same tone and the same length; the energy is moved as far forward as it goes.

**The interpolators.** `crossfade-2` blends two neighbours along half a cosine. `cubic-4` draws a cubic curve through four.

The linear filters use only `+ − × ÷ √`, so their taps have the same bits on every machine.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Windowed sinc, zeros at whole samples | textbook: P. P. Vaidyanathan, *Multirate Systems and Filter Banks* |
| Kaiser window; its shape from a depth in dB | textbook: Oppenheim and Schafer; [our survey](../research/dsp/02-fir-design-long-filters/window-method.md) |
| That this set of eleven is of use, and their rate pairs | [HQPlayer Desktop manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.6 |
| Lengths 34, 64, 128, 248, 256; depths 100, 133, 158, 203 dB | new here: chosen to meet what the [Sautium atlas](https://sautium.net/hqplayer/atlas/) (CC BY 4.0) measured, [`half_band_choice.py`](../../host/engine/crates/dsp-short/design/half_band_choice.py) |
| Depth 192 dB | public statement by J. Laako, [2017](https://community.roonlabs.com/t/25687/18): images beyond the 32-bit range |
| Each output phase scaled to a sum of 1 | new here |
| Going on in two stages | the same manual, p. 37; ours: [resampling-notes.md](resampling-notes.md) |
| Kernel as a sum of cosines | textbook; Rabiner, Gold and McGonegal 1970 |
| Least spread in time as the aim | D. Gabor 1946; [our survey](../research/dsp/04-phase-time-domain-apodizing/gaussian-and-time-frequency-optimal.md) |
| Limits, 44 samples, 29 amplitudes | new here: [`least_ringing.py`](../../host/engine/crates/dsp-short/design/least_ringing.py) |
| Mask, 52 samples, 89 amplitudes, the lift of 5e-10 | new here: [`early_fall.py`](../../host/engine/crates/dsp-short/design/early_fall.py), the mask drawn along the atlas's curve |
| Minimum phase by moving the few unknown zeros | new here: [notes](short-notes.md#two-ways-to-minimum-phase). That mirroring a zero keeps the tone is textbook |
| Minimum phase from the cepstrum | [Damera-Venkata, Evans, McCaslin 2000](https://users.ece.utexas.edu/~bevans/papers/2000/minPhase/minPhase.pdf) |
| Half a cosine; cubic with a = −1/2 | textbook; R. G. Keys 1981 (Catmull-Rom). That they match the published figures to the last digit: new here, [`polynomial_choice.py`](../../host/engine/crates/dsp-short/design/polynomial_choice.py) |

They do the same job as HQPlayer's publicly documented poly-sinc-hb-xs, -hb-s, -hb-m, -hb and -hb-l, minringFIR-lp and -mp (two answers each), polynomial-1 and -2, in the order of the figures table. How that program does it is not published. No patent search was made.

## Two versions

We made the set twice, with different answers for the ringing pairs:

| | Version A | Version B | In the code |
| --- | --- | --- | --- |
| Half-bands | Kaiser, 17 to 128 samples each side | the same method, 18 to 139 | A: 10 % shorter; the edges differ by 0.2 % at most |
| Longest half-band | images −209 dB | −245 dB for 9 % more length | A: shorter; both lie more than 60 dB below the noise of a 24-bit DAC |
| Shaped for little ringing | 44 samples, images −60 dB, −6 dB at Nyquist | 52 samples, images −48 dB, −13 dB at Nyquist | **both**: A as `least-ringing-44`, B as `early-fall-52` |
| Minimum phase | moves 21 zeros | cepstrum | each for its own kernel |
| Interpolators | half a cosine, cubic | a polynomial of degree 11 along the same curve, the same cubic | A |
| Running to DSD rates | two stages | one stage, slower than the music at the top | our shared stages |

## Open

- Listening comparisons; both ringing pairs are there to try.
- What the two published minringFIR filters optimise.
- Whether the published `hb` and `hb-l` differ in more than 5 Hz: the published measurements end near −166 dB.
