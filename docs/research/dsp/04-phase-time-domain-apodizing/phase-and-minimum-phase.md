# Phase: linear, minimum, maximum, intermediate; how to build a minimum-phase FIR, and what it costs

**Summary.** Every causal stable filter is its minimum-phase version times an all-pass; the phase choice only moves
energy in time, never changes |H|. A minimum-phase FIR of the *same* |H| as a length-N linear-phase FIR is also
length N (zero reflection keeps the degree); the "tail beyond N" seen in practice is cepstral aliasing, which
shrinks with FFT size (computed: -22 dB of energy at 4xN, -92 dB at 4112xN). Designing through |H|^2 instead gives
a filter about 0.8x as long for the same specification (computed; literature: 0.5-0.75x), at the price of designing
G = |H|^2 to twice the stopband in dB, which double precision and Remez cannot do much beyond 140-150 dB. Root
finding fails from about 255 taps; the cepstral (Kolmogorov / discrete Hilbert) route with an FFT of 64-256x the
length is the practical method. At 44.1k a minimum-phase sharp filter of ordinary design delays 20 kHz by 180-520 us more
than 100 Hz and turns 15 kHz by 65-95 degrees; at 96k the same is 7 us.

**Contents**
1. Definitions and the factorisation H = H_min · H_ap
2. Group delay of a single zero, and why minimum phase means minimum delay
3. The Hilbert / cepstral relation
4. Every practical way to compute a minimum-phase FIR, compared on one target
5. |H|^2 against |H|: the exact length, stopband and numerical consequences
6. Intermediate ("mixed") and asymmetric phase
6a. Low-delay filters that are linear phase in the passband only
7. Group delay and phase distortion at audio frequencies, worked numbers
8. What this means for an upsampler, and pointers

Scripts: `scripts/minphase_methods.py`, `phase_groupdelay.py`, `minphase_lift.py` (each with `.out`). Builds on the [engineering page on windowed sincs](../../engineering/windowed-sinc.md)
§1.1-1.3 [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)] (the cepstral recipe, scipy's `half=True` trap, the n_fft table for a 200 dB filter, SoX's
`-p` code); that material is not repeated here.

---

## 1. Definitions and the factorisation

Notation: `H(z) = Σ_{n=0}^{N-1} h[n] z^{-n}`, `H(e^{jω}) = |H(ω)| e^{jφ(ω)}`, group delay `τ(ω) = −dφ/dω` (in
samples; times `1/fs` for seconds). Zeros `z_k = r_k e^{jθ_k}`.

- **Linear phase.** `h[n] = ±h[N−1−n]`. Then `H(e^{jω}) = A(ω) e^{−jω(N−1)/2}` (times `j` for antisymmetric
  types) with real, signed `A(ω)`. `τ = (N−1)/2` at every frequency where `A ≠ 0`; the phase jumps by π where `A`
  changes sign (inside the stopband only, for a low-pass). Zeros come in reciprocal pairs `z_k, 1/z_k*` or sit on
  the unit circle. Four types (odd/even N, symmetric/antisymmetric) as in any text [oppenheim-schafer, secondary
  via dve2000]; an audio low-pass is type I (odd N) or II (even N; forced zero at ω = π).
- **Minimum phase.** All zeros on or inside the unit circle (`r_k ≤ 1`). Equivalent statements, for a given
  `|H|`: (i) the smallest group delay at every frequency (§2), (ii) the largest partial energy
  `E(n) = Σ_{m≤n} h[m]^2` for every n (Robinson's energy-delay property; computed here for a 255-tap filter: the
  minimum-phase version holds 69 % of its energy in the first 10 samples, the linear-phase one 0 %,
  `minphase_methods.out` §C), (iii) the complex cepstrum is causal (§3).
- **Maximum phase.** All zeros outside (or on) the circle: the time reverse of a minimum-phase filter. All the
  energy comes *late*; a maximum-phase low-pass has only pre-response.
- **Mixed / intermediate phase.** Anything in between. "Intermediate phase" in audio software (SoX `-p`,
  HQPlayer `-ip`) is a specific *interpolation* between the linear and minimum phase responses (§6).
