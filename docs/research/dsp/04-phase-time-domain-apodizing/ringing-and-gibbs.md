# Ringing: where it comes from, its frequency, envelope and duration, Gibbs, and what a recording already contains

**Summary.** A low-pass filter's ringing is a tone at the centre of its transition band whose envelope is the
inverse Fourier transform of the transition's shape divided by πt: the transition band, not the tap count, sets it
(length only follows from the transition). Every linear-phase audio low-pass overshoots a step by ≈ 8.9 % (Gibbs),
whatever its length or window; minimum phase moves that to ≈ 22 % after the edge. Ringing appears in the output only
in proportion to the signal's own energy inside the transition band; a 44.1k recording usually has that energy,
because its ADC's decimation filter left its own ring and often an alias band there. The two million-tap filters our chain
uses, as measured from outside: HQPlayer's sinc-Mx rings at 21.02 kHz, above −100 dB for 160 ms before the peak; sinc-Ll
rings at 22.05 kHz, above −100 dB for 410 ms; any such sinc puts −13.1 dB of its energy before
the main lobe. Measured on a local library: 90 % of 164 tracks have signal at 21.0 kHz, a median 55 dB below their 1 kHz
density.

**Contents**
1. The product theorem: ring frequency and envelope from the transition shape
2. Envelope laws, worked numbers
3. Two-frequency beating in the far tail (Craven's Adobe observation explained)
4. The Gibbs phenomenon, properly, and step overshoot of real designs
5. Why ringing only appears when the signal has energy at the band edge
6. What real recordings contain near Nyquist
7. The million-tap filters sinc-Mx and sinc-Ll, as measured from outside
8. A recording through sinc-Mx: whose ringing do you hear?
9. Consequences and experiments

Scripts: `scripts/ringing_theory.py`, `tail_and_shape.py`, `overshoot_bounds.py`, `gibbs_cures.py`, `library_census.py` (each with `.out`). The [engineering page on windowed sincs](../../engineering/windowed-sinc.md) already has
the ringing-extent table for three Kaiser designs and the −13 dB pre-lobe energy remark; here that is explained and
extended.

---

## 1. The product theorem (established theory; the derivation is standard and short)

Let the ideal low-pass `rect(f/2f_c)` be smoothed by a unit-area kernel `g(f)` whose width `Δ` is the transition
band: `H(f) = rect(f/2f_c) * g(f)`. Then

```
h(t) = 2 f_c sinc(2 f_c t) · G(t),        G = F^{-1}{g},  G(0) = 1,  sinc(x) = sin(πx)/(πx)
     = sin(2π f_c t)/(π t) · G(t)
```

so the response is a **carrier at f_c, the centre of the transition band**, with **envelope |G(t)|/(π t)**, relative to
the peak `|G(t)|/(2π f_c t)`. For a windowed-sinc design this is literal: `G` is the window and `g` its spectrum.
Three consequences:

- **The ring frequency is the transition centre**, not the stopband edge or Nyquist: a filter with transition
  20-22.05 kHz rings at about 21.0 kHz; HQPlayer's sinc-Mx at its cutoff, 21.02 kHz; sinc-Ll at 22.05 kHz (§7).
- **The duration is set by the width of g**, i.e. by the transition width Δ: `G(t)` falls off on a time scale of
  order `1/Δ`. A Kaiser design needs `N ≈ D(A)·fs/Δ` taps with `D(A) = (A − 7.95)/14.36` [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)], so a long
  filter is long *because* its transition is narrow. "The longer the filter, the longer it rings" [laako-as-quote] is
  true only through that link: the same million taps with a 2 kHz transition would carry only a few milliseconds of
  non-negligible coefficients.
- **The level near the main lobe is independent of the transition**: as long as `G ≈ 1`, the envelope is the bare
  sinc's `1/(2π f_c t)`: −42.4 dB at 1 ms, −62.4 dB at 10 ms for f_c = 21 kHz. This is why every long design and the
  engineering page's table has the same −13 dB of energy before the main lobe: that energy is the sinc's, fixed by `f_c`.

