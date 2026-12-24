# Oversampling as reconstruction: what an upsampler computes, and what a 44.1 kHz file contains

**Summary.** Upsampling by L evaluates the file's unique bandlimited function on an L-times finer grid; zero-stuffing
followed by an ideal low-pass is exactly the orthogonal projection onto the bandlimited subspace of the fine grid, and
every real interpolation filter is an approximation of that projection. The "original waveform" it recovers is not the
acoustic signal but the output of the recording's own ADC chain: the acoustic signal projected onto the band, times
the ADC filter's response, plus whatever the ADC let alias. With a typical half-band ADC decimator the 20-22.05 kHz
part of a 44.1 kHz file is a mixture in which aliased content is only 13-16 dB below the true content for the classic
half-band decimator and 4.5-8.4 dB for several current chips (computed here),
and quad-rate ADCs may let 0.5-0.77 fs alias by design. A player can evaluate the file's function exactly; no fixed filter
can separate those components, and its choice only decides what it does with them.

## Contents
1. Upsampling as exact evaluation; zero-stuffing and images
2. The ideal interpolator as a projection; Nyquist and non-Nyquist filters in this view
3. What an interpolation filter can and cannot recover
4. "The original waveform": the ADC is part of the signal (with computed alias table)
5. Inter-sample values and true peak
6. What information is and is not in a 44.1 kHz file
7. What this means for our chain
8. Limits

---

## 1. Upsampling as exact evaluation

Let x[n] = f(nT), f ∈ PW_{π/T}. The 16× output we want is `y[m] = f(mT/L)`, L = 16 (44.1k → 705.6k, 48k → 768k).
By the cardinal series ([classical-theorem.md](classical-theorem.md) eq. 1)

```
y[m] = Σ_n x[n] · sinc(m/L - n)                                                          (1)
```

which is a discrete convolution of the **zero-stuffed** sequence `x_L[m] = x[m/L]` (m divisible by L, else 0) with
`h[m] = sinc(m/L)`. In the frequency domain, zero-stuffing compresses the spectrum: `X_L(e^{jω}) = X(e^{jωL})`, which
contains the baseband and L - 1 **images** centred on multiples of 2π/L (multiples of the old fs: 44.1k, 88.2k, ...,
661.5k). The filter `h` is the ideal low-pass with cutoff π/L and gain L; it keeps the baseband and deletes the images.
All of this is standard (the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) gives the polyphase form); the point here is that (1) is an *identity*, so the
target of an upsampler is a definite set of numbers, and the only errors are the filter's departures from h
([error-bounds.md](error-bounds.md), [time-frequency-limits.md](time-frequency-limits.md)).

## 2. The ideal interpolator as a projection

On ℓ²(ℤ) at the fine rate, let `V = { sequences whose DTFT vanishes for π/L < |ω| ≤ π }`. The ideal low-pass is the
**orthogonal projector** onto V. Zero-stuffing maps the coarse samples into ℓ², and projecting onto V gives (1/L times)
the fine samples of f. Unser frames classical sampling the same way: sampling after an ideal anti-alias filter is the
orthogonal projection of an arbitrary L² input onto the bandlimited space, "the approximation of f with minimum error"
[unser2000 §II]. In this view:

- **A Nyquist (L-th band) filter** (cutoff exactly fs/2) is an approximation of the projector onto V itself. Its
  polyphase branch 0 is a pure delay, so the original samples pass unchanged (the [engineering page on windowed sincs](../../engineering/windowed-sinc.md)). It is an
  *interpolator*: its output passes through the input samples.
- **A sub-Nyquist filter** (passband to 20 kHz, stopband from 22.05 kHz) approximates the projector onto a *smaller*
  space V' ⊂ V (band 20 kHz plus a transition). It is not an interpolator: it changes the original samples, by exactly
  the content of the file in the removed band. It is the orthogonal projection of the file's function onto the
  narrower band (in the limit of an ideal filter), which is the minimum-error approximation of that function by one of
  narrower band.
