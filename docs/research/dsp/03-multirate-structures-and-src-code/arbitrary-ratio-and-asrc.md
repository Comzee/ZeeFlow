# Arbitrary ratios and asynchronous SRC: table lookup, Farrow, polynomial interpolators, tracked ratios

**Summary.** An arbitrary (or drifting) ratio needs the interpolation kernel at any sub-sample position. There are
three ways to get it: store many phases and interpolate between them (Smith–Gossett; libsamplerate, Speex, soxr's
poly stage, r8brain, zita, PipeWire, WebRTC, Android, the AD1890); evaluate a piecewise polynomial in the fractional
position (Farrow; the same thing seen differently); or oversample first with a fixed-ratio filter and finish with a
short polynomial (de Soras, the SRC4192, libsoxr's "pre ×2 + poly" plan). Computed here: interpolating the table with
a polynomial of order p cuts the coefficient error by **6.02·(p+1) dB per doubling of the phase count** (linear: 12 dB
per doubling; cubic: 24 dB), which explains libsoxr's choices on irrational ratios (HQ: 2048 phases, linear; VHQ: 256
phases, cubic; measured on the library −134 and −187 to −189 dB, each at or below the recipe's design attenuation). A Lagrange polynomial alone, after ×K oversampling, reaches
−130 dB only at 3rd order with K = 32 or 5th order with K ≈ 16, 7th order with K = 8. For an ASRC the timing
error of the computed output instant must be ≈ 0.5 ps rms (a uniform step of 1.7 ps, 23.6 fractional bits at 44.1k) for
−144 dB at 20 kHz. A piecewise polynomial *designed* for the band beats a Lagrange polynomial of the same size by tens of
decibels (35 dB at order 3, 78 dB at order 5 after ×8, §3), and the transposed form does the same job for downsampling.

## Contents
1. The problem and its error terms
2. Smith–Gossett table lookup, and how the libraries size their tables
3. Farrow structures, transposed Farrow, and their equivalence with coefficient interpolation
4. Polynomial interpolators: Lagrange, Hermite, B-spline, optimal (Niemitalo), Erup–Gardner–Harris
5. Hybrid: fixed oversampling followed by a polynomial
6. ASRC with a tracked ratio: AD1890, SRC4192/4392, Beckmann–Stilson, software ASRCs
7. Error budget for a ratio-tracking SRC
8. What it means here

---

## 1. The problem and its error terms

Gardner's formulation (IEEE Trans. Comm. 1993, Part I, read in full [gardner1993]) is the standard one: an interpolant
is fixed by a **basepoint index** m_k (which input samples) and a **fractional interval** μ_k (which filter samples),
both delivered by a controller — a number-controlled oscillator (NCO) with the recursion m_{k+1} + μ_{k+1} = m_k + μ_k
+ T_i/T_s; "if T_i/T_s is irrational, the folded images are uncorrelated with the desired signal", so residual images
behave as noise rather than as harmonically related tones. Gardner's modem setting differs from audio in one point he
states explicitly: "non-flat response in the passband is not charged as distortion, as it would be in a classical
interpolator" because the modem filters anyway; an audio SRC has no such slack. Output sample at time t = (n + μ)/fs_in (integer n, fraction μ ∈ [0,1)): y(t) = Σ_k x[n−k]·h((k + μ)/fs_in), with h a
continuous lowpass kernel (cutoff min(fs_in, fs_out)/2·ρ, ρ < 1). Three errors add (class (a); [jos-resample]):
1. **Kernel design error**: passband ripple, transition, stopband of the continuous h (as in fixed-ratio design;
   topic 02).
2. **Kernel evaluation error**: h is not stored at every μ. Nearest-phase lookup is a time quantisation of μ
   (error ≈ the slope of h times the phase step); interpolation between stored phases leaves a polynomial-fit error.
   This error is *signal-dependent* (it is a modulation of the kernel by the output instants), so it shows up as
   distortion and images, not as a flat noise, unless the ratio is irrational enough to spread it.
3. **Timing error**: the computed μ differs from the true one (finite fractional bits, or a ratio estimate with
   noise). An error δt makes an error ≈ x'(t)·δt: for a full-scale sine at f, amplitude 2πf·δt.

## 2. Smith–Gossett table lookup

Smith and Gossett (ICASSP 1984 [jos-resample]): store h at P points per zero crossing on one wing; for each output,
walk the wings at stride P (upsampling) or P·fs_out/fs_in (downsampling, which also scales the cutoff), interpolate
linearly between neighbouring table points (the coefficient and its difference are stored), and accumulate. Smith's
analysis [jos-resample] puts the linear-interpolation error at the second derivative of h times (1/P)²/8: error
falls 12 dB per doubling of P. Computed here (`theory_calc.py` §B): worst-case L1 norm of the coefficient error
relative to DC gain (an upper bound on the output error for a full-scale input), for a 64-zero-crossing Kaiser-sinc
(β = 17, cutoff 0.95):

| Interp. order | P = 16 | 64 | 256 | 1024 | 4096 | slope per doubling |
|---|---|---|---|---|---|---|
| 0 (nearest) | −15.0 | −27.0 | −39.0 | −51.1 | −63.1 | 6.0 dB |
| 1 (linear) | −42.6 | −66.7 | −90.8 | −114.9 | −139.0 | 12.0 dB |
| 2 (quadratic) | −64.3 | −100.4 | −136.6 | −169.7 | (floor) | 18 dB |
| 3 (cubic) | −88.1 | −136.2 | −176.6 | (floor −177.8) | | 24 dB |

(The floor near −178 dB belongs to this kernel only: a Kaiser window ends with a small step, 1/I₀(β), at its edge, and
no polynomial follows a step. A different β or window has a different floor; it is not a law.) This is the "6.02·(p+1) dB per bit of phase index" rule that
libsoxr's planner uses (`code-soxr-and-sox-rate.md` §6). The libraries were then
measured at a ratio that uses every phase, 44,100→47,999 (`measure_real_irr.out`; the full table is in
`code-libraries.md` §11; class (e)):
- **libsoxr HQ** (a 20-bit recipe) uses 2048 phases, linear, float (`soxr_trace_irr.out`): −134 dB, flat with frequency,
  as good as its ×16 result (−130 dB), so the table is not what limits it.
- **libsoxr VHQ**: 256 phases, cubic: **−187 to −189 dB**, again flat and below its 180 dB design. The table above would
  give −177 dB for 256 phases and cubic order, but that is the floor of the table's own kernel; soxr's arb stage has a much
  shorter, wider-transition kernel after a ×2 pre-stage, which is smoother and interpolates better. The 32-bit recipe
  (512 phases, cubic) reaches −208 to −214 dB. The planner picks (phases, order) to put the table error under the design
  attenuation, and it succeeds.
- **libsamplerate BEST**: linear interpolation between table points, float coefficients and a 12-bit fractional position:
  −149 dB at 1 kHz rising to −139.6 dB at 20 kHz. The rise with frequency is the mark of a position error: at arbitrary
  ratios the 12-bit fraction and the linear table are the limit, not the float floor that shows at ×16 (−147.5 dB).
- **Speex q10**: "interpolated" mode with cubic over an oversampled table (`code-libraries.md` §5): −137 dB at 1 kHz,
  −127 dB at 20 kHz.
- **rubato**: cubic over 256 points in f64: −231 to −198 dB; quadratic over 512: −226 to −170; linear over 1024: −183 to
  −131 dB. A clean demonstration of the order's worth.
- **zita**: exact phases only (ratio must be rational with denominator ≤ 1000); no interpolation error at all.
- **WebRTC**: 32 kernels with linear interpolation, tiny 32-tap kernel: −90 dB at 1 kHz, −68 dB at 20 kHz.
- **AD1890**: 65,536 phases, chosen by the nearest position, but *not* stored: the designers' paper describes a sparse
  coefficient ROM with linear interpolation supplying the 2^16 phases [adams-kwan] (§6).

Memory: P phases × N taps × word size. VHQ's 256×(≈64) doubles is tiny; a 24-bit-clean linear-interpolated table
needs P ≈ 4096 per zero crossing, 64 zero crossings → 262 k coefficients (plus differences) per kernel, beyond L1/L2
cache — the practical reason libraries move to cubic interpolation of a small table.

## 3. Farrow structures

Farrow (ISCAS 1988 [farrow]): write the kernel on each unit interval as a polynomial in μ, h(k + μ) = Σ_{m=0}^{M}
c_m[k]·μ^m. Then y = Σ_m μ^m·v_m[n], with v_m = Σ_k c_m[k]·x[n−k]: M+1 fixed FIR filters run on the input, and the
output is a Horner evaluation in μ. Properties (class (a)):
- Cost per output: (M+1)·N multiplies for the sub-filters plus M for Horner — independent of μ; good when there are
  many outputs per input (upsampling), because the sub-filter outputs are shared by every output in the same input
  interval.
- **Equivalence**: a table with P phases and order-p interpolation between phases *is* a Farrow structure with P·N
  polynomial segments of order p; libsoxr's poly stage with cubic coefficient interpolation is exactly that (the
  coefficients of the cubic are stored per phase, evaluated in the fractional phase).
