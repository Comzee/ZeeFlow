# Intersample (true) peaks: the mathematics, the exact bounds, and the headroom a filter needs

**Summary.** A band-limited waveform can exceed its largest sample. For samples within ±1 and content up to β·fs/2 the
largest possible true peak K(β) is bounded, for every β, by an explicit sum, and equals a closed form (a Lebesgue constant)
whenever 1/(1−β) is a whole number (§2.2, proof and linear programs): +6.46 dB for 20 kHz content at 48k,
+9.25 dB for 21 kHz at 44.1k, and +7.866 to +7.869 dB for 20 kHz at 44.1k. The bound usually quoted, 1/cos(πβ/2) = +16.7 dB, is
true but sharp only at β = 1/r; the tightest published one (Wunder and Afrasiabi-Gorgani 2016) gives +7.92 dB. A filter adds its own excess (its per-phase L1 norm): +9.0 and +10.5 dB for
two linear-phase Kaiser designs, +14 to +17 dB in minimum phase, yet on music a linear-phase filter's peak equals the ideal one to ~0.05 dB. Phase changes raise peaks: a
minimum-phase upsampling filter by +0.3 dB (median of 320 tracks; 99 %: +2.4), an 80 Hz Linkwitz-Riley sum, flat in magnitude,
by +2.6 dB (maximum +6.3). At 705.6/768k a sample is a true peak to within 0.04 dB. Extends the engineering notes Part C §9.4-9.6.

## Contents
1. Definitions and the two questions (signal bound, filter bound)
2. The worst case for band-limited signals: what the literature proves, the bound and closed form, the extremal signal
3. Duality: the minimum-L1 interpolator is the straight-line-transition filter
4. Small β: oversampled data, hi-res sources and the output-rate check
5. How real overs are made: clipping, limiting, codecs, EQ, LSB cheating
6. The headroom a given interpolation filter needs (worst case and typical; linear against minimum phase; long
   against short)
7. Metering: what BS.1770's 4x meter misses, on real tracks
8. What this means for us
9. Open questions

Evidence classes: (a) theory, (b) measured, (c) vendor/designer claim, (d) forum, (e) computed here, (f) judgement.

---

## 1. Definitions

Let x[n] = f(n/fs) be the samples of a real signal f band-limited to |ν| ≤ B, with β = 2B/fs ∈ (0, 1] the occupied
fraction of the Nyquist band. With the samples normalised so max|x[n]| = 1 (sample peak 0 dBFS):

- **sample peak** SP = max_n |x[n]| (here 1);
- **true peak** TP = sup_t |f(t)|, the peak of the ideal reconstruction (BS.1770 calls a measurement of it "dB TP");
- **overshoot** TP/SP, in dB.

Two different questions get mixed up in the literature and in forum arguments:

1. **The signal question:** over all band-limited f with |x[n]| ≤ 1, how large can TP be? Call the answer K(β). It
   depends only on β (and on where between samples the peak falls).
2. **The filter question:** a real interpolator h (polyphase branches h_p[k] at the output phases p) produces
   y_p[n] = Σ_k h_p[k] x[n−k]. Over all inputs with |x| ≤ 1 its largest output is max_p ‖h_p‖₁, attained by
   x[n−k] = sign h_p[k] (PAPER §9.5). This does not require the input to be band-limited at all.

K(β) ≤ max_p ‖h_p‖₁ for any h that reproduces the band exactly (§3); the gap between them is what a filter's finite length and
smooth transition cost.

## 2. The worst case for band-limited signals

### 2.1 What the literature proves (a)

The class is the same in all of these: bounded signals band-limited to β·fs/2, sup norm, |samples| ≤ 1 (or its periodic
version, trigonometric polynomials of degree n on N equidistant points, β = 2n/N). So the numbers below are like for like;
they differ because each result is sharp in a different place. Wunder writes L = 1/β for the oversampling factor (signal band B, samples
π/(LB) apart; L = 1.1025 for 20 kHz at 44.1k) and C₁(L) for K(β). C₂(L) there is the smallest norm of an interpolation kernel, how much it can
enlarge errors in the samples; C₁ ≤ C₂ [wunder-diss-2003 §3.1, p. 28], so every bound on C₂ also bounds K.