## 2. Envelope laws (computed here, `ringing_theory.out`)

Same 10-90 % transition width W = 2050 Hz (as a 20-22.05 kHz design) and f_c = 21,025 Hz; upper envelope relative to
the peak:

| t before/after peak | 0.25 ms | 0.5 ms | 1 ms | 2 ms | 3 ms | 5 ms | 10 ms | law |
|---|---|---|---|---|---|---|---|---|
| bare sinc (no window) | −30.4 | −36.4 | −42.4 | −48.4 | −52.0 | −56.4 | −62.4 dB | 1/t |
| linear-ramp transition (D = 2562 Hz) | −36.5 | −48.5 | −60.5 | −72.6 | −79.6 | −88.5 | −100.5 | 1/t^2 |
| raised-cosine transition (D = 3473 Hz) | −36.5 | −57.3 | −75.9 | −94.1 | −104.7 | −118.0 | −136.1 | 1/t^3 |
| Gaussian (erf) transition (σ = 800 Hz) | −37.2 | −63.8 | −152 | −487 | ... | | | exp(−2π²σ²t²)/t |

The general rule is the Fourier smoothness rule: if the transition `T(f)` has `k` continuous derivatives, the tail
decays like `t^{−(k+2)}` (the envelope is `G(t)/t`; a ramp has k = 0 and falls as `t^{−2}`, as in the table); an analytic (Gaussian, or prolate/Kaiser to good approximation) transition gives a tail that
decays faster than any power, until the truncation of the window takes over. Kaiser and Gaussian transitions are the
"quiet" ones; designs whose target is drawn with corners (frequency sampling of a ramp) have algebraic tails.

**Parks-McClellan filters do not** (corrected; the text used to class them with the ramps). An equiripple
response is a trigonometric polynomial with a smooth transition. Computed for 20-22.05 kHz at 88.2k
(`tail_and_shape.out` §1), dB re peak:

| | 0.25 ms | 0.5 | 0.75 | 1.0 | 1.2 | 1.5 | 1.7 ms | last tap | tail tone |
|---|---|---|---|---|---|---|---|---|---|
| Kaiser, 337 taps, 119.5 dB | −31 | −40 | −48 | −58 | −67 | −86 | −102 | −146 | 21,025 Hz |
| Parks-McClellan, equal ripple, 311 taps, 116.5 dB | −31 | −41 | −49 | −59 | −68 | −89 | −109 | −129 | 21,025 Hz |
| Parks-McClellan, ±0.01 dB / 121 dB, 225 taps | −32 | −43 | −52 | −65 | −67 | (ends) | | **−92** | 20,604 Hz |

With equal ripple the two tails are the same and carry one tone. What is particular to an equiripple design is its *end*: isolated end
taps that carry the passband ripple's echo (`passband-ripple-echoes.md`), large when the stopband is weighted.
(Gaussian and prolate shapes are treated in `gaussian-and-time-frequency-optimal.md`.)

## 3. Two-frequency beating (derivation, plus computation)

For a linear-ramp transition of width D, `sinc(2f_c t)·sinc(D t) = [cos 2π(f_c − D/2)t − cos 2π(f_c + D/2)t] /
(2π² f_c D t²)`: for `t ≫ 1/D` the tail is the **sum of two tones at the two band edges**, which beat at D. Computed
for a 21.5-22.05 kHz ramp: the pre-tail 20-30 ms early has its two strongest spectral peaks at 21,500 and 22,050 Hz,
while within `t < 1/D` (1.8 ms) the carrier is the centre, 21,775 Hz; a Kaiser design with the same edges shows a
single peak at 21,775 Hz (`ringing_theory.out`). So a pre-ring's spectrum fingerprints the transition's shape as well as its location (an idea for detection,
§9).

## 4. The Gibbs phenomenon, properly