- **Transposed Farrow** (Hentschel & Fettweis 2000 [hentschel-fettweis], read in full). Their one derivation gives both
  forms: take a kernel made of polynomial pieces of length Δ. With Δ = the *input* period the result is Farrow's
  structure, and the kernel's zeros cluster at multiples of the input rate: it suppresses images, which is what upsampling
  needs. With Δ = the *output* period the result is the transposed structure: each input sample is multiplied by the powers
  of its fractional position, integrated over an output period and dumped into the sub-filters, and the zeros cluster at
  multiples of the output rate: it suppresses aliases, which is what downsampling needs. A generalised form splits the
  period into J pieces. Consequence: a plain Farrow interpolator used to *reduce* the rate aliases, whatever its order. No
  library read here uses the transposed form; they stretch the table's kernel instead (Smith–Gossett, AD1890), at a cost
  that grows with the ratio.
- **The modified Farrow structure** (Vesma, Hamila, Saramäki & Renfors 1998 [vesma-saramaki], read in full): write the
  polynomial in (2μ − 1) instead of μ. For a symmetric kernel each sub-filter then has symmetric or antisymmetric
  coefficients, which halves the multiplies, and sub-filter l approximates an l-th-order differentiator
  (−jω)^l/(2^l·l!) in the passband, so the design becomes M + 1 ordinary linear-phase problems.
