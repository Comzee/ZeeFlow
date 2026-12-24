# 02 — FIR design, with the emphasis on very long interpolation filters

An upsampling player's interpolation filter decides three things: how flat the audio band is, how completely the
images above the source's Nyquist frequency are removed, and how close to that Nyquist frequency the response turns
from one to the other. HQPlayer's sinc-Mx and sinc-Ll, Chord's M Scaler and PGGB spend a million taps or more on the
third. This topic works out, with the mathematics and with computations at full length, what each design method and
each window does, what a given length buys, what HQPlayer's two filters do as measured from outside, and what the best
filter of a given length or for a given job would be. It extends the [engineering notes](../../engineering/README.md) on windowed sincs and very long filters (Kaiser and
HFT basics, million-tap numerics), which it does not repeat.

## The ten things to know

1. **A windowed sinc's transition is a property of the window alone.** The error b bins from the cutoff is the tail
   integral of the window's transform, so D = N·Δf/f_s at attenuation A does not depend on N; checked to 0.3 % against
   full designs and to ≤ 1.4 bits against a vendor's 386–1024-bit measurements. [`window-method.md`](window-method.md) §1.
2. **The parametric windows nearly tie, everything else hits a wall.** Ultraspherical (μ ≈ 0.4), DPSS, Dolph–Chebyshev and Kaiser lie
   within 3.5 % of each other in length at 120 dB, 2 % at 200 dB and 1.4 % at 260 dB; Saramäki's window *is* the Kaiser window in the long-filter limit. Fixed-shape windows (Hann, Blackman, Nuttall, flat-tops,
   Lanczos, Tukey, Gaussian) grow geometrically past their design depth. [`window-method.md`](window-method.md) §2–4.
3. **HFT248D, a public flat-top window, costs 53 % more taps than Kaiser at 200 dB and 22 % at 260 dB**, and 18.5 % more than
   the best of Albrecht's 6,363 cosine-sum windows at 260 dB: the penalty is Heinzel's flatness objective. At a million taps a Kaiser gives a
   12.0-Hz transition instead of 14.6 Hz. [`window-method.md`](window-method.md) §4.5, [`hqplayer-filters-analysed.md`](hqplayer-filters-analysed.md) §4–5.
4. **The best possible length is a published theorem, not a result of this project** (Fuchs; Shen & Strang 1999; Eremenko & Yuditskii 2007, 2011):
   A = 13.64·D + 10 log10 D + 9.9 dB for a *linear-phase* filter with equal ripples, independent of N. A Kaiser window is asymptotically exactly a factor of 2 (6.02 dB)
   from it: 6.5 % more taps at 100 dB, 3.2 % at 200 dB, 2.5 % at 260 dB. A minimum-phase filter escapes the law and needs about 24 % fewer taps for the
   same magnitude, at the price of phase distortion near the edge. Relaxing the passband ripple to 10^−7 saves 28 % more, but then the filter cannot return the
   input samples. Double-precision Remez and least squares fail near 150–185 dB; quadruple precision does not. In peak-versus-rms terms the Kaiser is within 0.2 dB of
   the optimal tradeoff at 100 dB, 1.3 dB at 200 dB and 4.6 dB at 260 dB. [`tap-count-laws.md`](tap-count-laws.md) §2–3, [`optimal-design-methods.md`](optimal-design-methods.md) §3–5,
   [`constrained-and-structured-designs.md`](constrained-and-structured-designs.md) §3.
5. **sinc-Mx, measured by a third party**: −3 dB at 21.024 kHz, ringing ±160.2 ms above −100 dB, no imaging; its million taps buy
   the band from 20.0 to 21.02 kHz, which a 12k-tap filter also passes. **sinc-Ll**: −3 dB at 22.049 kHz, 13.0 dB down at
   Nyquist, ringing ±409.8 ms. [`hqplayer-filters-analysed.md`](hqplayer-filters-analysed.md) §1–2.