| result | bound on K(β) | at 20 kHz / 44.1k | where it is sharp |
|---|---|---|---|
| Cartwright 1936 [blank-2016, secondary] | finite for every β < 1, infinite at β = 1 | — | qualitative |
| S. N. Bernstein 1948 [olevskii-2015, quoting Izv. Akad. Nauk SSSR 12, 421-444] | K(β) = (2/π)·ln(1/(1−β))·(1 + o(1)) as β → 1 | — | the growth rate, not the value |
| Ehlich & Zeller 1964 (polynomials); Boche & Wunder 2002-2003 (the line) [wunder-diss-2003 Thms 4 and 6, with proof] | C₁ ≤ 1/cos(π/(2L)) = 1/cos(πβ/2), any real L > 1 | +16.74 dB | at whole L (β = 1/r), by a band-edge sine sampled symmetrically about its peak |
| Wunder 2003 [wunder-diss-2003 Thm 10], logarithmic form | C₂ ≤ (2/π)·ln(2L/(L−1)) + 4/π + 8/π² + (L+1)/(2L) | +13.96 dB | only useful as L → 1 |
| the same theorem, root form | C₂ ≤ √((L+1)/(L−1)) | +13.12 dB | nowhere; beats the cosine for L < 1.32 |
| Rakhmanov & Shekhtman 2006 [rakhmanov-2006, part] | 1 + a·ln(1/(1−β)) ≤ K ≤ 1 + b·ln(1/(1−β)) | a, b not given | order of growth |
| Jetter, Pfander & Zimmermann 2001 [wunder-diss-2003 Thm 8, secondary] and Sheil-Small 2008 [dubinin-2012, secondary] for polynomials; the line: [wunder-2016 eq. 9] | √(L/(L−1)) = 1/√(1−β) | +10.32 dB | at β = ½; better than the cosine for β > ½ |
| **Wunder & Afrasiabi-Gorgani 2016** [wunder-2016 Thm 5, Cor. 1] | a finite sum of Dirichlet kernels, for L = (n+m)/n, m = ½, 1, 2 … | **+7.92 dB** (taken at L = 1.1, allowed because K falls as L grows) | not claimed; in fact sharp at β = 1 − 1/T, T ≥ 3 (§2.2) |
| here, §2.2 | U(β), an explicit sum for every real β | **+7.869 dB** (K itself is ≥ +7.866) | at every β = 1 − 1/T, T whole |

So the +16.7 dB figure is a correct bound that is far from attained at audio's β, and it has not been the best one in print since
2001-2003. The published figures in the third column are upper bounds; ours brackets the value itself, known to 0.003 dB at 20 kHz / 44.1k and exactly at whole T.
The 2016 paper calls the older bounds "quite loose" for 1 ≤ L ≤ 2 [wunder-2016], and its own Theorem 5 comes within 0.06 dB here.
`scripts/exam_published_bounds.py` evaluates every row at seven audio band limits.

**What is and is not new in §2.2.** The logarithmic growth is Bernstein's (1948). The kernel with a straight-line transition to the
mirror image, and at β = 1 − 1/T (T ≥ 3) the number it gives, are in the 2016 paper, as an upper bound left as a maximum over a sum. Not found in print: the
signal that attains it, hence that it is the exact constant; the cosecant form; the sum evaluated at any real β; the values at audio rates. Wunder and
Boche's 2003 abstract calls its bounds "sharp for all practical rates" [wunder-boche-2003, abstract]: true for OFDM, where L is a whole number, not for 20 kHz in 44.1k.

### 2.2 The bound and the closed form (a, proof given; e, checked by LP)

**Upper bound for every β < 1.** Put T = 1/(1−β) and h(t) = sinc(t)·sinc(t/T). Its spectrum is a trapezoid: 1 up to β·fs/2, then
a straight line down to 0 at (2−β)·fs/2, the edge of the first image. So for every f in the class Σₙ f(n)·h(t−n) = f(t): the
pass band is untouched and no image gets through. Then |f(t)| ≤ Σₙ |h(t−n)|, and

    K(β) ≤ U(β) = max_t Σₙ |sinc(t−n)·sinc((t−n)/T)|        (at t = ½ for whole T and for all β ≥ 0.72, scanned numerically)