- Neither is "more correct" in the abstract. The Nyquist filter evaluates the file's function, including whatever is
  in 20-22.05 kHz; the sub-Nyquist filter evaluates a band-reduced function. Section 4 shows what is in that band.
- **Imperfect projections.** A real filter is not idempotent: applied twice it changes the signal again (its passband
  ripple squares, its transition attenuation squares). Montgomery's bench demonstration that re-filtering an already
  band-limited square wave "doesn't do anything" holds for a filter whose passband covers the signal's band
  [montgomery2013 00:19:35-00:19:50, transcript]; it fails in the transition band, where any real filter attenuates.

## 3. What an interpolation filter can and cannot recover

Can:
1. The file's bandlimited function to any accuracy, at a cost set by (M) in
   [time-frequency-limits.md](time-frequency-limits.md) and by the guard band.
2. Exact sample pass-through (Nyquist filter), and exact linear or chosen phase.
3. Compensation of a *known, invertible* linear distortion that happened before the samples: if the ADC's response
   H_adc is known and nonzero on the band, a digital correction `1/H_adc` (restricted to where |H_adc| is not small)
   undoes it. This is Unser-Aldroubi's consistent-sampling correction filter applied at the analysis side
   [unser-aldroubi1994; unser2000 §III-C]; see [generalised-sampling.md](generalised-sampling.md) §5.

Cannot:
1. Content above the original fs/2. It was either removed by the ADC or folded into the band; nothing in the samples
   marks it ([classical-theorem.md](classical-theorem.md) eq. 3).
2. Separate aliased from true content inside the band. The alias of a 23.1 kHz tone at 21.0 kHz is, as far as the
   samples know, a 21.0 kHz tone.
3. Undo the ADC filter where it is near zero (its stopband and the upper transition): division by a small |H_adc|
   amplifies noise and alias without bound.
4. Remove noise already in the file ([error-bounds.md](error-bounds.md) §4).
5. Decide between "the source was bandlimited" and "the source was not": by the converse theorem every sequence is
   consistent with a bandlimited source. Only a prior model (sparsity, FRI, a model of the instrument) can claim more
   than the band, and only with assumptions ([beyond-bandlimited.md](beyond-bandlimited.md)).

## 4. "The original waveform": the ADC is part of the signal