- **How many pieces and what order**: Vukotic & Babic designed 4,320 minimax kernels and fitted formulas
  [vukotic-babic]; the lesson that matters is that attenuation *saturates*: beyond some order M, raising it does nothing
  unless the number of pieces N grows too, and the reverse.
- **Newton structure** for Lagrange interpolators: O(N) operations against Farrow's O(N²); for order 5 it needs 72 % of
  Farrow's hardware, but it can only make Lagrange kernels [zeineddine-survey]. That survey's figures for such fine
  stages alone (60–70 dB for an optimised order-5 Farrow, 35–45 dB for Newton) belong to its radio case with little
  oversampling, and are the reason a sharp fixed stage always precedes them.

**Designed kernels, computed here** (`scripts/franck_check.py`, `franck_check.out`, class (e)): symmetric kernels of unit pieces and
polynomial degree M, designed so that every image of 0–20 kHz is rejected after K-fold oversampling from 44.1 kHz, with the passband free to
sag by up to 3 dB because the fixed stage before the kernel can make that good. This is the "optimized image band" rule of
Franck's thesis [franck2011]. Worst image in dB, net of the correction; multiplies include the Horner steps:

| Pieces, degree M | Multiplies per output | K = 2 | K = 4 | K = 8 | K = 16 | Sag at 20 kHz, K = 8 | Lagrange, same size, K = 8 / 16 |
|---|---|---|---|---|---|---|---|
| 4, 3 | 11 | −58 | −92 | −116 | −140 | 0.21 dB | −81 / −106 |
| 5, 4 | 17 | −79 | −125 | −156 | −186 | 0.27 dB | — |
| 6, 5 | 23 | −99 | −155 | −191 | −227 | 0.32 dB | −113 / −149 |
| 7, 6 | 31 | −120 | −188 | −231 | −269 | 0.39 dB | — |

- **The degree sets the ceiling, and M + 1 pieces reach it** (K ≥ 4): at K = 8, 4 to 9 pieces of degree 3 all give −116 dB, and 5 to 10 pieces of
  degree 4 all give −156. The ceiling falls by about 6·(M + 1) dB per doubling of K. Franck finds the same for the Farrow structure without
  oversampling: choose the smallest degree whose ceiling is low enough, then only as many pieces as needed to reach it. Vukotic and Babic's
  saturation is the same effect. More pieces than M + 1 buy a *flat* passband, not more rejection: 7 pieces of degree 4 sag by under 0.01 dB at K = 8.