**Equality when T is a whole number.** The sequence x[n] = (−1)ⁿ·s[n], s a ±1 square wave of half-period T samples, is in the class
and has the sign of h(½−n) at every n, so it attains the bound. Summing over its 2T-sample period gives

    K(1 − 1/T) = (1/T)·Σ_{j=0}^{T−1} 1/sin((2j+1)π/(2T)) ≈ (2/π)·(ln T + 1.5119)

which is the Lebesgue constant of trigonometric interpolation at T equidistant points, with Bernstein's growth rate. The
approximation is good to ~0.02 dB from T ≈ 5 up (whole or not) and is a handy formula there.

**Agreement with the published theorems.** At whole L, Theorem 6 is an equality: L = 2 gives √2 = +3.0103 dB, the same as the closed form at
T = 2; L = 3 and 4 give +1.2494 and +0.6877 dB, equal to our linear programs to six decimals (`scripts/isp_lp_check_integer_oversampling.out`). Theorem 5 of
the 2016 paper with m = ½ and T = 2n + 1 reads, at the half sample, (1/T)·Σ 1/|sin((2l−1)π/(2T))|, which is the closed form; with m = 1 and
T = n + 1 it reads (1/(2T))·Σ |cot((2l−1)π/(4T))|, which is the same number because cot x + tan x = 2/sin 2x. Both were computed and agree to nine decimals
at the values of T tried from 3 to 101; at T = 2 the m = 1 form peaks elsewhere and gives 1.5. (For m = ½ the printed range of t stops just short of the half sample; Corollary 1 has the right range.)

**Check.** The periodic problem is a finite linear program (maximise f(½) subject to |f(n)| ≤ 1); it is convex, so its optimum is
global. The LP agrees with the closed form to six decimals at T = 2, 3, 4, 5, 6, 8, 10, 12, 16 and 20
(`scripts/exam_peak_closed_form.py`). Between those points the truth is bracketed: any periodic signal is a signal on the line, so
the LP is a lower bound, and U(β) is an upper one. Below β = ½ U is loose (+2.50 dB at 88.2k, +0.90 at 176.4k) and the cosine bound is the better proven one; the upper column there (marked \*)
is the dual linear program for a peak at the half sample, where the LP puts the maximum (`scripts/exam_min_l1_interpolator.py`).

| content | fs | β | LP (lower) | upper: U(β), or \* dual LP | 1/cos(πβ/2) | 1/√(1−β) |
|---|---|---|---|---|---|---|
| 11.025 kHz | 44.1k | 0.5 (T = 2) | **+3.0103** | +3.0103 | +3.01 | +3.01 |
| 16 kHz | 44.1k | 0.7256 | +4.966 | +5.009 | +7.58 | +5.62 |
| 18 kHz | 44.1k | 0.8163 | +6.174 | +6.184 | +10.92 | +7.36 |
| **20 kHz** | **44.1k** | 0.9070 | **+7.866** | **+7.869** | +16.74 | +10.32 |
| 20 kHz | 48k | 0.8333 (T = 6) | **+6.463** | +6.463 | +11.74 | +7.78 |
| 21 kHz | 44.1k | 0.9524 (T = 21) | **+9.250** | +9.250 | +22.53 | +13.22 |
| 21.5 kHz | 44.1k | 0.9751 | +10.40 | +10.40 | +28.14 | +16.03 |
| 20 kHz | 88.2k | 0.4535 | +2.109 | +2.151\* | +2.42 | +2.62 |
| 20 kHz | 96k | 0.4167 | +1.777 | +1.806\* | +2.01 | +2.34 |
| 20 kHz | 176.4k | 0.2268 | +0.543 | +0.560\* | +0.56 | +1.12 |
| 20 kHz | 192k | 0.2083 | +0.463 | +0.475\* | +0.473 | +1.01 |

(dB.) At β = 1/r the cosine bound is exact: Nielsen and Lund's fs/4, fs/6 and fs/8 tones (+3.01, +1.25, +0.69 dB) [nl-2000] are the
extremal signals of their own band.