- **"Asymmetric".** A vendor word (HQPlayer `asymFIR`, TI's "Asymmetric FIR Interpolation Filter", dCS "asymmetrical")
  for an impulse response whose peak is not centred: any mixed-phase design. It has no single technical meaning.

**Factorisation.** For any causal, stable rational `H` (FIR included) [oppenheim-schafer]:

```
H(z) = H_min(z) · H_ap(z),     |H_ap(e^{jω})| = 1
```

Take every zero of `H` outside the circle, `z_k` with `r_k > 1`, replace it by `1/z_k*` in `H_min` (scaled by
`r_k` so that `|H|` is unchanged), and collect the factors `(z^{-1} − z_k*)/(1 − z_k z^{-1})`-type ratios in the
all-pass. Consequences used throughout:

1. **The minimum-phase equivalent of a length-N FIR is a length-N FIR.** Reflection moves zeros, it never adds any.
   A linear-phase low-pass has passband-ripple zeros in reciprocal pairs `(z_k, 1/z_k*)`; after reflection they
   become a *double* zero at `z_k`. Stopband zeros on the circle stay where they are.
2. **Phase choice is free in magnitude, never free in time.** Every phase version of a magnitude response has the
   same total energy and the same energy *spectrum*; it only redistributes when that energy arrives.
3. **Any filter = minimum phase + all-pass**; so "how much pre-ringing" is entirely a statement about the all-pass
   part (for a linear-phase filter it is the all-pass that reflects half the zeros back outside).

## 2. Group delay of one zero, and why minimum phase is minimum delay

For one zero factor `(1 − r e^{jθ} e^{−jω})` (derived; the standard result):

```
τ_zero(ω) = (r^2 − r cos(ω−θ)) / (1 − 2 r cos(ω−θ) + r^2)        [samples]
```

- `r < 1` (inside): `τ` is negative near `ω = θ` (minimum value `−r/(1−r)`), at most `r/(1+r)`, under 1/2, elsewhere.

- `r > 1` (outside): `τ` is positive near `ω = θ` (peak `r/(r−1)`); far from θ it falls to `r/(r+1)`, about 1/2
  for a zero near the circle (and an inside zero's to `r/(1+r)`, the same 1/2, so far away the two differ by little).
- Reflecting a zero from `ρ = 1/r < 1` to `r > 1` multiplies by an all-pass whose delay is
  `(1 − ρ^2)/(1 − 2ρ cos(ω−θ) + ρ^2) > 0` at every ω. Hence **every reflection adds delay at every frequency**,
  and the all-inside configuration has the least group delay at every frequency: "minimum phase" is "minimum
  group delay". The added delay is concentrated near the zero's angle θ and grows as the zero approaches the
  circle (peak `(1+ρ)/(1−ρ)`).

This one formula is the whole mechanism behind an audio idea:
- A minimum-phase low-pass has its largest group delay at the band edge, so the band-edge energy arrives *last*: the
  ringing is all post-ringing (§7). The cause is the gain-phase relation of §3, not a zero at the edge: a low-pass has
  no zeros inside its transition band, and an inside zero *lowers* the delay near its own angle. The minimum phase is
  the Hilbert transform of `ln|H|`, so where `ln|H|` falls steeply the phase lag builds up and its slope, the delay,
  peaks. (Corrected: the text used to blame transition-band zeros.)

## 3. The Hilbert / cepstral relation

Write `log H(e^{jω}) = ln|H(ω)| + j φ(ω)`. Its inverse transform is the complex cepstrum `ĥ[n]`. For a minimum-phase
`H` with no zeros *on* the circle, `log H` is analytic outside the unit circle, so `ĥ[n] = 0` for `n < 0`
[oppenheim-schafer, via dve2000 §II]. A causal real sequence is fixed by its even part, hence

```
ĥ_min[n] = c[n]·u[n],   c = IDFT{ ln|H| } (real cepstrum),
u[0] = 1, u[n] = 2 for 0 < n < M/2, u[M/2] = 1, u[n] = 0 for n > M/2       (M = DFT length)
φ_min(ω) = −(1/2π) ∫ ln|H(e^{jλ})| cot((ω−λ)/2) dλ   (the discrete Hilbert transform; Cizek 1970)
```

and `h_min = IDFT{ exp(DFT{ĥ_min}) }` [dve2000 eqs. 9, 16-17]. This is the method known in geophysics as
Kolmogorov's (spectral factorisation by the logarithm), the one used by scipy `minimum_phase(method='homomorphic')`,
SoX's `lsx_fir_to_phase` and MATLAB `rceps`-based recipes [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)].

**Why it needs a large FFT, quantified.** A zero on the unit circle at angle `θ_k` contributes
`−e^{jnθ_k}/n` to the cepstrum for all `n > 0`: it decays only as `1/n`. With `N_2` stopband zeros the cepstrum is
bounded by `N_2/n` (complex case), and the DFT of length `M` aliases the part beyond `M/2` back on to the start.
Damera-Venkata, Evans & McCaslin turn this into an FFT-length rule: the cepstral error `ε` at `n = M/2` is below
`2N_2/M`, so `M ≥ 2N_2/ε`; their example, 100 stopband zeros and `ε = 10^{-3}`, needs `M = 2^{18}` [dve2000,
Appendix eqs. 25-32]. scipy's default `n_fft = 2^ceil(log2(2(N−1)/0.01))` encodes the same `1/n` law [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)].
Zeros strictly inside the circle (the passband zeros) give a cepstrum that decays geometrically and do
not set the FFT size. The log of an exact zero is `−∞`: practical code floors `|H|` (−250 dB in [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)], `10^{-10}`
added to G in [dve2000 §III-A]).

## 4. Every practical method, compared on one target (computed here)

Target family: the minimum-phase factor `h` (length M) of a lifted linear-phase `G` of length `2M−1`, at the 2x stage
of a 44.1k upsampler (88.2k, passband 20 kHz, stopband 22.05 kHz). `err = max | |H|^2 − G | / max G`
(`minphase_methods.out` §A).

| M (h taps) | G stopband | roots (deflation) | cepstrum, FFT 16xM | 256xM | 4096xM | Bauer (n = 8xM) | Wilson (Newton) |
|---|---|---|---|---|---|---|---|
| 32 | −22 dB | 6e-9 | 1.6e-3 | 4.8e-5 | 1.5e-8 | 5.3e-4 | 5.1e-8 |
| 64 | −44 dB | 8.5e-4 | 1.1e-4 | 2.5e-7 | 1.0e-8 | 3.0e-4 | 7.2e-8 |
| 128 | −87 dB | **3.6e+26 (fails)** | 6.3e-5 | 2.4e-8 | 3.0e-9 | 1.3e-4 | 4.2e-9 |
| 256 | −167 dB | fails | 1.6e-5 | 2.6e-6 | 4.4e-9 | 5.3e-5 | 1.4e-8 |
| 512 | −288 dB | fails | 1.3e-4 | 3.1e-6 | 7.7e-7 | (too slow) | 2.6e-4 (not converged in 60 steps) |
| 1024 | −289 dB | – | 3.7e-5 | 7.9e-7 | 5.9e-7 | – | – |

In every successful case the factor's stopband in dB is exactly half of G's (G −166.7 dB → h −83.4 dB at M = 256).

**The methods, their history, and how they fail.**

1. **Root finding and zero selection** ("polynomial deflation and inflation"): Herrmann & Schüssler 1970 design
   G, find its roots, keep one of each pair; Chen & Parks 1986 refine it ("direct factorization") [herrmann-
   schuessler1970, chen-parks1986, both secondary via dve2000]. Fails catastrophically here from G = 255 taps
   (`err 3.6e26`): the roots of a high-degree polynomial with clustered *double* zeros on the unit circle are
   ill-conditioned (a double root perturbed by ε moves by ~√ε), and multiplying the kept roots back together
   ("inflation") amplifies the errors. Damera-Venkata et al. call the errors "catastrophic" [dve2000 §I]. Not usable at
   audio lengths.
2. **Cepstral / discrete Hilbert transform** (Kolmogorov; for FIR design Boite & Leich 1981 via spectral
   factorisation of the cepstrum, Mian & Nainer 1982 by time-domain recursion, Damera-Venkata, Evans & McCaslin 2000
   by the DHT with the FFT-size bound) [boite-leich1981, mian-nainer1982 (both secondary via dve2000), dve2000].
   Non-iterative, O(M log M), accuracy set by one parameter (the FFT size). The only method here that works at
   every length; the remaining error at very large FFTs is the `log` floor and double rounding. **Recommended.**
   (The [engineering page on windowed sincs](../../engineering/windowed-sinc.md) could not identify a "Mian" paper on filters; the likely source of that name is this Mian & Nainer
   minimum-phase design paper, IEEE Trans. CAS 29(5):327-331, 1982, not a paper on ringing audibility. The "Dunn"
   the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) paired with it is Dunn 1998, AES preprint 4734, found and read in this topic: it is about passband-ripple
   echoes, `passband-ripple-echoes.md` [dunn1998].)