- **Against Lagrange of the same size** the gain is 35 dB (4 pieces) and 78 dB (6 pieces) at K = 8. Franck's complete designs, with real fixed stages, gain 35 dB
  at order 3 and 65 dB at order 5 (×4, band to 0.75 of Nyquist).
- **Corrected** (2026-12-22): the first version held the passband deviation to 100 times the image error (`farrow_design.py`). That constraint, not
  the kernel, set several of its figures (6 pieces of degree 5: −145 dB at K = 8 instead of −191) and produced a false rule, "the order saturates near half
  the number of pieces". Franck's published figures exposed it.
- **Two limits.** The images of content between 20 and 22.05 kHz are 3 to 9 dB higher at K = 8 and up to 25 dB higher at K = 16. And his complete converters end 1 to 18 dB
  short of the kernel alone, because the fixed stage is finite and the images of its transition band get through.
- For 24-bit work (−144 dB): after ×4, 6 pieces of degree 5; after ×8 or ×16, 5 of degree 4 (17 multiplies). After ×2 it takes 9 of degree 6 (−145 dB).
- **Designing both stages together** (alternating between them) gains Franck up to about 11 dB more and comes within 1 to 4 dB of the
  theoretical bound for designs up to about 130 dB. That bound is the generalised Farrow structure (one coefficient set per oversampled phase), so that
  structure is not worth its extra cost.

**When the ratio is close to one** (two clocks of the same nominal rate, a receiver following a sender): Chinaev, Thüne and
Enzner [chinaev2018] fuse the oversampling low-pass and the polynomial into one low-rate FIR whose coefficient set depends
only on which oversampled interval the output falls in. With an offset of ε the interval changes every 1/(|ε|·fs·L) seconds:
at 15 ppm, 16 kHz and L = 4 about once a second. So a drift-following converter is, almost all of the time, a *fixed* FIR
bank plus a Horner step, and can be run by block FFT. For a 44.1 kHz signal, L = 16 and 20 ppm the set would change every
71 ms (computed here from their formula).

## 4. Polynomial interpolators

These are Farrow structures with N = M+1 (the polynomial *is* the kernel, no long filter). The [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md) already
tabulates Niemitalo's optimal polynomials' modified SNR at 2×–32× oversampling; this section adds the image figures.
Computed here (`theory_calc.out` C): Lagrange of odd order as the last stage after K-fold oversampling from 44.1k,
gain at 20 kHz and worst image of 0–20 kHz content:

| Order | K = 2 | K = 4 | K = 8 | K = 16 | K = 32 |
|---|---|---|---|---|---|
| 1 (linear) | −1.50 dB / −22.8 | −0.37 / −36.1 | −0.09 / −48.9 | −0.02 / −61.4 | −0.006 / −73.7 |
| 3 | −0.46 / −31.7 | −0.03 / −56.4 | −0.002 / −81.2 | 0 / −105.7 | 0 / −130.0 |
| 5 | −0.16 / −40.3 | 0 / −76.1 | 0 / −112.7 | 0 / −149.2 | 0 / −185.6 |
| 7 | −0.06 / −48.6 | 0 / −95.4 | 0 / −143.8 | 0 / −192.4 | 0 / −240.8 |

(dB; "0" means under 0.001 dB, except order 5 at K = 4, −0.003. The K = 16 and 32 figures of order 5 were −147.8 and −163.7 in
the first version, an artefact of the numerical integration, now done by Gauss–Legendre quadrature.) Image rejection improves by ≈ 6·(order+1) dB per doubling of K, the same law as §2:
a polynomial interpolator *is* a crude kernel whose zeros cluster at the multiples of the input rate. Others:
- **4-point cubics compared** (computed here, `scripts/poly_kernels.py`, `poly_kernels.out`; gain at 20 kHz / worst
  image, dB; the Lagrange row reproduces the table above as a check):

  | Kernel | K = 2 | K = 4 | K = 8 | K = 16 | K = 32 |
  |---|---|---|---|---|---|
  | Lagrange 3rd order | −0.46 / −31.7 | −0.03 / −56.4 | 0 / −81.2 | 0 / −105.7 | 0 / −130.0 |
  | Hermite (Catmull–Rom) | −0.38 / −26.9 | −0.03 / −47.1 | 0 / −66.8 | 0 / −85.8 | 0 / −104.4 |
  | cubic B-spline, no prefilter | −2.99 / −45.6 | −0.74 / −72.2 | −0.18 / −97.9 | −0.05 / −122.8 | −0.01 / −147.4 |
  | cubic B-spline + exact prefilter 6/(4 + 2cos ω) | −0.08 / −42.7 | 0 / −71.5 | 0 / −97.7 | 0 / −122.8 | 0 / −147.4 |

  Hermite trades stopband (≈ 19 dB per doubling of K) for a smoother kernel and a flatter passband than Lagrange; it
  is the cheapest decent choice after ≥ 4× oversampling for synthesis [desoras2005], but not for a 24-bit path. The
  B-spline has the deepest images (≈ 25 dB per doubling, from its sinc⁴ spectrum) but is not interpolating: its
  passband droop (−0.18 dB at 20 kHz after ×8) needs a correction. Franck [franck2011] puts it into the oversampling filter, where it costs
  no extra stage: at ×4 and order 3 to 7 this B-spline design rejects 10 to 43 dB more than Lagrange at the same order.