**Status, stated exactly.** Proved here: the upper bound for every β, for real or complex signals, on the line; equality at β = 1 − 1/T.
Computed: the lower values elsewhere. Not known to us: a closed form between those points; at the rates listed the two columns differ by at most
0.043 dB, which no use here can notice.

Dependence on where the peak falls (LP, 20 kHz at 44.1k): t₀ = 0.5 sample → +7.87 dB, 0.4 → +7.62, 0.3 → +6.87, 0.2 →
+5.52, 0.1 → +3.39, 0.05 → +1.90 dB. Peaks near a sample instant are bounded much more tightly, which is why a
meter's grid matters (§7).

### 2.3 What the worst signal looks like (e)

The maximiser around the peak at t = ½ is … −1, +1, −1, +1, −1, **+1, +1**, −1, +1, −1, +1 …: an alternating (fs/2) sequence whose
phase reverses at the peak and again every T samples (T = 10.75 for 20 kHz at 44.1k, where the LP keeps 91 % of the samples at
±1 and sets a few at ±0.49 around the reversals; exactly periodic when T is whole). It is a carrier at the band edge with a
square-wave envelope: most of its energy sits in
the top few kHz of the band. Music does not contain this. The fs/4 case is the same idea one octave down
(+1, +1, −1, −1 = a sine at fs/4 sampled at ±45°). So K(β) is the right number for an adversary, a test signal or a
safety proof, and the wrong number for headroom planning, which needs the measured distribution
(`intersample-peaks-measured.md`).

## 3. Duality: the minimum-L1 interpolator (a, e)

For a fixed fractional position t₀ the dual of the linear program is

    K(β, t₀) = min { Σ_n |c_n| : Σ_n c_n e^{−jωn} = e^{−jωt₀} for all |ω| ≤ βπ }

the smallest L1 norm of any sequence that interpolates every in-band sinusoid exactly at offset t₀, with no condition outside
the band. Consequences:

- **Every interpolation filter that is exact on the band has, at its worst phase, an L1 norm ≥ K(β).**
- **For β ≥ ½ the filter that attains it (exactly at whole T, within 0.05 dB at the other values tried) is known, and it also rejects images.** Wunder and
  Afrasiabi-Gorgani showed it for β = ½ [wunder-2016 Remark 2]; the equality of §2.2 extends it to every whole T. It is the h of §2.2: a straight-line transition from the band
  edge to its mirror image, h(t) = sinc(t)·sinc(t/T). For 20 kHz at 44.1k its worst phase needs +7.87 dB with a transition to
  24.1 kHz *or* to 22.05 kHz (the two agree at the half sample, where the worst case lies); to 23 kHz +8.04 dB, to 21 kHz
  +8.56 dB (`scripts/exam_min_l1_interpolator.py`).
- **What real filters pay above it is the price of finite length.** PAPER §9.5's Kaiser designs (20.0 → 22.05 kHz) need +8.62 to
  +9.01 dB. Linear programs that minimise the worst phase at fixed length and stopband gain little: 433 taps at 4×, +8.44 against
  +8.46 dB; 553 taps, +8.23 against +8.62; with a stopband from 24.1 kHz and 377 taps, +8.18 (−80 dB) or +8.52 (−100 dB)
  against +9.26. That is at most ~1 dB, against an adversary only. On music all linear-phase filters give the same peak (§6.2), so a
  minimum-L1 design is a curiosity, not an improvement.
- The bound is attained only by the matched ±1 sequence, so worst-case figures are for safety proofs, never for setting a volume.
- A Lanczos kernel is a truncated sinc(t)·sinc(t/a), the same product: with a very large a it is the extremal filter for a band edge
  that is practically Nyquist, so its worst case is enormous (K grows without limit as β → 1).

*Correction:* this section used to say that image rejection makes a real filter's L1 norm strictly larger than K,
costing 0.75-1.1 dB. That was wrong: the extremal filter rejects every image.

## 4. Small β: hi-res sources and the output-rate check (a, e)