6. **Below the passband edge, every flat filter gives the sinc's output, sample for sample**: likeness of the impulse
   response to sinc is irrelevant there; transients and "timing" are not special. Length matters only for content in
   the last few Hz below Nyquist. A public 16k-vs-4M-tap null test on real music shows exactly this (−124 dBFS rms
   difference, all above the cutoff). [`million-tap-class.md`](million-tap-class.md) §2, §6.
7. **"Coefficients equal to sinc" optimises L2, and the plain truncated sinc is the L2 optimum**: 5–8 dB better rms
   error than a Kaiser and 150–250 dB worse peak error. Watts' three published WTA figures (12 Hz to −100 dB, Kaiser 3 Hz, half the taps equal
   to sinc) are consistent: a computed bound allows a flat centre of up to three quarters at 12 Hz, and topic 09's fit finds about 60 %. His reason for a
   million taps (2018) is that the sinc's *last coefficient* falls below 16 bits there (exact: 16.65 bits at 2^20), a
   criterion on coefficient size, not on reconstruction error. [`million-tap-class.md`](million-tap-class.md) §1, §3.
8. **Diminishing returns are steep and exact**: for full-band white content the rms error falls 3 dB per doubling and
   is −47 to −55 dB at a million taps whatever the window; 24-bit accuracy to Nyquist would need ~10^15 taps. The
   20–22.05 kHz spec is met at 200 dB by ≈ 4.7k taps. [`million-tap-class.md`](million-tap-class.md) §4, [`tap-count-laws.md`](tap-count-laws.md) §5.
9. **A million-tap kernel built in double the ordinary way is good to about −265 dB, not −300**, and one operation is to blame: the rounding of the sine's
   argument. With that reduced exactly, a cosine-sum window reaches −318 dB and a Kaiser window −293 to −298 dB (its Bessel argument is the next limit). Compute the taps in 80 bits and round once (about −330 dB). Verify on a ≥ 16× zero-padded grid; mirror one half
   for exact symmetry. [`design-numerics.md`](design-numerics.md) §2–5.
10. **The best candidate is a right-sized filter**: 12,207 taps (763 per phase), the same output as a million-tap filter to −260 dB below
    21 kHz, pre-ringing 5 ms instead of 160 ms (sinc-Mx, measured) at −100 dB, latency 8.7 ms instead of 743 ms; its only difference is
    the 21.0–22.05 kHz band. Centred on Nyquist instead, 6,111 taps do it and return the input samples exactly, but leave images of that band
    (about −102 dBFS for a median track of one library). [`candidates-and-open-questions.md`](candidates-and-open-questions.md) C1, C1N.

## Settled / contested / open

**Settled**
- The tail-integral law, the linear D(A) of the parametric windows and the geometric wall of fixed-shape windows.
- Minimax vs window: 6.02 dB for Kaiser at equal ripple (proved asymptotically, computed to 282 dB); the geometric-mean-of-ripples law (computed to 326 dB).
- The ringing time is set by the transition width: designing for short pre-ringing directly gains only 5–19 % over a Kaiser window.
- What length buys (transition width in the last ~0.1 % of the band) and does not (anything below the passband edge).
- The L2 optimality of truncation; 3 dB per doubling for full-band L2 error.
- LS and minimax are the two worst ends of the peak/rms tradeoff (Adams); a Kaiser window is close to its knee at 100–200 dB, less so at 260 dB.
- Length laws: Herrmann's fit was made at ≤ 120 dB and N ≤ 127 (from the paper), which is why it fails at 200+ dB.

**Contested**
- Whether window shape or length is audible at a million taps (Chord: yes, strongly; PGGB 2026: not once 20–22 kHz is
  reduced; Signalyst: tap count says little; Chord 2026: 4M "Blackbird" taps, "ten fold" better). All claims are
  uncontrolled listening; the only public controlled evidence is a null test.
- Whether passing or cutting the 20–22.05 kHz band is better (sinc-Mx and PGGB 2026 cut it; sinc-Ll, WTA pass it).

**Open**
- A controlled test of length with the top band varied independently (C5).
- Relaxed-passband minimax designs at 10^5–10^6 taps and 260 dB. Equal-ripple ones can be stretched from 601 taps; relaxed ones cannot
  ([`optimal-design-methods.md`](optimal-design-methods.md) §9).