- **Niemitalo's optimal polynomials** ("Polynomial interpolators for high-quality resampling of oversampled audio",
  2001): coefficients optimised for a given oversampling factor; the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md) summarises the modified-SNR table.
- **Erup, Gardner & Harris** (IEEE Trans. Comm. 1993, "Interpolation in digital modems Part II" [erup-gardner-harris]):
  the piecewise-parabolic Farrow interpolator with a free parameter α (α = 0.5 is the standard choice), designed for
  modems at 2–4 samples per symbol; it gives the Farrow structure its common modern form (not read; unverified).
- **What they are as kernels**: a CIC interpolator of order N is a B-spline of the same order [zeineddine-survey], which is
  why the B-spline row above and the CIC table of `multirate-theory.md` §8 have the same images and the same droop.

## 5. Hybrid: fixed oversampling followed by a polynomial

The usual economical arbitrary-ratio converter (de Soras 2005 [desoras2005], also SRC4192/4392 and libsoxr's planner):
1. a fixed ×K stage (polyphase FIR or half-band cascade or FFT) with the sharp transition;
2. a short polynomial or short-table stage at K× the input rate, whose kernel only has to reject images around
   multiples of K·fs_in, i.e. a very wide transition;
3. optional decimation back down if the output rate is low.
From the table in §4: with K = 16 a 5th-order Lagrange polynomial already reaches −149 dB, with K = 32 a cubic reaches
−130 dB, a 7th order −240 dB; a designed kernel of five pieces and order 4 reaches −186 dB at K = 16 (§3). The SRC4192 does exactly the three steps: "interpolation filters which up-sample the
data" to 16·fs_in, a resampler from 16·fs_in to 16·fs_out, then a decimation filter (passband 0.4535·fs, stopband
0.5465·fs at −144/−143 dB) [ti-src4192]. TI does not state the resampler's interpolation order; with K = 16 the
table above says ≥ 5th-order (or a short table) for −144 dB (inference). libsoxr does the same with a DFT ×2 and a
cubic-interpolated poly stage.

**Is the hybrid cheapest?** Franck [franck2011] counted it for 40–125 dB and a band to 0.75 of Nyquist:
- One output per input: the hybrid wins only with a kernel designed for the job. With a Lagrange kernel it costs about the same as a plain modified Farrow
  structure with no oversampling, even with the best Lagrange structure.
- Many outputs per input (his case: 256): the plain Farrow structure needs far fewer operations, but more memory and bandwidth (at 95 dB, 7 stored values per
  input against 4).
- Latency is about the same for all of them.

He did not go to 24-bit grade or 20 kHz at 44.1 kHz, so the split was counted here for a ratio near one (`scripts/franck_check.py` §4, class (e); multiplies per
output and channel, fixed-stage lengths estimated by the equiripple rule, only the phases the kernel needs):

| Plan, −144 dB, 44.1 kHz in | Fixed stage | Kernel | Total |
|---|---|---|---|
| half-band ×2, then a kernel flat to 0.001 dB (12 pieces, degree 6) | 49 | 48 | **97** |
| general ×2, 9 pieces, degree 6 | 146 | 38 | 184 |
| ×4, 6 pieces, degree 5 | 292 | 23 | 315 |
| ×8, 5 pieces, degree 4 | 365 | 17 | 382 |
| ×16, 4 pieces, degree 4 | 292 | 14 | 306 |
| no fixed stage, table with cubic coefficient interpolation (§6, Beckmann & Stilson) | — | — | 292; 182 per channel in stereo |

