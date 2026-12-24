# Numerical design issues at a million taps: tap accuracy, symmetry, normalisation, verification

**Summary.** Computed on full million-tap kernels: taps built in double the ordinary way carry a structured
error peak at −255 to −268 dB, far above their white error floor (about −301 dB). **The cause is one operation, the rounding of the sinc's argument** (§2): with that
argument reduced exactly a cosine-sum window reaches −318 dB in double, a Kaiser window only −293 to −298 dB (its Bessel argument is the next limit), and taps computed in 80 bits and rounded once about −330 dB.
These are far below audibility and matter only for bit-exactness and for designs claiming > 260 dB.

## Contents
1. What the engineering notes already settled
2. Tap accuracy and the real floor of a double design
3. Symmetry
4. DC and per-branch normalisation, summation order
5. Verifying a response: FFT size, grid density, direct sums
6. Designing in extended precision
7. Recipe
8. Limits

## 1. What the engineering notes already settled (not repeated)

The [engineering page on windowed sincs](../../engineering/windowed-sinc.md) and the [one on very long filters](../../engineering/very-long-filters.md): naive sin(πx) loses the exact Nyquist zeros (1e-16 instead of 0) and makes taps libm-
dependent, exact argument reduction or C23 `sinpi` fixes it; Bessel I0 by its power series is well conditioned, and
even an 8e-8-accurate I0 leaves a 200 dB stopband intact because a smooth window error only reshapes the window; the
window edge formula is not critical; float32 coefficients cap a design near −157 dB and fixed-point tables zero the
tails; double accumulation of a 65,536-tap branch is −290 dBFS even naively; per-branch renormalisation is unnecessary
in double. Running the filter (FFT round-off, summation order at run time) is topic 10's subject
(`../10-numerics-realtime-implementation/`).

## 2. Tap accuracy and the real floor of a double design

The errors of a million taps computed in double are not independent, and their structure concentrates in frequency. **Which operation is responsible** was isolated term by term
against an 80-bit reference, for a ×16 sinc of 2^20 taps cut at 21,500 Hz with the HFT248D window (X = k·C/R; `scripts/tap_error_isolation.py`, `scripts/out/tap_error.out`):

| Rounded to double | tap error, rms | largest spectral error | median |
|---|---|---|---|
| everything (the kernel as built) | 7.9·10^−17 | −268.0 dB (199,511 Hz) | −319.2 dB |
| only the argument X = k·C/R of the sine | 7.9·10^−17 | −268.1 dB (199,511 Hz) | −319.4 dB |
| only the sine's result | 1.1·10^−18 | −333.1 dB | −344.0 dB |
| only the window | 3.7·10^−18 | −318.0 dB | −332.2 dB |
| nothing until the finished tap (computed in 80 bits, rounded once) | 1.4·10^−18 | −330.0 dB | −340.8 dB |

The rounding of X explains the whole spike, to the frequency of its lines. X grows to 10^5 rad, so its half-ulp error is an absolute phase error that grows with |k|, multiplied by cos(X)/X;
because X advances by a fixed step the error is nearly periodic in k and piles up in lines. (rms error of X: 0.289 ulp, as for uniform rounding.) **Rule:** a million-tap kernel whose sine argument is formed in double is good to
about −265 dB, whatever the window promises; HFT248D's −248 dB sidelobes are just above that floor. **Corrected:** this is not a limit of double
precision. Reducing the argument exactly (integer arithmetic on k·C mod 2R) removes the spike. **What remains depends on the window** (built and measured, `scripts/kernel_floor.py`,
`scripts/out/kernel_floor.out`; largest spectral error of the taps):

| Kernel | all double, ordinary | sine argument exact, window in double | same, Kaiser window by the formula below | 80 bits, rounded once |
|---|---|---|---|---|
| Nyquist-centred, HFT248D window, 1,048,577 taps | −254.8 dB | **−318.3 dB** | – | −330.0 dB |
| C1 (Kaiser β = 28.0), 12,207 taps | −278.0 | −294.4 | −320.5 | −332.2 |
| Nyquist-centred Kaiser β = 36.0, 4,097 | −294.3 | −294.5 | −322.0 | −333.7 |
| Nyquist-centred Kaiser β = 36.7, 65,537 | −275.5 | −293.0 | −316.1 | −331.0 |
| Nyquist-centred Kaiser β = 36.7, 1,048,577 | −251.6 | **−295.8** | −314.5 | −329.0 |

(The first column depends on how the argument is written: k·C/R gives about −268 dB with HFT248D, π·f·k as used here −254.8.) **Corrected after topic 15's report:** an earlier version inferred −318 dB for any double kernel with an exact sine argument.
That holds for the cosine sum only. A Kaiser window stops at −293 to −298 dB because the argument of the Bessel function, r = β√(1 − t²), is rounded: I0 grows like e^r, so an error u in r becomes a relative error of about r·u. Rounding r
once, correctly, is already enough to cause it (−296 to −298 dB). Topic 15 found the same at β = 36–37 (−295 to −298); at β ≈ 20 its isolated figure is −314 dB, against −301 here at β = 21.3, a difference that was not traced.