3. **Bauer (1955)**: the last row of the Cholesky factor of the `n×n` Toeplitz autocorrelation matrix tends to the
   spectral factor as `n → ∞` [sayed-kailath2001 §2]. Convergence is exponential when the spectrum has no zeros on the
   circle, but a low-pass G has them, and convergence becomes algebraic: computed error 5e-3 at n = 2M, 5e-5 at 8M,
   9e-6 at 32M, each step costing O(n^3) dense (O(n^2) with the Schur algorithm [sayed-kailath2001 Remark 2]).
   Correct but far too slow at audio lengths.
4. **Wilson (1969)**: Newton-Raphson on `h ⋆ h_rev = r`; if started from a minimum-phase guess every iterate stays
   minimum phase [wilson1969 via sayed-kailath2001 Appendix]. Quadratic convergence for spectra without unit-circle
   zeros; with them it slows: computed, 59 steps reach 1e-8 up to M = 256 but only 2.6e-4 at M = 512 from a naive
   start, at O(M^3) per step. **Orchard & Willson (2003)** analyse exactly this case (a linear-phase filter with double
   zeros on the unit circle), give a Newton-Raphson scheme that handles it, and compare it with root finding
   [orchard-willson2003, abstract only; the paper was not read, see [still to read](../still-to-read.md)].