So **from 44.1 kHz the cheapest split is a half-band ×2 and a longer kernel**, not ×16 and a short one. libsoxr also starts with ×2. If the stream already
arrives at ×8 or ×16, the fixed stage is free and only the 14–19 multiplies of the kernel are left.

## 6. ASRC with a tracked ratio

**AD1890/AD1891 (Analog Devices, 1994)**. The designers' own paper (Adams & Kwan, IEEE JSSC 29(4), 1994 [adams-kwan], read
in full) and the data sheet [ad1890]:
- **Why 65,536 phases.** Think of it as interpolating by a large factor and then taking the nearest sample (a zero-order
  hold followed by asynchronous sampling). A full-scale 20 kHz sine changes by one 16-bit step in about 240 ps, which would ask
  for 83,333 phases per 50 kHz period; they relaxed it to 2^16. The images of the hold then sum to −100 dB relative to a
  20 kHz tone (their figure: 0.43 LSB rms).
- **The filter**: 64 taps per output out of 2^16 × 64 = 4,194,304 virtual coefficients, passband 0–20 kHz with 0.01 dB
  ripple, stopband 110 dB. **The 4 million coefficients are not stored**: a sparse ROM holds a much coarser grid and a linear
  interpolator computes the rest, the Smith–Gossett method in silicon. 22-bit coefficients, 20-bit data. For
  downsampling the filter is stretched in time (cutoff follows the output rate).
- **The ratio** comes from a digital servo loop: a phase counter clocked by the output is subtracted from the write counter
  clocked by the input, and the filtered difference *is* the phase counter's increment, i.e. the ratio. First-order
  rejection of clock jitter above ≈ 3 Hz (slow mode, ~800 ms settling) or 12 Hz (fast). Group delay ≈ 700 µs (short
  mode) or 3 ms (long). Ratios 1:2 to 2:1, 8–56 kHz.
- **Measured by the designers**: THD+N ≈ −107 dB below 5 kHz, −102 dB at 10 kHz, −96 dB at 20 kHz, and the
  products fall with the signal level: the error is a *time* error, proportional to the signal's slope. The data sheet
  guarantees −94 dB worst case.
- **Check** (computed here, `asrc_timing.py`, class (e)): the nearest of 2^16 positions at a 50 kHz input rate is a uniform time
  error with a step of 305 ps; at 20 kHz its rms error is 2π·20k·305 ps/√12 = **−99.1 dB**, and at 44.1 kHz −98.0 dB. The
  sum over all the hold's images gives the same number exactly, since Σ over n ≠ 0 of (f/nF)² = (2πf/F)²/12: the two views
  are one. The paper's −100 dB agrees; the measured −96 dB is that plus the arithmetic.

**SRC4192/4193, SRC4392 (TI, ex-Burr-Brown, 2003)** [ti-src4192]: ratios 16:1 to 1:16, up to 212 kHz, 144 dB
dynamic range, −140 dB THD+N, interpolation and decimation filters 0.4535/0.5465·fs with 144/143 dB stopband,
group delay 102/fs_in (normal) or 70/fs_in (low-delay option). The rate estimator compares LRCKI, LRCKO and a
reference clock and outputs "an offset for the FIFO pointer and the coefficients needed for re-sampling". Structure
as in §5.