*A remedy in double* (own): write the window as exp(−βt²/(1 + √(1 − t²)))·I0e(β√(1 − t²))/I0e(β), with I0e(r) = e^−r·I0(r). The exponent is formed without subtracting nearly equal numbers and is small where the window is large. It gains
19–28 dB. **The simplest rule stays: compute in 80 bits or more and round each tap once** (−329 to −334 dB in every case).

A same-length Kaiser kernel built in the ordinary way shows the same kind of spike (−265 dB, `scripts/out/long_kaiser28_16.out`; there the cause was not isolated separately).

For the passband: that Kaiser kernel's error relative to unity below 20 kHz is 5.6·10^−14.

## 3. Symmetry

A linear-phase filter needs h[c + k] = h[c − k] exactly for an exactly linear phase. If each tap is computed
independently, X(−k) = −X(k) exactly, so the sinc part is symmetric bit for bit, but a window evaluated as a
cosine sum at a = 2πi/N is not: cos(j·2π(N − i)/N) and cos(j·2πi/N) round differently. Most
tap pairs then differ in their last bits, by about 10^−17, and the phase deviates from linear by about 10^−16 rad. Irrelevant for
the response; relevant for bit-exact comparisons (a table computed by mirroring one half will not match
one computed tap by tap). **Design recipe: compute one half and mirror**; it is cheaper, exactly symmetric, and removes one
source of platform dependence.

## 4. DC and per-branch normalisation, summation order

Two ways to normalise: divide every tap by one branch's sum, or each branch by its own. The first leaves the other branches' DC gains
within about 10^−14 of 1, so a DC input produces tones at multiples of 44.1 kHz at about −284 dB. The second would remove even that, at the cost of perturbing
H(f) at the image centres (a stopband-level change). The order of summation changes a branch's sum by a few 10^−15 relative: a gain error of about
4·10^−14 dB. It matters only for bit-exactness.

The DC gain of a windowed sinc with cutoff f_c, sampled at the input rate, is f_in/(2f_c) to within the window's error at
the image centres (derivation).

## 5. Verifying a response

- **FFT vs exact sums.** For the full kernel normalised to unit DC gain, the 2^24-point FFT agrees with direct
  summation (products by numpy, sum by `math.fsum`) to 2·10^−16 in the passband and ≤ 7·10^−15 in the stopband; in the
  steep transition the two differ by 4·10^−13 because the direct sum's cos(ωn) arguments (up to ~10^5 rad) carry
  their own rounding. So the FFT is the more accurate check, and its floor (−300 dB) is below the kernel's own
  (−265 dB, from the argument's rounding, §2) (computed here).
- **Grid density.** On a 65,535-tap Kaiser (β = 21.3) the peak stopband ripple in the 40 bins after the edge reads
  −202.0 dB with no zero-padding, −201.1 dB at 2–4×, −201.0 dB at 8× and −200.4 dB at 16× and 64× (computed here). A
  grid of one point per bin under-reports the worst ripple by 1.6 dB; **zero-pad at least 16×** (a 2^24 grid for a 2^20
  kernel, which is what the engineering pages above and this topic used). Remastero's measurement note makes the same point and adds
  local refinement of each candidate peak [remastero-2026-meas].
- **Memory.** A 2^24 real FFT needs ~400 MB in double; 2^26 (64× for 1M taps) ~1.6 GB. For checks beyond that, use a
  chirp-z transform on the band of interest (the transition and the first few hundred bins after it), which costs
  O(N log N) for any frequency span and resolution.
- **What to check for every shipped table** (inference, from the above): passband max |H − 1| to 20 kHz; the −6 dB
  frequency; the passband and stopband edges at the design depth; the stopband maximum over the whole band up to
  f_s/2 on a ≥ 16× grid; branch DC gains; symmetry; the sha256 of the taps.

## 6. Designing in extended precision

For a reference design: mpmath at 40 digits costs about 10 μs per sin or cos here (3,000 taps × 12 functions in about a
second), so a full million-tap reference takes ~2–5 min on one core; storing it as double then rounds each tap once
(correct rounding), which leaves a largest spectral error of −330 dB (§2) instead of −268 dB. Double-double
arithmetic (pairs of doubles) gives ~32 digits at ~10× the cost of double and vectorises. For multi-precision
*designs* (PGGB's 107–256-bit targets) the tap values themselves must be stored at that precision; a double table
cannot represent a design better than about −330 dB, and the run-time convolution must also be multi-precision
(topic 10). The window law of `window-method.md` §5 sizes such designs without computing them.

## 7. Recipe for a million-tap table (consolidating this file and the engineering notes)

1. Compute in extended precision (80 bits, mpmath or double-double), one half of the kernel, window included, with an exactly reduced sinpi.
2. Mirror to full length; round each tap to double once.
3. Normalise each polyphase branch to unit DC gain in extended precision, then round (optional: the double spread is
   already −284 dB).
4. Verify on a ≥ 16× zero-padded FFT; record the checks of §5; hash the table.
5. Ship the table; never recompute at run time (removes libm, FMA and compiler variance).

## 8. Limits

The isolation in §2 was done on one HFT248D kernel at ×16. The kernels with an exact argument were judged by the spectrum of their tap errors, not by a stopband measurement. Only HFT248D and Kaiser kernels were examined at full length.