Model the recording as: acoustic/analogue signal s(t) → analogue prefilter → delta-sigma modulator at 64-256 fs →
digital decimation filter h_d → samples at fs. To first order (ignoring the modulator's noise, which is part of the
file's noise floor):

```
x[n] = (s * h_a * h_d)(nT)   evaluated through the aliasing formula:
X(ω) = Σ_k S(ω - 2πk/T) H_a(ω - 2πk/T) H_d(ω - 2πk/T),   |ω| < π/T                            (2)
```

The player's best possible output is the PW function with spectrum (2). If h_d were an ideal low-pass at fs/2 and h_a
flat, (2) would be the orthogonal projection of s onto PW, the minimum-energy-error approximation [unser2000 §II];
that is the precise sense in which a 44.1k file can "contain the original waveform": the part of it below fs/2, no
more. Real decimators are not ideal:

**Half-band decimators at 1× and 2× rates.** The PCM1804 (a typical 2000s-era 24/192 ADC) specifies pass-band edge
0.453 fs (±0.005 dB), stop-band edge 0.547 fs, 100 dB, group delay 37/fs [ti-pcm1804, digital filter table]. At
44.1k that is 19.98 kHz to 24.12 kHz, so the transition straddles fs/2 and the response is about -6 dB at 22.05 kHz.
Computed here (`scripts/adc_band_edge.py`, 131-tap equiripple design meeting that spec; source spectrum flat, or
falling 12 or 24 dB/octave in power):

| Output frequency | true-content gain | alias comes from | alias gain | alias/true, flat source | -12 dB/oct | -24 dB/oct |
|---|---|---|---|---|---|---|
| 19.0 kHz | -0.00 dB | 25.10 kHz | -116.4 dB | -116.4 dB | -121.2 | -126.0 |
| 20.0 kHz | -0.00 | 24.10 | -94.0 | -94.0 | -97.2 | -100.4 |
| 20.5 kHz | -0.04 | 23.60 | -46.1 | -46.1 | -48.5 | -50.9 |
| 21.0 kHz | -0.44 | 23.10 | -26.1 | -25.7 | -27.3 | -29.0 |
| 21.5 kHz | -1.94 | 22.60 | -14.0 | -12.0 | -12.9 | -13.8 |
| 22.0 kHz | -5.51 | 22.10 | -6.6 | -1.1 | -1.1 | -1.2 |
| whole 20-22.05k | | | | **-13.3** | **-14.4** | **-15.7** |

**These figures are for this one filter type.** The computation was repeated for six decimators and source slopes
from 0 to −96 dB per octave ([sampling-without-bandlimiting.md](sampling-without-bandlimiting.md) §8): the last row is
−13 to −16 dB only for a half-band with a moderate source; it is **−4.5 to −8.4 dB for the asymmetric .47/.58 and .458/.581 types of
current chips** with the same sources, −16 to −24 dB for sources falling 96 dB per octave, and below −125 dB for a
sharp SRC whose stopband starts at fs/2.

So, for the half-band: below 20 kHz the file is alias-free to about 94-126 dB; above 21 kHz it is a mixture with alias within 1-26 dB of
the true content, and the true content there is itself attenuated by up to 6 dB. A real source spectrum falls faster
than -24 dB/oct above 20 kHz for most acoustic music, and the absolute level there is usually low (dozens of dB below
the midrange), so the *absolute* alias level is low; the *ratio* in that band is what the table shows (inference from
the model; real ADCs and their decimators vary, topic 12 surveys them). **Topic 12 agrees:** from the
datasheets of the half-band chips (0.4535/0.5465 fs, exactly −6.02 dB at fs/2 by the half-band identity
`H(f) + H(F − f) = 1`) and of current asymmetric ones (Cirrus 0.47/0.58, AKM 0.458/0.581, only −1.6 to −3 dB at
fs/2), it finds the aliased 22-26 kHz content in 20-22.05 kHz 9-19 dB below the true content, the range that
contains this model's 13-16 dB (its asymmetric chips read lower here, −4.5 to −8.4 dB, because this page integrates
over 20-22.05 kHz and topic 12 over 19-22.05 kHz, and the modelled gain at fs/2 differs, −0.7 against −1.7 dB, within the same data-sheet
corners); and "no filter after the fact can separate them" (true of a fixed filter; see
[research-front.md](research-front.md) Idea 1 for the signal-adapted exceptions) [topic 12
`adc-and-decimation-chains.md` summary, §2-4]. Its point that the half-band is the cheapest filter flat to 20 kHz
with 100-120 dB at 0.5465 fs explains why this mixture is the norm, not a defect of one chip.

**Quad-rate modes alias by design.** The same ADC at 176.4/192k has pass-band to 0.375 fs (-0.005 dB), -3 dB at
0.49 fs and a stop-band edge only at **0.77 fs**, 135 dB [ti-pcm1804]. Content between 0.5 fs and 0.77 fs (96 to
148 kHz at 192k) folds into 44-96 kHz, attenuated only by the transition. A 192k file from such a converter carries
ultrasonic alias in its upper half. It is far above the audio band, but an upsampler that treats 44-96 kHz of a 192k
file as signal reproduces that alias faithfully; one that low-passes at, say, 40-50 kHz removes it (inference; the
spec is a vendor datasheet, class (c)).