**History (secondary).** Wilbraham (1848, Cambridge and Dublin Math. J. 3:198-201) first described the overshoot of a
truncated Fourier series at a jump; the paper went unnoticed. A 1898 *Nature* correspondence prompted by Michelson's
harmonic analyser led Gibbs to a note (1898) and a correction describing the overshoot (Nature 59:606, 1899); Bôcher
(1906) analysed it and coined the name; Hewitt & Hewitt (1979, Arch. Hist. Exact Sci. 21:129-160) is the history.
The constant `∫_0^π sin t / t dt = π/2 + π·0.089489872236…` is the Wilbraham-Gibbs constant [wiki-gibbs, offline
Wikipedia dump 2026-06, background only].

**Statement.** The partial sums of the Fourier series of a unit jump, equivalently the step response of an ideal
(rectangular) low-pass truncated in time *or* the ideal low-pass itself, overshoot by

```
(1/π) Si(π) − 1/2 = 0.089490  of the jump     (Si(x) = ∫_0^x sin(u)/u du)
```

computed here: peak 1.089490 (+0.744 dB) at `t = 1/(2f_c)` after the edge, then 0.951412, and symmetrically a
−0.0895 undershoot before the edge for linear phase. The overshoot does **not** shrink as N grows; only its width
does (it moves closer to the edge, `1/(2f_c)`). It is a property of a band limit with a sharp edge, not of a
finite length.

**Step response of real designs** (computed, 705.6k, `ringing_theory.out`):

| Design (44.1k source) | overshoot after edge | undershoot before edge | 10-90 % rise |
|---|---|---|---|
| ideal sinc, rectangular truncation | 8.97 % | 8.97 % | 19.8 µs |
| Kaiser 120 dB, 20.0-22.05 kHz | 8.94 % | 8.94 % | 19.8 µs |
| Kaiser 120 dB, 21.0-22.05 kHz | 8.96 % | 8.96 % | 19.8 µs |
| half-band 20.0-24.1 kHz | 8.88 % | 8.88 % | 19.8 µs |
| apodizing 18.5-22.05 kHz | 8.93 % | 8.93 % | 22.7 µs |
| slow 15.7-28.2 kHz (ESS-like) | 8.52 % | 8.52 % | 19.8 µs |
| very slow 10-40 kHz | 6.95 % | 6.95 % | 17.0 µs |
| any of the above, **minimum phase** | **21.0-22.7 %** | 0 | 28-37 µs |
| Gaussian, −3 dB at 20 kHz | 0 | 0 | 17.0 µs |

Reading: (1) the step overshoot of a linear-phase low-pass stays near the Gibbs value unless the transition is a
large fraction of `f_c`; "slow" filters shorten the ringing but barely reduce the first overshoot; (2) **minimum phase
more than doubles the overshoot**, because all of the band-edge energy arrives in phase after the edge; (3) a filter whose impulse response is non-negative (Gaussian, B-spline, any filter with `h ≥ 0`) has no overshoot at
all, and such a filter cannot be sharp: how blunt it must be is computed below. The rise time of every 44.1k design is
~20 µs, set by the bandwidth (a first-order 20 kHz system rises in 17.5 µs); minimum phase lengthens it to ~37 µs by
dispersing the top octave. Overshoot is also why reconstruction creates inter-sample overs (the [engineering page on headroom](../../engineering/headroom-and-true-peak.md):
a sampled full-scale square wave reconstructs to +2.16 dB); that subject is topic 11's.

**What "no overshoot" costs, exactly.** `h ≥ 0` is necessary and sufficient for the output to stay inside the input's
range for *every* input (if h is negative somewhere, an input that follows the sign of h overshoots). For a step alone
it is sufficient but not necessary. A non-negative kernel obeys a hard limit: if it passes nothing at or above W, then

```
|H(f)| ≤ H(0) · cos( π / (⌈W/f⌉ + 1) )
```

Proof: with h ≥ 0, the numbers H(0), H(f), H(2f), … are the Fourier coefficients of a non-negative measure on a circle;
those from ⌈W/f⌉ on are zero; and Fejér's inequality bounds the first coefficient of a non-negative trigonometric
polynomial of degree n by cos(π/(n+2)). The result is Boas & Kac's (1945) [boas-kac1945 via kolountzakis-revesz2006,
Corollaries 4.1-4.3]; I did not find it applied to audio filters. For W = 22.05 kHz, checked by linear programming
(`overshoot_bounds.out` §1; 1,025 taps at 352.8k):