5. **The |H| route**: take an ordinary linear-phase design and apply the cepstrum to `log|H|` directly (scipy
   `half=False`, SoX). Same machinery as 2, different target: see §5.

## 5. |H|^2 against |H|: exact consequences

Two different problems are both called "making a filter minimum phase":

**(a) Convert a given filter (the |H| route).** Input: a linear-phase `h` of length N with `|H|`. Output: the
minimum-phase filter with *exactly* the same `|H|`, also of length N (§1 point 1). Computed for N = 255, 119 dB
(`minphase_methods.out` §C):

| FFT size | energy beyond N (aliasing) | passband ripple after truncating to N | stopband |
|---|---|---|---|
| 4×N | −22.2 dB | 0.111 dB (original 0.0019) | −111.1 dB |
| 16×N | −39.8 dB | 0.0042 dB | −118.2 dB |
| 64×N | −52.8 dB | 0.0020 dB | −118.9 dB |
| 257×N | −74.6 dB | 0.0019 dB | −118.8 dB |
| 4112×N | −91.6 dB | 0.0019 dB | −118.9 dB |

The energy beyond N is the cepstral aliasing error of §3, not a property of the ideal filter, and it falls without
limit as the FFT grows. This corrects the [engineering page on windowed sincs](../../engineering/windowed-sinc.md), which attributes the passband error after truncation to "the
ideal minimum-phase response [being] longer than N". In practice that page's recipe (FFT ≥ 50-200× N, log floor)
is still the right one; only the explanation changes.

What the |H| route does *not* do is use the length well: each pair of reciprocal passband zeros becomes a double
zero, so a length-N minimum-phase filter made this way is no better in magnitude than the linear-phase one.

**(b) Design for a magnitude specification (the |H|^2 route).** Herrmann & Schüssler (1970): design a linear-phase
`G` of length `2M−1` approximating `|H_target|^2`, lift it by its stopband ripple so `G ≥ 0`, factor
[herrmann-schuessler1970 via dve2000]. Specification transfer (Damera-Venkata et al. eqs. 10-11, from Chen-Parks): to
get minimum-phase ripples `δ_p, δ_s`, G needs about `δ_pG ≈ 2δ_p` and `δ_sG ≈ δ_s^2/2` [dve2000 §III-A]. In dB:

```
A_s(G) ≈ 2·A_s(h) + 3 dB          (stopband attenuation doubles)
ripple_pp(G) ≈ 2·ripple_pp(h)     (in dB, small ripple)
```

Lengths, equiripple both ways, same specification (computed, `minphase_methods.out` §B, normalised edges 0.20/0.25):

| passband ripple, stopband | linear phase N | minimum phase M via \|H\|² | M/N |
|---|---|---|---|
| 0.1 dB, 60 dB | 59 | 47 | 0.80 |
| 0.1 dB, 80 dB | 71 | 57 | 0.80 |
| 0.01 dB, 80 dB | 85 | 67 | 0.79 |
| 0.05 dB, 90 dB | 81 | 67 | 0.83 |
| 0.01 dB, 100 dB | 97 | – (Remez fails on G: weight ratio 2.3e7) | – |

So the optimal minimum-phase filter is about **20 % shorter** for audio-like specifications. Leistner & Parks (1975)
give "one-half to three-fourths" [leistner-parks1975 via dve2000]; the larger savings occur for designs dominated by
passband ripple, the smaller for designs dominated by stopband depth, which is the audio case. Damera-Venkata's own
example: a 649-tap G gives a 325-tap optimal minimum-phase filter with `δ_p = 0.00083, δ_s = 8.2e-5` (≈ 82 dB)
[dve2000 §IV-A].