- The WTA window's formula, and the structure of the 2026 multi-stage "Blackbird" filter.

## What this means for our chain (ranked)

1. **Add new filters beside sinc-Mx and sinc-Ll**, never in their place.
2. **The right-sized filter (C1): not built, for now; the recipe is in [`short-filter-recipe.md`](short-filter-recipe.md).** If it is wanted, null it against sinc-Mx on the library; if the residual (content in
   21.0–22.05 kHz) is below the noise-shaped 24-bit floor for most tracks, it is the same filter at 1/86 of the cost,
   latency and ringing. Then ABX it (topic 05).
3. **For any new long filter use a Kaiser window** with β = πD/2 and D from A = 13.64·D + 10 log10 D + 3.9 dB (13.53 at 200 dB, 17.85 at 260 dB), never a
   flat-top or a Gaussian. An ultraspherical window saves a further 1.4–2 % at 200–260 dB and is not worth a new code path. Verify on a ≥ 16× grid, ship a hashed
   table computed in extended precision ([`design-numerics.md`](design-numerics.md) §7).
4. **If a narrow transition is kept as a requirement, realise it multistage** (8–16× less arithmetic, topic 03) and, if
   length matters, as a relaxed-passband minimax first stage (28 % fewer taps than Kaiser; C3).
5. **Treat the 20–22.05 kHz band as the real design decision** (pass, roll off, or cut, and where); length follows from
   it, not the other way round.

## Deep documents

| File | What is in it | Read it if you |
|---|---|---|
| [`short-filter-recipe.md`](short-filter-recipe.md) | How to make C1's taps (with their checksum) and add them to a program | are asked to add the short filter |
| [`window-method.md`](window-method.md) | The tail-integral law with derivation and checks; D(A) for 40 windows at 60–260 dB; every family's defining optimisation; which statements of the engineering notes it supersedes | design or choose a window |
| [`optimal-design-methods.md`](optimal-design-methods.md) | Least squares, spline transitions (Lanczos as a special case), Remez and its scalable versions, PCLS, Nyquist/half-band, frequency sampling and whole-track FFT; designs to 326 dB; how to reach a million taps | need something better than a window |
| [`constrained-and-structured-designs.md`](constrained-and-structured-designs.md) | Eigenfilters, linear programming at 200 dB, Nyquist and time-domain constraints and what each costs, masking and cascades, what is convex | need a constraint a window cannot express, or fewer multiplications |
| [`tap-count-laws.md`](tap-count-laws.md) | The minimax length theorem and its checks; Kaiser, Herrmann, Bellanger, harris, Ichige against it; what 1,048,560 taps buy at 44.1k and 48k | size a filter |
| [`hqplayer-filters-analysed.md`](hqplayer-filters-analysed.md) | sinc-Mx and sinc-Ll from the manual and third-party measurements; what the length buys; the efficiency of fixed windows | want to know what HQPlayer's long filters do |
| [`million-tap-class.md`](million-tap-class.md) | Chord WTA, PGGB (2025 and 2026), HQPlayer; the band-limited theorem; L2 vs L∞; diminishing returns; ringing cost | judge long-filter claims |
| [`design-numerics.md`](design-numerics.md) | Tap accuracy vs mpmath, the real −265 dB floor, symmetry, normalisation, FFT verification and grid density, extended-precision design, a recipe | generate or verify a table |
| [`candidates-and-open-questions.md`](candidates-and-open-questions.md) | Seven ranked candidates with numbers and the test that decides each; open questions | plan the next experiment |
| [`sources.md`](sources.md), [still to read](../still-to-read.md), `scripts/` | Every source with how much was read; what could not be obtained and how to get it; the scripts behind every "computed here" number, the outputs in `scripts/out/` | check a claim |
| [`examination.md`](examination.md) | What the examination found wrong or missing, what was changed, what stays open | judge how far to trust this topic |

Neighbours: sampling theory topic 01 (`../01-sampling-theory/`), polyphase/FFT structures topic 03, phase and minimum phase
topic 04, audibility topic 05, HQPlayer as a product topic 09, run-time numerics topic 10, ADC-side filters topic 12.