| f | 1 kHz | 2 | 5 | 7 | 10 | 11.025 and above |
|---|---|---|---|---|---|---|
| best possible gain (bound) | −0.075 dB | −0.26 | −1.25 | −1.84 | −3.01 | **−6.02 dB** |
| found by linear programming | −0.080 dB | −0.30 | −1.24 | −1.83 | −2.99 | −6.02 |

(Craven argued the same informally in 2004: a positive impulse response has a positive second moment, so its response must curve downwards from dc. He
found no such filter good enough even at 192k sampling, and gives a Gaussian's price: −0.5 dB at 20 kHz means −90 dB only at 268 kHz [craven2004 §1.6]. The bound makes that
exact: with images removed at 96 kHz (192k sampling) the best possible gain at 20 kHz is −1.25 dB, and −0.5 dB at 20 kHz needs a stopband above 160 kHz.)

(The program may exceed the bound by a few hundredths of a dB because a sampled kernel has images. Each column is a
different kernel: no single one reaches them all.) So **any 44.1k reconstruction that never overshoots and removes its images is at
least 6 dB down over the whole top octave.** NOS and spline filters escape the droop only by letting images through.

Allowing some overshoot buys passband back. Smallest possible step overshoot of a linear-phase filter, flat within
±0.1 dB to f_p and −80 dB from f_s (linear programming, 181 taps at 176.4k, `overshoot_bounds.out` §2):

| f_s \ f_p | 2 kHz | 5 | 10 | 15 | 18 | 20 kHz |
|---|---|---|---|---|---|---|
| 22.05 kHz | 0 % | 0.8 | 2.8 | 5.9 | 8.5 | (needs more taps) |
| 24.1 kHz | 0 | 0.6 | 2.5 | 5.1 | 7.4 | 7.8 |
| 28.2 kHz | 0 | 0.4 | 1.7 | 3.1 | 5.0 | 6.1 |
| 40 kHz | 0 | 0 | 0.7 | 1.5 | 2.2 | 2.4 |

A 44.1k filter flat to 20 kHz cannot get much below 8 %, whatever its design; a 96k one can be at 2.4 %. Designing under a step-response limit by
linear programming goes back to Rabiner (1972): his 25-tap low-pass, with a constraint on the step response, brings the
step's ripple from 0.12 to 0.03 of the step while the frequency-domain ripple rises from 0.06 / 0.00237 (pass / stop)
to 0.145 / 0.00582 [rabiner1972, step-response section read]. The same trade as in the table, 50 years earlier.