For small β, K(β) → 1/cos(πβ/2) ≈ 1 + (πβ)²/8 (the LP and the bound agree to 0.01-0.02 dB below β ≈ 0.25). Three uses:

- **Our output stream.** At 705.6k, content to 20 kHz is β = 0.0567 and K = +0.0345 dB; content to 22.05 kHz at 705.6k or
  24 kHz at 768k gives +0.042 dB (PAPER §9.4 already has these as the meter under-read). So the maximum of the 705.6k
  samples is the true peak to 0.04 dB, and a limiter or clip at the output rate is exact for a NOS DAC.
- **Hi-res sources** are only "safe" if their content is narrow: a 96k file whose content stops at 20 kHz can overshoot by
  at most +1.78 dB, but one with energy to 40 kHz (β = 0.83) by up to +6.5 dB. Real hi-res files have little
  energy above 30 kHz, and the library scan (`intersample-peaks-measured.md` §2) finds their overshoot small.
- **A first ×2 stage** (44.1 → 88.2k) does not finish the job: its output, band-limited to β = 0.45 at 88.2k, can
  still overshoot by +2.1 dB at the next stage, so a limiter placed after the first stage of a multistage chain is
  not at "the output rate" (§8).

## 5. How real overs are made (a, b, c)

- **Clipping and brick-wall limiting at the sample rate.** A hard clip makes harmonics above Nyquist; the band-limited
  reconstruction removes them and the Gibbs ringing rebuilds the peak above the clip level (Nielsen & Lund's second
  mechanism [nl-2000 §2]). PAPER §9.4 models this: clipped band-limited noise reaches +2.4 to +4.7 dB TP. A sample-peak
  limiter set to −0.1 dBFS does the same thing in a smoother form (Benchmark's 88.2k example at −0.01 dBFS still
  overshot by +0.485 dB [benchmark-isp]).
- **LSB cheating.** Mastering rules that count consecutive full-scale samples are defeated by subtracting a few LSBs
  whenever full scale is hit, which "does nothing to reduce neither level nor distortion" [nl-2000]; the scan's clip-run count therefore under-counts clipping.
- **Sampling phase.** A tone near fs/4 sampled at its zero crossings ±45° reads 3.01 dB low (§2, PAPER table).
- **Linear processing after mastering.** Any EQ or phase change moves peaks: N&L measured up to 6 dB from a
  first-order high-pass (AC coupling) on a low-frequency square wave [nl-2000, nl-2003]; Roon lists minimum-phase EQ
  and minimum-phase SRC as causes of new overs even when the magnitude is not raised [roon-kb-headroom]. Computed in
  §6 for our own filters.
- **Lossy codecs** add up to several dB on hot masters (PAPER §9.4, N&L 2003 Table 4); the ReplayGain 2 spec requires
  peak scans of decoded lossy audio to allow values above 1.0 [rg2-spec].

## 6. The headroom a given interpolation filter needs

All numbers in this section are computed here (`scripts/filter_headroom.py`, `filter_headroom.out`), 44.1k → 16×
(705.6k), each filter normalised to unity passband gain. "Minimum" is the cepstral minimum-phase version of the same
magnitude (FFT 2²², ≥ 256 N as dsp-04 requires).

### 6.1 Worst case (input any sequence with |x| ≤ 1)

| filter | taps | worst-case peak, max_p ‖h_p‖₁ | step overshoot |
|---|---|---|---|
| Kaiser 21,017 → 22,050 Hz, β 28 (dsp-02 C1), linear | 12,207 | 3.340 (+10.48 dB) | +0.745 dB |
| same, minimum phase | 12,207 | 7.001 (+16.90 dB) | +1.883 dB |
| Kaiser 20,000 → 22,050 Hz, 180 dB, linear | 4,125 | 2.823 (+9.01 dB) | +0.744 dB |
| same, minimum phase | 4,125 | 5.039 (+14.05 dB) | +1.835 dB |
| band-limited signal bound K(β): 20 / 21 / 21.5 kHz content | | +7.87 / +9.25 / +10.40 dB | |