**Beckmann & Stilson** (AES 119th Convention 2005, paper 6553, Analog Devices [beckmann-stilson], read in full; patent
US 7,890,563 [beckmann-patent]): a bank of M precomputed
fractional-delay FIR filters (the polyphase branches of one oversampled prototype); for each output instant
T the fractional position t = M·(T − ⌊T⌋) − ⌊M·(T − ⌊T⌋)⌋ selects four neighbouring branches, **a cubic is fitted
through their coefficients**, and the resulting single FIR h is applied to **all N channels** ("computing a common
FIR interpolating function … and applying said common FIR interpolating function to all N input channels"). This is
the soxr/Speex coefficient-interpolation scheme with the polynomial evaluated once per output instant instead of
once per channel: for C channels the coefficient cost is shared, which is what makes multichannel ASRC cheap on a DSP.
Their figures: 32 branches of 62–70 taps, a 130 dB prototype, THD+N −116 to −118 dB and worst spur −124 to −130 dB between 32, 44.1 and 48 kHz. On a
SHARC, 48→44.1 kHz takes 9.9 MIPS for one channel and 19.9 for six, about 20 % per added channel; for one channel the rearrangement
gains nothing, as they say. Their simulated distortion rises by 12, 18 and 24 dB per octave of input frequency for linear, quadratic and cubic
interpolation, and quadratic gains 18 dB per doubling of the branches: the 6·(p+1) dB law of §2. The branch filters are designed for one nominal ratio, so
a large change of ratio needs another coefficient set. They also warn that the servo steering the ratio adds its own sidebands,
whatever the interpolator, so THD is usually quoted with it off.
The patent cites Farrow 1988 and lists "an integer-ratio upsampler followed by a low-order polynomial interpolator"
as the alternative it improves on.

**Software ASRC in the code read here**: libsoxr's `SOXR_VR` engine (`soxr_set_io_ratio` with a transition length;
float, ≈ 120 dB, `code-system-and-voice-resamplers.md` §1; **create it with a ratio safely above any it will meet**, such as 2:1 for two nominally equal clocks,
because at 1:1 it clicks when the drift passes 1, `code-soxr-and-sox-rate.md` §9), libsamplerate's `src_process` with a changing
`src_ratio` (linear ramp over the block), Speex `speex_resampler_set_rate_frac`, rubato's async resamplers with
`set_resample_ratio(_relative)` (`code-libraries.md` §7), CamillaDSP's rate adjust (the async resampler steered by a
buffer-level controller), PipeWire's adaptive resampling (rate set from the driver's delay-locked loop; the phase
table is linearly interpolated, so any ratio is allowed). None of them estimates the ratio itself; the caller (an
audio server's DLL, CamillaDSP's buffer controller) does.

## 7. Error budget for a ratio-tracking SRC

Computed here (`theory_calc.out` E): the rms timing error δt at the output instants that gives an error of E dB
relative to a full-scale 20 kHz sine (2π·f·δt), and the step of a uniformly quantised position that has this rms error
(step = √12·δt):

| Target E | rms δt | Uniform step | Fractional bits of μ at 44.1k |
|---|---|---|---|
| −100 dB | 80 ps | 276 ps | 16.3 |
| −120 dB | 8 ps | 27.6 ps | 19.6 |
| −144 dB | 0.50 ps | 1.74 ps | 23.6 |
| −150 dB | 0.25 ps | 0.87 ps | 24.6 |
| −180 dB | 0.008 ps | 0.028 ps | 29.6 |

Consequences (class (e)+(f)): (1) a 32-bit fixed-point or a double-precision phase accumulator is enough; a float
(24-bit mantissa) time accumulator is not (libsamplerate keeps the input position in double but steps through
its table with a 12-bit fixed-point fraction, `SHIFT_BITS 12`, which is what limits it, §2; libsoxr's `step_t` is a 64.64 fixed-point pair, "~96
bits", `cr.h`; rubato's index is f64). A *constant* error of the ratio is harmless: libsoxr's default clock is off by 0.058 parts per
billion at 44,100→47,999 (measured), a pitch error thousands of times smaller than any crystal's. (2) The ratio estimator is a jitter filter: its output phase noise *is* δt. A DLL with a 1–3 Hz
bandwidth on a jittery clock (USB SOF, network packets) still passes the low-frequency wander as an FM of the
signal; in a player that controls its own output clock (the DAC is the master and the source is a file) **no ratio
tracking is needed at all**, and a fixed rational converter is strictly better. (3) An ASRC is only needed where
two independent clocks meet (a receiver whose DAC clock is not slaved to the sender's): there the error budget above
applies.

## 8. What it means here

- For fixed rational upsampling by 2^k (44.1k → 705.6k), no arbitrary-ratio machinery is needed: exact phases (zita
  style, or a single zero-stuffed FFT filter) have no evaluation error at all.
- For cross-family conversion (44.1k ↔ 48k), the cheapest transparent route is libsoxr's: sharp ×2 first, then a
  short cubic-interpolated poly stage; or exact 147/160 phases with an FFT filter at 7.056 MHz equivalent (feasible
  with spectral replication; `fast-convolution-and-staging.md`).
- Where a drifting clock must be followed, budget ≥ 24–25 fractional bits of timing (32 in practice), a designed kernel of 5 pieces and
  degree 4 at ×8 or ×16 (§3; Lagrange needs 5th order at ×16, a table 256 phases with cubic interpolation), and a ratio loop whose bandwidth is below the audio band's lowest frequency of
  interest.
