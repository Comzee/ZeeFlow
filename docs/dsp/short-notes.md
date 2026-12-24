# Short filters: notes

The long version of [short.md](short.md): what we measured, tried and gave up, and what is open. Scripts are in [`host/engine/crates/dsp-short/design`](../../host/engine/crates/dsp-short/design); `old_ringing.py` needs
`cargo build --release -p dsp-short --example short` first. "The atlas" is the [Sautium HQPlayer atlas](https://sautium.net/hqplayer/atlas/), dataset v1 (2026), CC BY 4.0.

## Half-bands

**Length and window.** The five published half-bands show their window in the published decay, sixteen bins per decade of time down to −150 dB. [`fit.py`](../../host/engine/crates/dsp-classic-sinc/design/fit.py), shared with the [classic sincs](classic-sinc-notes.md#two-sets-of-numbers), holds each against it:

| Option | Length, samples | Window | Decay misses by, dB rms / largest | Edges by, Hz |
| --- | --- | --- | --- | --- |
| `half-band-34` | 35 | Dolph-Chebyshev, 96.33 dB = 20·log₁₀ 2¹⁶ | 0.04 / 0.06 | 0.4 |
| `half-band-64` | 63 | Dolph-Chebyshev, 120.41 dB = 20·log₁₀ 2²⁰ | 0.04 / 0.07 | 0.5 |
| `half-band-128` | 127 | Dolph-Chebyshev, 144.49 dB = 20·log₁₀ 2²⁴ | 0.04 / 0.07 | 0.5 |
| `half-band-256` | 255 | Dolph-Chebyshev, 192.66 dB = 20·log₁₀ 2³² | 0.04 / 0.07 | 0.6 |
| `half-band-248` | 255 | Kaiser, beta 21.98 | 0.06 / 0.21 | 0.7 |

So four of them are as deep as a word of 16, 20, 24 or 32 bits, and the two longest have the same length and different windows. The number in a name is close to the length, not equal to it.

**A Dolph-Chebyshev window has equal lobes.** The images therefore stay at one level instead of falling with the frequency: from 88.2 kHz sources −109, −134 and −159 dB for the three shorter ones.
For the least images take `half-band-248`: its Kaiser window falls all the way.

**The source samples and the level.** An upsampler by 16 is 16 short filters in turn, and one of them returns the source samples: a single 1. The sums of the others differ from 1 by about the window's depth, so a constant input leaves faint tones at the source rate and its multiples, the strongest −111 dB with `half-band-34`, −136, −160 and −209 dB with `-64`, `-128` and `-256`, −237 dB with `-248`.
Dividing each of the 16 by its own sum takes that tone away, but raises the images of tones by up to 5 dB (`-128` and `-256`) ([`half_band_choice.py`](../../host/engine/crates/dsp-short/design/half_band_choice.py)). Music has no constant to speak of, so all but the source samples share one gain.

**Other windows.** Beside a Kaiser window of the same length a Slepian (prolate) one moves the −0.1 dB point up by 3 to 34 Hz and costs 0.2 to 2.4 dB of images: no gain. Equal-ripple half-bands would be 3 to 7 % shorter but need an iterative design for each ratio.

**Downwards** the cut lies at the new Nyquist frequency, so sound just above it folds back just below it. From 48 to 44.1 kHz a tone at 23.9 kHz comes through at −22 dB with `half-band-34`, −41 dB with `-64`, −145 dB with `-128`, −210 dB or less with the longest two. Use 128 or longer for going down.

**Where 20 kHz happens to fall.** `half-band-34` reads −25 dB of images from 44.1 and −110 dB from 96 kHz with the same curve. Image figures of two filters compare only at the same source rate.

**On music** the images are weaker than the figure for the worst tone. With equal power per octave from 20 Hz to 20 kHz, all power above 22.05 kHz together is −52, −78, −153, −203 and −227 dB for `-34`, `-64`, `-128`, `-256` and `-248`, −86 dB for `least-ringing-44`, −72 dB for `lanczos-47`, −74 dB for `early-fall-52`, −20 and −24 dB for the interpolators.

## A Lanczos window

`lanczos-47` is the shortest description of a published filter on these pages:

    h(t) = sinc(46/47 · t) · sinc(2t / 47),   |t| ≤ 23.5 samples of the source

The second factor is the main lobe of a wider sinc and ends at zero with a kink, a *Lanczos window*. The published minimum-ringing filter shows it in three ways:

- **Its side lobes**: −38.6, −46.5, −52.1, −56.3, −59.8, −62.6, −65.2, −67.3 dB in print, and −38.5, −46.5, −52.0, −56.3, −59.7, −62.6, −65.1, −67.3 dB here. Windows that end more smoothly fall faster, windows that end with a step more slowly.
- **Its first ripple** is as large in the pass band (+0.10 dB) as in the stop band (−38.6 dB), as with any windowed sinc and unlike an optimised filter.
- **Its edges** at four source rates, sixteen numbers, then follow from two: solved for, the length is 47.0 samples and the cut 0.97872. We took 46/47 = 0.978723.

The decay is met within 0.04 dB rms, 0.07 dB at most, and in minimum phase within 0.05 to 0.19 dB, with every printed delay within 0.5 µs. `early-fall-52` is the result of an optimisation with the same edge. It has 0.12 instead of 0.14 dB of ripple, its strongest image is 1 to 5 dB weaker and those far up 28 dB and more; `lanczos-47` is 5 samples shorter.

**Tried on the way**: sums of cosines over 45 to 50 samples (their ends are flat, so the lobes fall too fast), Hann, Hamming, Blackman and Nuttall windows, powers of cosine, parabola and Gauss. A Gaussian less its end value comes closest of these; it misses the published fall by 2 dB rms.

## The two ringing designs

Both write the kernel as `h(t) = Σ a_k cos(πkt/W)` for |t| ≤ W source samples. Amplitude `a_k` is the response at frequency k/2W of the source rate, up to a factor W, and the response in between is a sum of shifted sincs. Everything one may want to limit is linear in the amplitudes.

**`least-ringing-44`** minimises ∫t²h² (a convex quadratic problem, solved by `qp.py`) under these limits:

- within ±0.0009 dB up to a quarter of the source rate, ±0.043 dB at 20 kHz from 44.1 kHz, and not 0.1 dB down before 20.45 kHz;
- images: 60 dB at 24.1 kHz, 72 dB from a 48 kHz source, 95 dB from 88.2 kHz, 110 dB far out;
- the kernel and its second derivative end at zero, so the far images fall fast.

44 samples is the shortest even length that can meet them; 42 would need every limit relaxed by 17 %. With 13 dB at Nyquist asked for too, 48 samples are not enough even with images 10 dB worse; 52 are. A frequency grid ten times finer shows the limits exceeded by 0.5 % at most, 0.04 dB in the images.

*What it gains.* A Kaiser-windowed sinc of the same length and the same spread has images at −44 instead of −60 dB. The nearest one, beta 5.6, comes within 2 dB on images, has less ripple and 0.3 kHz more treble, but rings 0.42 instead of 0.38 ms above −60 dB.
Weighting with t⁴ instead of t² changes nothing visible. The spread itself (0.0202 ms) hardly moves between any of these: the bandwidth fixes most of it.

**`early-fall-52`** minimises the largest pass-band error, weighted by an envelope, by linear programming, under a mask:

- 13 to 14.4 dB down at Nyquist, −3 dB at 0.4813 of the source rate;
- images at least 47.5, 60 and 79 dB down where those of 44.1, 48 and 88.2 kHz sources begin, then falling to 2e-9;
- a small positive floor below the slope, so that the response does not cross zero.

| Length | −3 dB at (of the source rate) | Weighted error, 1 = as the envelope |
| --- | --- | --- |
| 48 | 0.4800 | 1.81 |
| 50 | 0.4800 | 0.90 |
| 50 | 0.4805 | 1.24 |
| 52 | 0.4805 | 0.60 |
| **52** | **0.4813** | **1.07** |

It lies up to 35 Hz below the published curve at the top (−0.1 dB at 96 kHz) and beats it in ripple, images and the point where −100 dB is reached.

Neither keeps the source samples exactly. `least-ringing-44` moves them by −71 dB on music and −48 dB on white noise; in `early-fall-52` the old sample has a weight of 0.979 and its neighbours up to 0.021. The two `-min` replace them, as the phase differs.

## Two ways to minimum phase

**The usual way**: logarithm of the response, transform, fold, transform back. It needs a response that is never zero. `least-ringing-44` crosses zero hundreds of times. Forced through anyway, its tone is wrong by 1e-7 even with a transform of a million points.

**Without a transform.** With M = W × ratio, the response of the taps at angle w is, exactly,

    H(w) = sin(Mw) · sin(w) · Σ (−1)^k a_k / (cos w_k − cos w),   w_k = πk/M

Most of its zeros are those of sin(Mw). They lie on the unit circle, where a zero is minimum phase already. The others are the zeros of the sum. With y = (2M/π · sin(w/2))² it becomes Σ c_k y_k/(y − y_k) over k ≥ 1, with c_k = (−1)^k a_k, because the kernel ends at zero (Σ c_k = 0). For 29 waves that is 28 fractions and 27 zeros at any ratio.
Six are real and on the circle. The other 21 stand for a pair each, one inside and one outside. Replacing the outside one by its mirror image multiplies the response by a number of size 1; since the taps are 29 waves on 2M points, it is enough to turn the 29 phases.

We checked this with exact integer arithmetic on the finished taps: the square of the response changes by less than 8e-13 at every frequency for ratios 2, 4, 16 and 64. Counting zeros gives 21 outside the circle before and none after.

**Why not for both.** We tried it on `early-fall-52` too. Its 89 waves leave 87 zeros, and the last amplitudes are ten million times smaller than the first, so the sum loses most of its digits where the last zeros lie. The root finder settled at most ratios and failed at some, 512 among them,
by a wide margin and without a warning. Starting it from better places moved the failures to other ratios. So that kernel takes the usual way, for which it was made: its response goes down to −1.3e-10 and is lifted by 5e-10 (−186 dB). A transform of 32 times the length brings the error to 1e-13; 16 times leaves 6e-11.
Both ways were then run at every ratio from 2 to 260 and every 17th to 2048: the tone of each `-min` agrees with its linear twin within 1e-13. `least-ringing-44-min` was tried at every ratio to 2048.

A blend of the two phases is possible by moving only some of the 21 zeros. Not built yet.

## Interpolators

The atlas prints −0.1 dB, −3 dB and last-lobe frequencies for two filters it calls polynomials of 2 and 4 samples.

- **2 samples**: half a cosine gives all of them at four source rates within 1 Hz. The nearest simple polynomials, 3t² − 2t³ and its sister of degree 5, miss −3 dB by 155 and 727 Hz. A polynomial of degree 11 reaches the same curve.
- **4 samples**: Keys' cubic with a = −1/2 does the same.
- An unrelated published test agrees: a tone at a quarter of the source rate comes out at +1.59 and +2.46 dB; printed +1.59 and +2.47.

What else is possible with so few samples:

| | −3 dB, kHz | Image of a 20 kHz tone | Image of a 1 kHz tone |
| --- | --- | --- | --- |
| half a cosine (`crossfade-2`) | 15.9 | −7.3 dB | −42 dB |
| straight line | 14.1 | −9.6 | −65 |
| cubic, a = −0.5 (`cubic-4`) | 17.8 | −8.3 | −92 |
| cubic, a = −0.647 | 18.2 | −8.5 | −53 |
| Lagrange cubic | 17.0 | −9.7 | −114 |

A cubic with a = −0.647 has the lowest figure for the worst tone at 88.2 kHz (−35 instead of −27 dB) and higher images of a 1 kHz tone. The straight line and the Lagrange cubic have weaker images of a 20 kHz tone and less treble.
The "−100 dB from" figure printed for such filters, near 345 kHz, is their last lobe before the end of the scale. They have no stop band.

## Numbers and safety

- The taps agree with 40- to 60-digit arithmetic within 5.4e-16 of the peak (linear) and 2.4e-12 (`least-ringing-44-min`).
- Largest output for the worst input within ±1: +7.4, +8.5, +9.7, +10.6, +10.6 dB for the half-bands, +8.5 dB for both linear shaped filters, +10.0 and +9.4 dB for the `-min`, 0 and +1.9 dB for the interpolators.
- A table is limited to 2^24 taps (128 MB); beyond that a design is refused. Only the half-bands' single stage gets near it, and they run in two.

## Defects found and fixed

- The root finder gives a silently wrong filter for a kernel with many small amplitudes (above). `least-ringing-44-min` was never affected.
- `design` for a source of 1 Hz tried to reserve a terabyte. It is now refused.
- In one stage 48 kHz to 98.3 MHz was up to six times slower than the music for the 52-sample pair. The half-bands therefore run in stages.

## Open

- An equal-ripple half-band with a formula instead of an iteration.
- The quadratic design with a floor below the slope, which would give `least-ringing-44` a safe logarithm, or with 13 dB at Nyquist and 52 samples, to see how much of the difference between the two pairs is the aim and how much the limits.
- Listening comparisons, at equal loudness and blind: [how](../research/dsp/05-psychoacoustics-audibility/listening-test-methodology.md).