**The numerical wall.** G must be designed to `2A + 3` dB. A 120 dB minimum-phase filter needs a 243 dB G; a 150 dB
one needs 303 dB, at the edge of double precision (unit roundoff 1.1e-16 = −319 dB, and an FFT of G adds error of
order `ε·√log M`). Remez additionally fails to converge for the weight ratios involved (computed failure at
0.01 dB / 100 dB). Consequence: **for 150-200 dB filters such as an upsampler's, the |H|^2 route is impractical in
double precision; use the |H| route** (design the best linear-phase filter, convert by cepstrum with a big FFT) and
accept that the result is about 1.25× longer than an optimal minimum-phase design would be. Long-double or
double-double arithmetic for G would lift this limit (an experiment, not done here).

**The length ratio, in closed form** (derived here from the Kaiser/Herrmann length estimate, in which N grows with
`−log(δ_p δ_s)`, and the ripple transfer above):

```
M/N ≈ ½ · [log(1/δ_p) + 2·log(1/δ_s)] / [log(1/δ_p) + log(1/δ_s)]
```

It gives 0.80, 0.84, 0.79 and 0.83 for the four rows of the table (computed there: 0.80, 0.80, 0.79, 0.83), tends to 1/2
when the passband ripple sets the length and to 1 when the stopband does, and so contains Leistner & Parks' range. For
±10⁻⁶ dB and 180 dB it is 0.78. At equal length an optimal minimum-phase filter is therefore never worse than a
linear-phase one. (This replaces a paragraph that said the opposite, "a length-M budget yields half the dB", and used it
to explain datasheet attenuations. Cirrus's datasheets even list the minimum-phase mode with *more* attenuation.)

**The lift: an exact cure for the slow cepstrum (computed, `minphase_lift.out`).** Factor `|H|² + e²` instead of `|H|²`.
Adding `e²` only changes the centre tap of the autocorrelation, so the factor still has exactly N taps, and it has no
zero on the circle, so its cepstrum decays geometrically instead of as `1/n`. The stopband becomes `√(|H|²+e²)`: 3 dB
worse when `e` equals the stopband ripple, 0.4 dB when it is a third of it.

| 255-tap Remez, 119 dB; FFT | direct: error of the magnitude, whole band | lift, e = stopband | lift, e = stopband/3 |
|---|---|---|---|
| 4×N | −37 dB | −87 dB | −66 dB |
| 16×N | −67 dB | −124 dB | −109 dB |
| 64×N | −122 dB | −225 dB | −164 dB |
| 256×N | −122 dB | −291 dB | −294 dB |

**Exponential weighting, the textbook alternative, is not exact** (`minphase_weighting.out`). Oppenheim & Schafer's cure, used by Pei &
Lin (2005), multiplies h[n] by αⁿ to pull the unit-circle zeros inside, takes the minimum-phase part and divides by αⁿ again. They state that
the magnitude stays "exactly the same" [pei-lin2005]. It does not: a zero *outside* the circle, at radius r, comes back at 1/(α²r) instead of 1/r.
Computed with αᴺ = 0.977: a gain error of 0.1 dB, which can be corrected, and a residual ripple of ±0.01 dB (255 taps) or
±0.001 dB (4,095 taps) that no FFT length removes. Plain conversion at 64×N is a hundred times better or more; so is the lift.

So a lifted conversion with an FFT of 64×N is better than an unlifted one with 256×N. For a million taps that is the
difference between an FFT of 2^26 and one of 2^28. The idea is old: Herrmann & Schüssler's
"lifting" does it to make G non-negative, and Olivier & Barnard 2023 show that a slightly *larger* lift than the ripple
is what makes long filters factor accurately [olivier2023, read in full]. Using it to convert a finished |H| filter is
the same step.

## 6. Intermediate ("mixed") and asymmetric phase

**The blend, in SoX.** It builds `φ_p = p·φ_lin + (1−p)·φ_min` on the unwrapped phases. SoX's scale
is **not** p = phase/100: its source has `phase1 = (phase > 50 ? 100 − phase : phase)/50`, so `-p 0` is minimum, `-p 25`
(the `-I` option) is **p = 0.5**, `-p 50` is linear, and 50-100 is the time-reversed mirror, 100 being maximum phase
[sox-src `effects_i_dsp.c`, read; [engineering page on windowed sincs](../../engineering/windowed-sinc.md) and topic 03 agree]. Since group delay is linear in φ:

```
τ_p(ω) = p·τ_lin + (1 − p)·τ_min(ω)            (identity)
```

The band-edge delay excess shrinks by the factor `(1 − p)`, and a pre-response appears whose length scales with p.
Computed (`phase_groupdelay.out`; 88.2k, 20-22.05k, 120 dB; extents before / after the peak in µs):

| p | > −40 dB | > −60 dB | > −100 dB |
|---|---|---|---|
| 0 (minimum) | 57 / 1519 | 68 / 2234 | 79 / 3027 |
| 0.25 (SoX `-p 12.5`) | 45 / 1270 | 136 / 1939 | 998 / 2687 |
| 0.5 (SoX `-I` = `-p 25`) | 45 / 1009 | 510 / 1576 | 1259 / 2358 |
| 1 (linear, SoX `-p 50`) | 488 / 488 | 1032 / 1032 | 1678 / 1678 |

(The "pre" extents of p = 0 are the rising edge of the main lobe, not ringing.) So p = 0.25 keeps the pre-response
above −60 dB to about 0.14 ms, against 1.0 ms for linear phase, while cutting the post-response above −60 dB from 2.2
to 1.9 ms. Note also that **the minimum-phase post-ring is about as long as the linear-phase ring on both sides together** (2.23 ms
against 2 × 1.03 ms above −60 dB; 3.03 against 2 × 1.68 ms above −100 dB): the band-edge energy is not removed, only
moved. The product (ring above −100 dB, both sides) × (transition width) is 6.0-8.3 for every phase and for six
transitions from 0.55 to 12 kHz wide (120 dB Kaiser, `tail_and_shape.out` §2): phase moves the ring, only the transition
shortens it (Ayre's statement that "the post-ringing of a 'Minimum Phase' filter is greater than that
of a 'Linear Phase' filter with the same frequency response" [ayre-mp-wp] is consistent with this).

**Other mixed-phase constructions in use.**
- **Constrained passband group delay** (AKM's "Low-dispersion Short Delay Filter": group delay 10/fs with a specified
  ripple ΔGD ±0.035/fs in the passband [ak4497, ak4493]). The impulse peak is early (10 samples instead of ~29 for
  the linear-phase "sharp"), yet the passband delay is nearly constant: a design with linear phase *in the passband*
  and arbitrary phase in the transition band. A general way to design such filters is complex Chebyshev
  approximation with a phase target only over the passband (Karam & McClellan 1995, cited by dve2000; MATLAB's `cfirpm`); it is
  designed and measured in §6a below. Other routes: maximally flat designs with M flat derivatives of the magnitude, L of the group delay and K zeros
  at Nyquist (Selesnick & Burrus 1998, stated in [little2002]), maximally flat low-delay designs with prescribed stopband zeros, proposed precisely to avoid "echoes in the impulse response and ringing in
  the step response" of equiripple filters [mori-aikawa2004, read in part], or least
  squares with a delay target below the passband delay. See `dac-chip-filter-menus.md`.
- **Chained minimum- and linear-phase stages** (Cirrus Logic GB 2 613 064: a tunable chain trading latency, pre- and
  post-ringing [[engineering page on patents](../../engineering/patents.md)]).
- **Frequency-split phase**: linear phase below a crossover (e.g. 10 kHz), minimum phase above, so that pre-response
  is removed only where the band edge rings; reported by a user who rebuilt a Meridian filter this way
  [mrapodizer-2011] (forum-class; construction: an all-pass that equals the minimum-phase excess phase above the
  crossover and is flat below, the same family as the first bullet).
- **Maximum phase** (time-reversed minimum phase: all pre-response): used only as a test condition; in Howard's 2006
  informal blind comparison of seven filters it was the one the listeners identified with confidence
  [sph-ringing-false] (topic 05 for the evidence).
- **HQPlayer**: `asymFIR` ("shorter pre-ringing and longer post-ringing. Modifies phase response, but not as much as
  minimum phase FIR") and the `-ip` variants of poly-sinc-long and the hires filters ("small pre-ringing and longer
  post-ringing") [hqp-manual-631 §4.6]. How they are built is not published. Measured from outside at 44.1k → 705.6k [sautium-atlas],
  ring above −100 dB before / after the peak: poly-sinc-long -lp 1.6 / 1.6 ms, -ip 1.3 / 2.0, -mp 0 / 3.1; ext2-hires 1.8 / 1.8,
  1.5 / 2.2 and 0 / 3.6. So HQPlayer's intermediate phase is a mild one: it keeps about 80 % of the linear filter's pre-ring.

## 6a. Low-delay filters that are linear phase in the passband only (computed here, `low_delay.out`)

Minimum phase removes the pre-ring and pays with dispersion inside the audio band. The alternative asks for a constant delay D
over the passband, D shorter than half the length, and leaves the phase of the transition band free. Designed here
by complex Chebyshev approximation (iteratively reweighted least squares). A 2x stage at 88.2k for a 44.1k source; delays in input
samples (22.7 µs); "spread" is the variation of group delay from 0 to the passband edge.

*Edges of AKM's "low-dispersion short-delay" preset (18.4 / 25.7 kHz):*

| Design | taps | ripple | stopband | spread | ring before / after the peak, > −60 dB | step over / undershoot |
|---|---|---|---|---|---|---|
| linear phase, delay 10 | 41 | ±0.066 dB | −77 dB | 0 | 0.22 / 0.22 ms | 7.0 / 7.0 % |
| minimum phase | 41 | ±0.066 | −77 | **3.3 samples** | 0.05 / 0.36 | 20.8 / 0 |
| passband-linear, delay 10 | 49 | ±0.023 | −86 | 0.19 | 0.21 / 0.31 | 7.9 / 6.6 |
| passband-linear, delay 10 | 57 | ±0.009 | −94 | 0.11 | 0.21 / 0.39 | 8.5 / 6.2 |
| passband-linear, delay 5 | 49 | ±0.063 | −78 | 0.19 | 0.12 / 0.43 | 11.3 / 5.4 |

*A sharper filter (20.0 / 24.1 kHz, 103 taps):*

| Design | ripple | stopband | spread | ring before / after, > −60 dB | > −80 dB | overshoot |
|---|---|---|---|---|---|---|
| linear phase, delay 25.5 | ±0.005 dB | −99 dB | 0 | 0.48 / 0.48 ms | 0.56 / 0.56 | 7.2 % |
| minimum phase | ±0.005 | −99 | **7.4 samples** | 0.06 / 0.84 | 0.07 / 0.98 | 22.6 % |
| passband-linear, delay 20 | ±0.006 | −98 | 0.15 | 0.38 / 0.59 | 0.45 / 0.70 | 7.7 % |
| passband-linear, delay 15 | ±0.010 | −94 | 0.12 | 0.32 / 0.73 | 0.34 / 0.82 | 8.2 % |
| passband-linear, delay 10 | ±0.025 | −86 | 0.39 | 0.22 / 0.89 | 0.23 / 0.93 | 9.1 % |

Reading:
- **AKM's figures are what this method gives.** The datasheet's ±0.035/fs is a spread of 0.07 samples; at delay 10 that takes
  between 57 taps (0.11) and 65 taps (0.02), and gives 94-101 dB, better than the datasheet's 80 dB. A plain linear-phase filter with that
  delay (41 taps, first row) comes within 3 dB of the same specification, so delay 10/fs by itself does not show the phase; the non-zero ΔGD does.
- **It halves the pre-ring for almost no in-band phase error.** At delay 10 the sharp filter's pre-ring above −60 dB falls from 0.48 to 0.22 ms
  with a spread of 0.4 samples (9 µs) instead of minimum phase's 7.4 (169 µs), and the overshoot stays near 9 %, not 23 %.
- **The price is accuracy at a given length**: from delay 25.5 to 10 the ripple grows five times and the stopband loses 13 dB. More taps
  buy it back (127 taps: ±0.010 dB, −94 dB).
- **At an apodizer's edge (20.0 / 22.05 kHz) it is dearer.** 207 taps: linear phase 0.88 ms each side above −60 dB, ±0.005 dB, −101 dB. Delay 20
  with 255 taps: 0.44 / 2.17 ms, ±0.009 dB, −94.5 dB, spread 0.5 samples, where minimum phase has a spread of 16.6 samples (377 µs).
- **The pre-response can be no longer than D.** The total ring is not reduced; what leaves the front arrives at the back.
- It is a fixed linear filter with no exotic step, so it is a candidate beside the intermediate-phase blend of §6: the blend
  spreads its phase error over the whole band, this one keeps the audio band linear and puts the error in the transition.

## 7. Group delay and phase distortion at audio frequencies (computed here)

Minimum-phase versions (cepstral, FFT 2^20) of Kaiser designs at 88.2k, 120 dB, for a 44.1k source. Group delay in µs
(`phase_groupdelay.out`):

| Design (44.1k source) | 100 Hz | 5 kHz | 10 kHz | 15 kHz | 18 kHz | 19 kHz | 20 kHz | excess 20k−100 Hz | phase vs pure delay at 10k / 15k / 20k |
|---|---|---|---|---|---|---|---|---|---|
| sharp 20.0-22.05k (linear version: 1905 µs flat) | 60 | 65 | 80 | 127 | 220 | 298 | 478 | **417 µs** | −21° / −90° / −384° |
| sharp 21.0-22.05k | 62 | 66 | 81 | 128 | 216 | 287 | 432 | 371 µs | −21° / −90° / −370° |
| half-band 20.0-24.1k (chip "sharp") | 52 | 55 | 66 | 97 | 147 | 180 | 236 | 184 µs | −16° / −65° / −232° |
| apodizing 18.5-22.05k | 63 | 67 | 84 | 134 | 240 | 351 | 581 | **518 µs** | −22° / −95° / −440° |
| slow 15.7-28.2k (ESS-like), 90 dB | 32 | 34 | 40 | 56 | 82 | 96 | 109 | 77 µs | −9° / −35° / −119° |
| **96k source**, sharp 40-48k at 192k | 28 | 28 | 29 | 32 | 33 | 34 | 35 | **7 µs** | – |

Reading the table:
- Below about 5 kHz every minimum-phase filter is a pure delay to within a few degrees. All the dispersion sits in the
  top octave and grows toward the transition band (the gain-phase relation; §2-3).
- The steeper and lower the transition, the larger the dispersion: an apodizing minimum-phase filter (transition
  starting at 18.5 kHz) is the worst case in the band, 0.52 ms at 20 kHz. The half-band chip filter has less in-band
  dispersion because its transition is wider and higher.
- At 96k sources the same construction gives 7 µs: minimum phase is nearly free of in-band phase distortion once the
  transition band is above the audio band. This is the quantitative content of Craven's 2003 remark that minimum-phase
  designs "suffer from group delay variation" and that a higher sample rate "makes the tradeoff easier" [craven2003, abstract]. His own near-minimum-phase apodizers cost more: 3.3-4.6 µs at
  192k but 25 µs at 96k, which he calls disappointing [craven2004 Table 5, §3.6], because a gentle filter starts to attenuate at 20 kHz, not at 48.
- **A closed form for the steep case** (derived here from Bode's relation; it gives Craven's Table 1 to the last digit, `craven2004.out` §2). For a minimum-phase
  brickwall at f_c with A dB of attenuation above it,
  `τ(f) = (A·ln10/20) / (π²·f_c) / (1 − (f/f_c)²)`.
  At f_c = 22.05 kHz and 120 dB: 64 µs at dc, 358 µs at 20 kHz, i.e. 295 µs of dispersion, in the middle of the table's range. Dispersion is
  proportional to the attenuation in dB and, well below f_c, falls as 1/f_c³.
- For scale, analogue chain elements (computed): one 2nd-order Butterworth at 30 kHz has 1.5 µs of excess delay at
  20 kHz; eight in cascade (Stuart & Craven's Fig. 3 example of "otherwise blameless components" [stuart-craven2019])
  give 12 µs excess delay and −6.3 dB at 20 kHz; a 4th-order Bessel at 30 kHz is flat to 0.01 µs. A digital
  minimum-phase filter at 44.1k is 30-40 times more dispersive at 20 kHz than that whole analogue cascade.

Whether 100-500 µs of top-octave group delay distortion is audible is topic 05's question (thresholds of Blauert &
Laws, Preis & Bloom, Lipshitz et al. are cited in the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) and were not read there either). This document only
supplies the numbers.

## 8. What this means for an upsampler

1. **Make minimum- and intermediate-phase tables offline by the |H| route**, cepstrum with FFT ≥ 256× the length and a
   −250 dB floor, or 64× the length with the lift of §5, from the best linear-phase design; verify |H| and the energy beyond N (should be below the target
   stopband). For a million-tap filter that means FFTs of 2^28 (2^26 with the lift); it is an offline job (memory ~4 GiB complex),
   and the result is stored, never computed at start-up. A test at smaller N plus the 1/n law is enough to predict
   the error (§3).
2. **Minimum phase only buys time where the band edge is in the audio band.** For 88.2k+ sources the in-band
   dispersion is a few µs either way; the choice there is about the length of the far-ultrasonic ringing only.
3. **For 44.1k sources minimum phase costs 0.2-0.5 ms of top-octave dispersion** (more for steeper
   designs that still pass 20 kHz) and buys freedom from pre-ringing;
   intermediate phase at p = 0.25 (SoX `-p 12.5`) buys most of the pre-ring reduction with 75 % of the dispersion;
   p = 0.75 would buy a small part of it with 25 %.
4. **The |H|^2 route is the one to use for short filters** (a few hundred taps, ≤ 120 dB; e.g. an apodizing stage or
   a minimum-phase 2x first stage), where it gives the optimal 20 % shorter filter.
5. An honest implementation states which construction a "min-phase" filter uses, since the three in circulation (|H|
   conversion, |H|^2 factorisation, intermediate interpolation) give different lengths and different impulse shapes.

Pointers: filter design methods in general, `../02-fir-design-long-filters/`; source-level detail of SoX, r8brain and
libsamplerate's phase options, `../03-multirate-structures-and-src-code/`; audibility of phase and group delay,
`../05-psychoacoustics-audibility/`; HQPlayer's own phase variants, `../09-hqplayer-and-commercial-upsamplers/`.