**The classical cures of Gibbs, as audio filters** (`gibbs_cures.out` §1). Mathematics cures the overshoot by tapering the Fourier
coefficients (Fejér, Lanczos's sigma factors and others). Used as reconstruction filters that end at 22.05 kHz, they are tone controls:

| Taper, zero above 22.05 kHz | step overshoot | gain at 10 / 15 / 20 kHz | ring > −60 / > −100 dB, each side | tail |
|---|---|---|---|---|
| none (ideal low-pass) | 8.94 % | 0 / 0 / 0 dB | 7.2 / 743 ms | 1/t |
| Lanczos sigma | 1.19 % | −3.2 / −8.1 / −19.9 dB | 0.30 / 2.97 ms | 1/t² |
| Lanczos sigma squared | 0.19 % | −6.3 / −16.1 / −39.8 dB | 0.11 / 0.54 ms | 1/t³ |
| Hann over the whole band | 0.63 % | −4.8 / −12.7 / −33.5 dB | 0.15 / 0.71 ms | 1/t³ |
| Fejér (Cesàro) | **0** | −5.3 / −9.9 / −20.6 dB | 0.44 / 4.56 ms | 1/t² |
| cubic (Jackson) | **0** | −9.8 / −23.7 / −55.9 dB | 0.15 / 0.50 ms | 1/t⁴ |
| flat to 15 kHz, then linear | 8.35 % | 0 / 0 / −10.7 dB | 0.53 / 6.17 ms | 1/t² |
| flat to 20 kHz, then linear | 8.91 % | 0 / 0 / 0 dB | 0.85 / 10.5 ms | 1/t² |

Any taper that leaves the audio band alone leaves the overshoot alone too. (Lanczos's *window* is a different thing: the
same function applied in time, over the kernel's length, not in frequency.)

There is also a cure without a taper: Gottlieb and Shu showed that the band-limited samples of a function that is smooth *between*
jumps still determine it to full accuracy, by re-expanding each smooth piece in Gegenbauer polynomials [gottlieb2011]. It needs the exact
place of every jump and is, in the review's own words, "not robust" to rounding. Music has no such model, and the "true" jump it
would restore lies above the band the recording was limited to. We see no use for it in an upsampler (judgement).

## 5. Ringing only appears when the signal has energy at the band edge (theorem and numbers)

**Statement (established, elementary).** `Y(f) = H(f)·X(f)`. If `X(f) = 0` on a set B, the output does not depend on
`H` over B. So if a signal has no energy in a filter's transition band, any two filters that agree on the rest of the
spectrum give identical outputs, and the output's "ringing" is whatever the signal already contained: the filter's own
impulse response never appears. In particular a long filter's pre-ringing is invisible on a signal that is already
band-limited below its transition.

**With energy present (derivation).** Write `h = h_s + r`, `r(t) = sin(2π f_c t)G(t)/(πt)` restricted to the tail.
For an input whose spectrum is smooth over the transition width Δ around `f_c`, the tail of the output is
approximately `|X(f_c)|·|G(t)|/(π t)` times a tone at `f_c` with the phase of `X(f_c)`: **the pre-ring of a transient
scales with the transient's spectral density at the filter's band edge**, not with its peak level. A click whose
spectrum is 40 dB down at 21 kHz relative to its broadband level produces a pre-ring 40 dB lower than the filter's
impulse-response plot suggests. The impulse-response plots used in reviews (a single full-scale sample, flat
spectrum to Nyquist) are therefore a severe case, because a single-sample impulse has as much energy at 21 kHz as at
1 kHz. They are not the worst case: a signal whose spectrum *rises* to the band edge rings longer relative to its own peak.
Computed for a 21.0-22.05 kHz filter (`tail_and_shape.out` §3), pre-ring above −60 / −80 dB: single sample 1.76 / 2.59
ms; first difference 2.01 / 2.75; an 8-cycle 20 kHz burst 2.45 / 3.06; a two-sample average (zero at 22.05 kHz) 0.48 /
1.60; a smooth pulse 5 samples wide 0.30 / 0.34 ms. (The burst itself lasts about ±0.2 ms; taking that off, it is still
longer than the single sample.) Music falls towards 20 kHz, so it lies on the low side; §6 has the measured fall.

`X(f_c)` here means X averaged over a band of about 1/t round f_c when looking t before the peak: ±500 Hz at 1 ms, ±5 Hz
only at 100 ms.

**Computed demonstration**: a 44.1k "recording" of a click, made with four
different ADC decimation filters, then upsampled with a million-tap sinc cutting at 21.02 kHz:

| ADC filter that made the recording | its gain at 21.025 kHz | ring of the ADC alone above −100 dB | whose ring the output carries |
|---|---|---|---|
| half-band 20-24.1 kHz (chip style, −6 dB at 22.05k) | −0.5 dB | 0.76 ms | the long filter's, at its full extent |
| sharp 20-22.05 kHz, 120 dB | −6.0 dB | 1.68 ms | the long filter's, a little shorter |
| narrow 21.5-22.05 kHz (Audition-like) | 0.0 dB | 5.75 ms | the long filter's, at its full extent |
| already apodized upstream, 19.5-20.9 kHz | −134 dB | 2.41 ms | the recording's own |

With the first three recordings the output's ringing is the long filter's own (21.02 kHz throughout);
with the fourth it is the recording's own (frequency 20.2-21.0
kHz, the ADC's transition), and the long filter adds nothing measurable.

## 6. What real recordings contain near Nyquist

**Measured here on a local library** (`library_census.out`; read-only, aggregates only). 164 tracks at 44.1 kHz from 56
folders, picked at random, at most three per folder, 90 s from the middle of each, left channel. No published survey was
found, so this is one library, not "commercial recordings" in general.

| Band | density relative to the track's own density at 1 kHz: percentiles 5 / 25 / **50** / 75 / 95 |
|---|---|
| 16-17 kHz | −60 / −42 / **−36** / −31 / −23 dB |
| 19-20 kHz | −67 / −51 / **−44** / −37 / −25 dB |
| 20-21 kHz | −69 / −56 / **−48** / −41 / −29 dB |
| 21.0-21.06 kHz (where sinc-Mx cuts) | −81 / −66 / **−55** / −46 / −32 dB |
| 21.95-22.05 kHz (Nyquist) | −88 / −73 / **−62** / −53 / −41 dB |

- **Most files are occupied to Nyquist.** 80 % of the tracks are more than 10 dB above the dither of their own word length at
  21.95-22.05 kHz, and 90 % at 21.0 kHz. 70 % show no edge as steep as 20 dB per kHz anywhere below 22.0 kHz: the spectrum of a
  half-band converter, or of a mastering stage that filled the band afterwards; the spectrum alone cannot say which.
- **About a quarter have a sharp edge at 20.5-21.5 kHz** (13 % at 20.5-21.0, 10 % at 21.0-21.5): the mark of a sharp
  sample-rate converter or an already apodized file. An edge within 500 Hz of Nyquist was found in 0.6 %.
- **No track looked like decoded lossy audio** by topic 12's test (a cliff over 40 dB at or below 20.5 kHz), though 3 % have
  an edge below 19 kHz.
- The loudest 93 ms block at 21 kHz is a median 54 dB below the loudest block at 1 kHz, so the figures above are not an
  effect of averaging over quiet passages.

What others say about it:

- **dCS (vendor):** their own 904 ADC's 44.1k Filter 1 reaches only 20 dB attenuation at Nyquist and is "around 100
  taps long"; most ADCs use symmetrical (linear-phase) filters, so "all digital recordings will include ringing from
  the filters, even before they reach the DAC"; between the ADC's transition and Nyquist lies an "area of uncertainty"
  where signal and alias cannot be told apart [dcs-wp].
- **Laako (designer statement):** "all A/D converters producing such content oversampled using digital decimation
  filters ... This results in ringing already built into your music content from the start" [laako-as-quote].
  HQPlayer's "Apod" counter counts "detected errors that originate from the recording ADC or mastering tools" and
  recommends an apodizing filter when it exceeds 10 per track [hqp-manual-631 §2.6, §4.6]; one forum user found
  "hundreds or even thousands" of counts on ordinary 16/44.1 tracks [roon-abx-2023] (forum, n = 1). What the counter tests is not published.
- **ADC chip decimators** (topic 12 owns them): the common pattern is a half-band final stage with passband ~0.454 fs and
  stopband ~0.546 fs, i.e. −6 dB at fs/2, so content between fs/2 and 0.546 fs aliases into 0.454-0.5 fs (20-22.05 kHz
  at 44.1k). The DAC-side equivalents (same numbers) are tabulated in `dac-chip-filter-menus.md`.

So the realistic 44.1k input to our upsampler has, in its top 2 kHz: the ADC's own ring (at the ADC's transition
centre), possibly an alias band, possibly a mastering SRC's sharp ring, plus whatever noise or dither shaping the
mastering put there. A long reconstruction filter cutting at 21.02 kHz re-rings on whatever part of that lies within
its transition of about 10 Hz.

## 7. The million-tap filters, as measured from outside

An independent atlas measured HQPlayer's filters at its output, 44.1k → 705.6k [sautium-atlas]:

| | sinc-Mx | sinc-Ll |
|---|---|---|
| length (manual) | 65,536 taps per unit of ratio, a million at 16x | the same |
| −3 dB | 21.024 kHz | 22.049 kHz |
| attenuation at source Nyquist | ≥ 148 dB (measuring floor) | 13.0 dB |
| pre- and post-ring above −100 dB | 160 ms each | 410 ms each |
| Apod mark (manual) | Y | N |

- sinc-Mx has an extremely narrow band edge, about 9 Hz from −3 to −100 dB, placed 1 kHz
  below Nyquist. It is "apodizing" in HQPlayer's sense because it is fully attenuated at 22.05 kHz.
- sinc-Ll is centred just below Nyquist and only 13 dB down there: a
  Nyquist (half-band-like) filter, non-apodizing, as the manual's "N" says.

**Against the bare sinc.** The envelope `1/(2π f_c t)` is −42.4 dB at 1 ms, −62.4 dB at 10 ms and −82.4 dB at 100 ms, and the energy
before the main lobe is −13.1 dB of the total. A filter whose transition is 10 Hz wide follows that envelope for tens of
milliseconds; only then does its window take over (§2). Laako's estimate
for a million-tap linear-phase filter at 705.6k, "almost a second of pre-ringing" (half of it before the peak, 0.71
s) [laako-as-quote], is the *support*; the measured pre-ring of sinc-Mx above −100 dB lasts 0.16 s.

## 8. A recording through sinc-Mx: whose ringing do you hear?

Combining §5-7: a 44.1k recording whose ADC passes 21 kHz (the half-band chip ADC, the Audition-like SRC, or a sharp
filter centred at 21 kHz) feeds sinc-Mx a non-zero `X(21.02 kHz)`, and the output carries sinc-Mx's 21.02 kHz ring
with the kernel's own extent (−100 dB for 160 ms) scaled by the spectral density there. The ADC's own ring (at its
transition centre, 21-22 kHz, lasting 1-6 ms) is removed only for the part above its edge. **sinc-Mx therefore
replaces a short ADC ring with a long, narrow-band one at a frequency 1 kHz lower.** That is the opposite of
Craven's apodizing intent, which replaces a long ring with a short one (`apodizing.md`). Whether a −100 dB, 21 kHz,
160-ms pre-tone matters to a listener is topic 05's question; what can be said here is that its level relative to the transient is the recording's spectral density round 21.02 kHz
(within about 1/t of it at lag t; §5) relative to its broadband level.

**How much there is to excite it** (§6, 164 tracks of one library): 90 % of the tracks have signal at 21.0 kHz, in the median 55 dB below their own density at 1 kHz. How high the ring itself
stands in music is not shown here: filter a library with a long filter from [`docs/dsp/long-sinc.md`](../../../dsp/long-sinc.md) and with a wider one, and look at the difference before the transients (§9, C).

## 9. Consequences and experiments

1. **Specify ringing by the transition (centre, width, shape), not by the tap count.** The ring frequency is the
   centre, the duration ~ 1/Δ times a window-dependent factor, the tail law the transition's smoothness.
2. **Use smooth transitions** (Kaiser/DPSS, Gaussian-like) where the tail matters; avoid designs drawn with corners (frequency sampling of a ramp: algebraic tails that beat at the edges),
   and check an equiripple design's end taps for ripple echoes.
3. **Measure real inputs, not single-sample impulses**: the meaningful number is the ratio of the output's band-edge
   tone to the transient, which needs the recording's spectral density at the filter's transition (an analysis script
   over a test library, below).
4. **Experiment A (library survey): done for one library** (§6, `scripts/library_census.py`). It turns §8 from "can" into
   "does": at 21.0 kHz 90 % of the tracks carry signal, at a median density 55 dB below 1 kHz. Still worth doing: other
   libraries, both channels, whole tracks, and a split by year of release.
5. **Experiment B (fingerprinting).** Fit a transition model (centre, width, shape: §3's beating for ramp-like
   transitions) to the pre-tails around isolated transients in a track; this identifies the ADC/SRC filter that made
   the file, the information a matched apodizer (`decision-framework.md`) needs.
6. **Experiment C (real music through both edges): open.** Compare a million-tap edge at 21.02 kHz with a wider one at the same corner, on a library. The variant
   with the edge moved below each recording's own transition needs Experiment B first.