**The decimator's ringing is in the file.** The ADC's own filter rings at its transition frequency on every transient.
That ringing *is* content between about 20 and 24 kHz in the file. A playback filter that passes 20-22.05 kHz
reproduces it; a playback filter whose stopband starts below the ADC's transition removes it and replaces it with its
own ringing. This is the theoretical basis of "apodizing" reconstruction filters (Craven, via the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) and the [one on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md)): it is a statement about which band the energy of the ringing lives in, derived from (2), and topic 04
owns its audibility and design (`../04-phase-time-domain-apodizing/`). The replacement ring is shorter only if the
playback transition is *wider* than the recording's: topic 04 computed that at 44.1k a 20-22.05 kHz apodizer lengthens
the ring of a half-band-ADC recording (0.76 → 1.68 ms) and helps only sharp-edged ones, while one starting at
18.4 kHz shortens all of them at −3.6 dB at 20 kHz; at 88.2k and above a 20-40 kHz apodizer shortens the chain's ring
at no in-band cost [topic 04 README item 6]. In the language of (2): the chain's spectrum is the product of the two
responses, so its ring is set by the product's transition: by whichever filter cuts first, and by how wide that
cut is (f).

**Mastering SRC.** Many 44.1k releases were made by sample-rate converting a higher-rate master; then h_d in (2) is the
SRC's filter, often with a transition entirely below 22.05 kHz and little alias. The table above is the ADC-direct
case. Which case a file is cannot be told from the samples alone, though the 20-22.05 kHz spectrum often shows it (an
SRC brickwall leaves that band empty; inference).

## 5. Inter-sample values and true peak

The PW function of a file takes values between the samples that can exceed the largest sample. For samples bounded by
1 the supremum of the reconstruction is bounded by the Lebesgue constant of the kernel: unbounded in theory for the
ideal sinc ((2/π)ln N growth, [error-bounds.md](error-bounds.md) §4), finite for any real filter (Σ|h| of its worst
branch, 2.18 = +6.8 dB for a 65,536-tap branch, the [engineering page on very long filters](../../engineering/very-long-filters.md)). Real masters reach +0.7 to +3 dBFS between samples
(the [engineering page on headroom](../../engineering/headroom-and-true-peak.md)). The sampling-theory remark is that the "true peak" is a property of the file's function, not
of the filter, once the filter is accurate; a shorter or apodizing filter reports a *different* peak because it
computes a different function (it is not the projection onto the full band).

**The worst case with a guard band, derived (e).** One classical inequality gives every
"how far above the samples" figure on this page. If f is real, bandlimited to angular frequency σ, |f| ≤ P everywhere
and f(t₀) = P, then

```
f(t) ≥ P·cos(σ(t − t₀))    for |t − t₀| ≤ π/σ                                                  (P)
```

(the comparison theorem behind Bernstein's inequality, usually credited to Duffin and Schaeffer; quoted as standard,
no original read). The nearest sample is at most T/2 from the peak, so for content of type σ = βπ/T, β < 1, some
sample is at least P·cos(βπ/2): **true peak ≤ sample peak / cos(βπ/2)**, the bound credited to Wunder and Boche 2003
via [lomont2026 §3.4] (not read). A tone at the band edge with a peak midway between samples attains (P) at that peak; its other peaks fall closer to
samples, so the sample peak of a long tone is higher and the bound needs a specially built signal. For
content to 20 kHz at 44.1k (β = 0.907) the factor is 6.9, +16.7 dB, and for content to 21 kHz (β = 0.952) +22.5 dB
(computed here from the formula). These are adversarial: the +0.7 to +3 dB of real masters is far below them.

**How a true-peak meter samples the function.** ITU-R BS.1770-5 Annex 2 meters the true peak by
oversampling at least to 192 kHz (4× at 48k) with a 48-tap, 4-phase FIR, and bounds the meter's own error by the
worst case of two oversampled points straddling a peak: under-read ≤ `20 log10 cos(π f_norm/n)`, 0.69 dB at 4×,
0.17 dB at 8×, 0.042 dB at 16× for content up to f_norm = 0.5 [itu-bs1770-5 Annex 2, table]; it also notes a peak-sample
meter can under-read a quarter-rate tone by 3 dB and transients by "several dBs". Two consequences (e): the
recommended meter's figure is itself a short-filter estimate (12 taps per phase), so its reading of content near
fs/2 can differ from a long filter's by more than the table's bound; and **the sample peak of our 705.6/768k output is
the true peak of the function our filter computes to within 0.04 dB**, so a peak check on the output stream needs no
further oversampling. That is (P) again with β = 1/16: `20 log₁₀ cos(π/32) = −0.042 dB`; it holds for the part of the
output that is band-limited to the source's fs/2, not for shaped noise added above it.