Notes. The ordering follows the theory of §3: the nearer the band edge to Nyquist, the larger the worst case, and the sharper
and longer the transition at a given edge, the further above K(β) it sits. **Minimum phase costs 5-6.4 dB of worst-case headroom against linear phase for the same magnitude**: the
energy of the impulse response is packed into fewer, larger early taps of alternating sign, and the L1 norm grows.

### 6.2 Typical case: hot masters and real tracks

Model (same as PAPER §9.4): 20 kHz band-limited Gaussian noise at a given RMS, hard-clipped at 1.0, 10 s, through the
12k-tap Kaiser in both phases; and the same noise unclipped and scaled to a 0 dBFS sample peak:

| RMS before clip | samples clipped | peak, linear | peak, minimum | unclipped, linear |
|---|---|---|---|---|
| −14 dBFS | < 0.01 % | +0.17 dB | +0.57 dB | +0.17 dB |
| −12 dBFS | 0.01 % | +1.98 dB | +2.08 dB | +0.37 dB |
| −10 dBFS | 0.16 % | +3.51 dB | +4.14 dB | +0.62 dB |
| −8 dBFS | 1.18 % | +3.97 dB | **+6.09 dB** | +0.24 dB |

Three real 44.1k tracks (a commercially mastered 2000 rock CD, the album Benchmark used [benchmark-isp]; each
channel; peaks of the 705.6k output over the loud blocks):

| track, channel | ideal TP (scan) | Kaiser 21.0k lin | Kaiser 21.0k min | Kaiser 20.0k lin | Kaiser 20.0k min |
|---|---|---|---|---|---|
| track 1 L | +0.80 dB (both ch.) | +0.75 | +2.95 | +0.75 | +2.47 |
| track 1 R | | +0.80 | +2.76 | +0.80 | +2.35 |
| track 3 L | +1.44 dB | +1.41 | +3.05 | +1.37 | +2.54 |
| track 3 R | | +0.99 | +2.26 | +0.99 | +2.63 |
| track 7 L | +0.50 dB | +0.22 | +1.35 | +0.22 | +1.29 |
| track 7 R | | +0.50 | +1.46 | +0.48 | +1.37 |

Findings (e):

1. **A linear-phase filter reproduces the ideal true peak to within a few hundredths of a dB on music**, whatever its
   length or edge (20.0 or 21.0 kHz): on the channel that sets each track's peak, the 4k-tap and 12k-tap filters agree
   with the 8× periodic-sinc scan to ≤ 0.04 dB.
   So the scan's per-track ideal TP is the headroom our linear-phase filters need.