## 6. What information is and is not in a 44.1 kHz file

- **Dimensions.** Exactly 44,100 real numbers per second per channel are the coordinates of the PW function in the
  orthonormal sinc basis ([classical-theorem.md](classical-theorem.md) eq. 2). The 2WT count of a time-limited signal
  adds only a few dozen dimensions for a whole track (computed there).
- **Amplitude resolution.** Each coordinate carries the signal plus quantisation/dither noise; with TPDF dither the
  error is white noise of constant power q²/4 per sample, uncorrelated with the signal though "clearly not statistically
  independent" of it [lipshitz-vanderkooy2004 §2, Fig. 7]. *(Corrected: the text said "signal-independent"; what little information the
  dependence carries is computed in [generalised-sampling.md](generalised-sampling.md) §7.)* A capacity view (Shannon,
  `C = W log2(1 + SNR)`), my own back-of-envelope (e): W = 22.05 kHz and a 16-bit TPDF floor of about 93 dB below a
  full-scale sine give `C ≈ 22,050 × 31 ≈ 680 kbit/s`, close to the raw 705.6 kbit/s. The format is near the
  capacity of a channel with its own band and noise; nothing remains "between" the samples to be recovered.
- **Below the noise floor.** Dithered quantisation keeps information below one LSB in a statistical sense (averages,
  long tones), which is why timing and low-level tones are resolved far below the LSB-step heuristic
  ([beyond-bandlimited.md](beyond-bandlimited.md) §4).
- **Not in the file:** anything above 22.05 kHz; the identity of in-band content as "true" or "alias" (unless a signal model
  supplies it, [research-front.md](research-front.md) Idea 1); the ADC
  filter's response unless documented; the source's behaviour before the first and after the last sample.

## 7. What this means for our chain

1. The upsampler's target is exact and well defined; its quality is entirely the filter's (length, depth, transition
   placement, phase) and the arithmetic's.
2. **Transition placement is a decision about a band that holds an unknown mixture.** For ADC-direct 44.1k files the
   20-22.05 kHz band is partly alias (−13 to −16 dB integrated for a half-band ADC, −4.5 to −8.4 dB for asymmetric ones, computed). Preserving it with a million-tap Nyquist
   filter is faithfulness to the file, not to the performance. Yet in MSE against the acoustic signal, keeping the
   band is 11-13 dB better over 19-22.05 kHz than cutting it, and the best linear (Wiener) compromise adds only
   0.4-1.8 dB (computed for five ADC-type filters, [sampling-without-bandlimiting.md](sampling-without-bandlimiting.md) §8). Offering both a Nyquist and a sub-22k
   option, as the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) recommends, is the right response; the perceptual choice cannot be made from first
   principles.
3. For 176.4/192k sources a reconstruction low-pass well below the source Nyquist (e.g. 40-60 kHz) loses nothing
   audible and removes any quad-rate ADC alias (inference; audibility is topic 05's).
4. Correction of a *known* ADC/SRC response (passband droop, phase) is theoretically sound in the passband
   (consistent-sampling correction). It is a possible feature if the response of common converters were catalogued
   (an open item, [research-front.md](research-front.md)).

## 8. Limits
- The ADC table models one decimator meeting one vendor spec; slow-roll-off and minimum-phase decimators, and the
  multi-stage structure of real decimators, change the numbers (topic 12).
- The capacity figure is an order-of-magnitude illustration, not a claim about perception.