2. **Minimum phase raises the peaks of these masters by +1.0 to +2.2 dB** over linear phase, and by up to +2.1 dB on the
   clipped-noise model. A limited or clipped master has had its crest factor minimised in its own phase alignment; any
   change of phase (here the extra delay of the minimum-phase filter's top octave, 180-520 µs at 20 kHz per dsp-04) undoes
   that alignment. **This album is on the high side**: the wider sample of §6.3 gives a median of +0.3 dB and a 99th
   percentile of +2.1 dB.
3. A long filter does not need more headroom than a short one on music; it needs more only against an adversary.

### 6.3 What a change of phase alone does to peaks: 105 tracks, then 320 others (e)

`scripts/phase_peak_growth.py`: every k-th 44.1k/16 track of the library, its loudest 12 s (100 ms fades), ideal true peak
before and after each stage, worst channel. Growth in dB:

| stage | max gain | median | p90 | p99 | max | loud third, median | dynamic third, median |
|---|---|---|---|---|---|---|---|
| linear low-pass 20.0 → 22.05 kHz (control) | 0 | 0.00 | +0.01 | +0.05 | +0.06 | 0.00 | 0.00 |
| the same, minimum phase | 0 | **+0.27** | +1.25 | **+2.06** | +3.03 | +0.43 | +0.07 |
| 21.0 → 22.05 kHz, minimum phase | 0 | +0.30 | +1.40 | +2.12 | +2.83 | +0.44 | +0.08 |
| the same, half the excess phase ("intermediate") | 0 | +0.12 | +1.00 | +1.31 | +2.24 | +0.25 | +0.06 |
| **Linkwitz-Riley 4th-order crossover at 80 Hz, bands summed (an all-pass)** | 0 | **+2.30** | **+4.40** | +5.61 | **+5.69** | **+3.67** | +0.93 |
| first-order high-pass at 5 Hz (DC blocker, AC coupling) | 0 | +0.05 | +0.21 | +0.50 | +0.52 | +0.11 | +0.02 |
| EQ (+6 dB shelf at 105 Hz, −4 dB bell at 3 kHz), minimum phase | +6.0 | +2.38 | +4.43 | +5.55 | +5.68 | +3.57 | +1.39 |
| the same EQ, linear phase | +6.0 | +2.05 | +3.85 | +5.15 | +5.52 | +3.20 | +1.54 |

("Loud third" and "dynamic third": the tracks with the lowest and highest ratio of true peak to RMS in the excerpt.)

Findings:
1. **A minimum-phase upsampling filter costs less than the three-track test suggested**: with the guard set from the
   ideal peak, a further 1 dB margin leaves 11 % of tracks over, 2 dB leaves 2-4 %, 3 dB at most 1 %. Two to 2.5 dB is a fair
   default allowance; scanning through the filter removes the question.
2. **Phase rotation in the bass costs far more than phase rotation at 20 kHz**, because that is where the energy is. A
   textbook "flat" crossover, whose magnitude response is exactly 0 dB, raises the peaks of loud masters by 3.7 dB in the
   median and up to 5.7 dB (6.3 dB in the second sample, item 4). Its worst case for any input is the same at every crossover frequency: with
   h(t) = δ(t) − 2√2·ω₀·e^{−θ}(cos θ − sin θ), θ = ω₀t/√2, ‖h‖₁ = 1 + 4·∫₀^∞ e^{−u}|cos u − sin u| du = 1 + 4·0.6739 = 3.70
   (+11.35 dB; derived here). The same mechanism acts in the
   low-frequency part of a mixed-phase room correction and in Nielsen and Lund's AC-coupling example. It matters where the bands are recombined
   in the digital domain, and almost as much where they leave on separate DAC channels (item 4).
3. **For an EQ with a boost, "cut by max|H|" is safe here but wasteful**: no track exceeded it (closest: 0.32 dB below), and
   the median track needed 2.4 dB, not 6. A scan through the EQ gives the other 3.6 dB back. It is not a rule: item 2 is
   a filter with max|H| = 0 dB that needs up to 5.7 dB.
4. **Repeated on 320 other random tracks (51 folders) by an independent script**, with 95 % intervals that resample folders
   (`scripts/exam_phase_sample.py`, sets A and B; the second set has 90 tracks):

   | stage | median | p90 | p99 | max | tracks raised by > 1 dB |
   |---|---|---|---|---|---|
   | minimum phase, 20.0 → 22.05 kHz | +0.30 [0.20, 0.44] | +1.25 [0.80, 1.48] | +2.37 [1.59, 2.77] | +3.03 | 12 % |
   | LR4 at 80 Hz, summed | **+2.57** [2.07, 2.96] | +4.62 [4.05, 5.01] | +5.95 [5.34, 6.23] | **+6.29** | 80 % |
   | LR4 at 80 Hz, the larger *separate* band | **+2.25** [1.72, 2.55] | +3.49 | +4.45 | +4.61 | 74 % |
   | LR4 at 40 / 120 / 300 Hz, summed | +2.10 / +2.70 / +2.50 | +4.1 / +4.8 / +4.7 | +5.7 / +5.7 / +5.5 | +6.0 / +6.0 / +5.5 | 76-82 % |
   | LR4 at 2 kHz, summed | +1.30 | +3.26 | +3.99 | +4.60 | 67 % |
   | LR8 at 80 Hz, summed | +2.93 | +4.91 | +6.24 | +6.27 | 82 % |

   Two things follow. The cost of a crossover hardly depends on its frequency between 40 and 300 Hz.
   And **sending the bands to separate DAC channels does not avoid it**: taking the bass out of a limited master un-hides the peaks
   it was holding down, so one of the bands alone is over the full-range peak by 2.25 dB in the median.
5. The library scan's chunk-edge fault did not touch any of this: both scripts interpolate each excerpt in one block, and the
   scan file only supplied the list of tracks.
6. Limits: 12 s excerpts, one library, one EQ curve (in two phases) and one crossover frequency; the growth is measured on each track's loudest passage, not proven for
   the whole track.

### 6.4 Where headroom must exist in a multistage chain

The excess appears in the first stage (the one that removes the source's images). Between the samples of a later stage's
input there can still hide at most K(β): +2.1 dB at 88.2k, +0.54 dB at 176.4k, +0.035 dB at 705.6k for 20 kHz content (§2.2, §4). In a double-precision pipeline no stage
overflows; headroom matters only where the signal becomes an integer word or meets a fixed-point DAC (§8 and
`limiting-and-clipping.md`).

## 7. Metering: what the BS.1770 4x meter misses

The meter evaluates a 48-tap filter at four phases near 1/8, 3/8, 5/8 and 7/8 of a sample (PAPER §9.4 has its response).
Two errors follow. **Grid error**: a peak between the phases is missed, by at most −20·log₁₀cos(π·f/(4·fs)): 0.69 dB for
content up to Nyquist, the figure the standard gives for tones. By the cosine bound of §2.1 (applied at 4·fs) it holds for *every* band-limited signal, so an ideal 4× interpolator could never do worse.
**Filter error**: the 48-tap filter is not ideal. It has ±0.22 dB of per-phase gain ripple in band and droops by 1.8 dB at
0.458·fs (22 kHz at 48k, 20.2 kHz at 44.1k), so it can under-read by more than the grid bound, and can over-read.

Measured on 1,019 tracks at ≤ 48 kHz (`intersample-peaks-measured.md` §4): median error −0.04 dB, 31 % of tracks under-read by
more than 0.1 dB, 3.4 % by more than 0.3 dB, the worst by 1.12 dB (beyond the 0.69 dB grid bound, so at least 0.43 dB of it is
the filter's), over-reads to +0.21 dB. For a −1 dBTP delivery ceiling that is covered by the margin; for a gain that is
meant to land 0.1 dB under full scale it is not, so the scan uses the ideal interpolation instead.

## 8. What this means for us (f)

1. **No fixed headroom is safe against every signal** (§6.1), and none is
   needed against music: our linear-phase filters reproduce the ideal true peak of the track within 0.04 dB (§6.2).
   So the right guard is **per track**: gain = min(user gain, −0.1 dB − TP_ideal), with TP_ideal from one scan.
2. **For minimum-phase filters, add ~2.5 dB** to the guard (p99 +2.1 and +2.4 in two samples) or, better, scan through the actual filter (§6.3). **Any crossover,
   room correction or other bass-range phase change must be inside the scan**: it can cost more than 5 dB.
3. **The exact output-rate limiter stays as the backstop** (`limiting-and-clipping.md` §7) for unscanned material and
   for stages whose phase changes the peaks (EQ, room correction).
4. **The scan itself can be cheap and exact**: 8× FFT interpolation plus parabolic refinement matched a whole-signal 16×
   interpolation to 0.001 dB and runs ~68× real time (`intersample-peaks-measured.md` §1); at 705.6k the samples are the true peak
   to 0.0345 dB (§4), so the limiter's detector needs no further oversampling.
5. **K(β) is the honest worst case to quote** (+7.9 dB at 20 kHz/44.1k, +6.5 dB at 48k, +2.1 dB at 88.2k, +0.46 dB at 192k;
   (2/π)(ln(1/(1−β)) + 1.51) as a formula for β above ~0.8), not the 1/cos(πβ/2) bound (§2.2).

## 9. Open questions

1. **Exact per-track prediction for our own filter**: the scan computes the ideal (band-limited) TP; the per-phase L1
   gap (§3) means a specific filter can exceed the ideal on adversarial content. Scanning with the actual polyphase
   filter at 16× would make the guard exact by construction; cost ~16× the FFT scan's interpolation work (idea 2 in
   `open-questions-and-ideas.md`).
2. *Closed:* the minimum-L1 interpolator (§3), the convergence of the LP and the closed form for K(β) (§2.2).
   What remains is the closed form for β strictly between the points 1 − 1/T, bracketed to 0.043 dB at the audio rates and of no practical use.
