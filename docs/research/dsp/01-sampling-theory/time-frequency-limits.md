# The time-frequency limit on any reconstruction filter

**Summary.** No finite filter can be both short and sharp: if its impulse response lasts N samples and its transition
band is Δf wide, the best achievable ripple (pass and stop equal) is asymptotically δ ≈ e^{-πD/2}/(π√D) with
D = N·Δf/fs. For an edge at fs/4 this is a theorem with its constant (Eremenko-Yuditskii 2007); for an edge anywhere
the exponent is Fuchs' theorem, worked out for filters by Shen and Strang (1999), and the constant is
Eremenko-Yuditskii 2011. The Kaiser window is asymptotically exactly a factor 2 (6.02 dB) above the limit
(Fuchs-Kaiser-Landau, via Shen-Strang), which costs only 7 % in length at 100 dB and 3 % at 200 dB. Computed checks agree:
Parks-McClellan designs sit on the theorem, the best Kaiser window 5-6 dB above it. So filter
length is fixed by (depth, transition width) to within a few percent whatever the design method; a "million-tap"
filter is a decision to make the transition about 9 Hz wide, nothing else.

## Contents
1. Three uncertainty statements that matter for filters
2. The minimax limit, derived from Eremenko-Yuditskii
3. Numerical checks (Kaiser, DPSS, Parks-McClellan against the limit)
4. The limit in audio numbers: taps per transition and depth
5. The time-domain side: ringing length is the same trade
6. What this means for our chain
7. Limits

---

## 1. Three uncertainty statements

1. **Heisenberg-Gabor** (standard; not from a read source): for any finite-energy signal the rms duration and rms
   bandwidth satisfy `σ_t · σ_ω ≥ 1/2`. True but weak for filter design: it concerns second moments, while a filter
   specification is a sup-norm statement about the spectrum outside a band.
2. **Slepian concentration** (energy form): among signals of duration τ, the largest fraction of energy inside
   [-W, W] is the top prolate eigenvalue `λ₀(c)`, `c = πWτ`, and `1 - λ₀ ~ 4√(πc)·e^{-2c}` as c grows (Slepian 1965,
   original not read; **checked numerically here**, `scripts/slepian_lambda0.py`, 40-digit Nyström: the ratio of the
   true 1 − λ₀ to this formula is 0.65, 0.86, 0.94, 0.954, 0.968 at c = 2, 4, 8, 10, 14, approaching 1 with an error
   of about 0.45/c, so the constant 4√(πc) is right). The discrete prolate (DPSS)
   window attains it; the Kaiser window approximates it [[engineering page on windowed sincs](../../engineering/windowed-sinc.md); slepian1976 Appendix]. Reading the main
   lobe width 2W as the transition width Δf gives `c = πΔf τ/2 = πD/2`: energy leakage ~ e^{-πD}, amplitude
   ~ e^{-πD/2}.
3. **Minimax (sup-norm) form**: §2. This is the one that matches a filter specification.

## 2. The minimax limit, derived

**Theorem (Eremenko-Yuditskii 2007, Thm 2).** Let L(A) be the error of the best uniform approximation of sgn(x) on
`(-∞, -A] ∪ [A, ∞)` by entire functions of exponential type 1. Then `lim_{A→∞} √A·e^{A}·L(A) = √(2/π)`
[eremenko-yuditskii2007 Theorem 2]. (Their Theorem 1 is the polynomial version on [-1, -a] ∪ [a, 1]:
`L_m(a) ~ ((1-a)/√(πa))·((1-a)/(1+a))^m/√m` **for polynomials of degree at most 2m + 1**.)

**Rescaling to a filter (e).** A filter whose impulse response is supported on an interval of length τ seconds has a
frequency response H(f) that is an entire function of f of exponential type πτ (the Paley-Wiener theorem in the
frequency variable). An FIR of N taps at rate fs is the case τ = (N - 1)/fs. Near one band edge fc, with the
transition `[fc - Δf/2, fc + Δf/2]`, put `x = πτ(f - fc)` and `G(x) = 2H - 1`: G is of exponential type 1 and should
approximate sgn(x) (with the sign convention of a low-pass edge) on `|x| ≥ A = πτΔf/2 = πD/2`. A ripple δ in H is a
ripple 2δ in G, so the best possible equal ripple is

```
δ_opt(D) ≈ L(πD/2)/2 = e^{-πD/2} / (π √D)          (D = N·Δf/fs)                              (M)
A_opt(D) = -20 log10 δ_opt ≈ 13.64·D + 20 log10(π √D)   dB
```

Status of (M): it is an **asymptotic statement for an isolated edge** (large N at fixed D, so that the other edge and
the periodicity of a discrete-time response are far away on the x scale). A periodic FIR response is not a competitor
in the half-line problem, so (M) alone is not a bound for a real filter. The polynomial theorems below are.

### 2.1 The exact discrete statements

**Edge at fs/4 (theorem, with constant).** A linear-phase filter of N = 4m + 3 taps has a zero-phase response
`H = ½ + ½p(cos ω)` with p a polynomial of degree ≤ (N − 1)/2 = 2m + 1. With the transition centred on fs/4 the bands
are |x| ≥ a, `x = cos ω`, `a = sin(πΔf/fs)`, so the best ripple is L_m(a)/2 and Eremenko-Yuditskii's Theorem 1 gives

```
δ_opt = L_m(a)/2 ~ (1 − a)/(2√(πam)) · ((1 − a)/(1 + a))^m,      m = (N − 3)/4,  a = sin(πΔf/fs)          (M1)
```

as m → ∞. For small a, `((1−a)/(1+a))^m ≈ e^{−2am}` and `2am ≈ πD/2`, `√(πam) ≈ π√D/2`, which is (M) exactly, constant
included. The isolated-edge derivation and the discrete theorem agree. For wide transitions (M1) is the better formula:
the exponent is `ln((1+a)/(1−a)) = 2 artanh a > 2a`.

**Edge anywhere (Fuchs; Shen-Strang 1999; Eremenko-Yuditskii 2011).** Fuchs proved that the best uniform error of
degree-n polynomials approximating a function that is 1 on one interval and 0 on another satisfies
`A₋ n^{−1/2} e^{−nβ} ≤ δ_n ≤ A₊ n^{−1/2} e^{−nβ}`, for all n, with β the value of the Green function of the complement of
the two intervals at its critical point [shen-strang1999 Theorem 1, Lemma 1]. This *is* a rigorous two-sided bound for
every equal-ripple **linear-phase** FIR low-pass: no design method can change the exponent. Shen and Strang computed β for filters:

- edge at fs/4: `β = ln cot(ω_p/2)` [Lemma 3], the same exponent as in (M1);
- any edge: `β = Δω/2 + O(Δω²)` when Δω ≪ min(ω_m, π − ω_m), ω_m the middle of the transition [Theorem 5], i.e.
  nβ = πD/2 whatever the cutoff;
- hence `N ≃ (20 log₁₀ δ⁻¹ − 10 log₁₀ log₁₀ δ⁻¹) / (5 log₁₀e · Δω)`, 5 log₁₀e = 2.171, against Kaiser's empirical
  2.324, "about 7 %" too large as a slope [eqs. 7, 15, Remark 5]. The 2.171 is this page's 13.64/(2π), and the double
  logarithm is the √D of (M) solved for N.

They called the constant "a mathematically open problem". Eremenko and Yuditskii closed it: 2007 for the symmetric case,
2011 for two arbitrary intervals, where `√n e^{nβ} δ_n` does not converge but oscillates through a theta function of n
[eremenko-yuditskii2011 Theorem 1.1]. So **the result "derived here" as (M) is known**: Shen-Strang have the
exponent and the √ term, Eremenko-Yuditskii the constant. What this page adds is the rescaling to D and the numbers.

**The Kaiser window is exactly a factor 2 from optimal.** Fuchs, Kaiser and Landau proved, for large window parameter,
`δ_Kaiser ≃ √(8/(πΔω)) N^{−1/2} e^{−ΔωN/4}` [shen-strang1999 §V, citing their ref. 5]. With ΔωN = 2πD this is
`δ_Kaiser ≃ 2e^{−πD/2}/(π√D) = 2δ_opt`: **6.02 dB, whatever the depth**. That is the 5-6 dB of the tables below, and it fixes the
length penalty in closed form: ΔD = 6.02/(13.64 + 4.34/D), i.e. 0.42-0.43 for D = 6-20, which is 7 % at 100 dB, 3 % at
200 dB and 2 % at 300 dB. (The excess column in §4 falls faster, to 0.2 % at 300 dB, because Kaiser's 1974 straight line
is a fit made at lower depths and is optimistic beyond about 200 dB: compare its column with "Kaiser err" at D = 18.)

**The condition that was missing: the target is a pure delay (e).** (M), (M1) and Fuchs' bound all measure
`|H − 1|` in the passband, *phase included*. If only the magnitude is specified, a minimum-phase filter escapes them. Its
`|H|²` is a non-negative cosine polynomial of degree N − 1, twice that of the linear-phase filter, with ripple 2δ around 1 in
the passband and δ² in the stopband (the construction is Herrmann and Schüssler's of 1970, topic 04
`phase-and-minimum-phase.md` §4). With the rule that length follows the geometric mean of the two ripples (argued and
measured by topic 02, not a theorem with a constant), `√(δ·δ²) ~ e^{−πD}`, so

```
δ_min-phase ~ e^{−2πD/3}   against   δ_linear ~ e^{−πD/2}:      25 % fewer taps at equal ripple
```

and in general the length ratio is `ln(1/(δ_p δ_s²)) / (2 ln(1/(δ_p δ_s)))`, between 3/4 (equal ripples) and 1 (loose
passband). Topic 04 designed such filters: at 0.1 dB/60 dB, 0.1/80, 0.01/80 and 0.05/90 it measured length ratios of 0.80,
0.80, 0.79 and 0.83 [topic 04 `phase-and-minimum-phase.md`, the |H|² route]; the formula gives 0.79, 0.82, 0.78 and 0.82. The price is the phase
distortion near the edge.

**Checked** (`scripts/exam_minimax.py`; edge at fs/4, N = 4m + 3, D = (N − 1)Δf/fs, dB):

| N | D | theorem (M1) | isolated edge (M) | Remez | best Kaiser | Kaiser − (M) |
|---|---|---|---|---|---|---|
| 203 | 4 | -70.54 | -70.54 | -71.01 | -65.12 | 5.42 |
| 203 | 6 | -99.69 | -99.59 | -100.01 | -94.25 | 5.33 |
| 203 | 8 | -128.42 | -128.12 | (no convergence) | -122.10 | 6.02 |
| 203 | 10 | -156.98 | -156.38 | -157.01 | -150.26 | 6.12 |
| 403 | 4 | -70.53 | -70.54 | -71.00 | -65.16 | 5.38 |
| 403 | 6 | -99.60 | -99.59 | -99.93 | -94.09 | 5.50 |
| 403 | 8 | -128.19 | -128.12 | -128.39 | -122.15 | 5.98 |
| 403 | 10 | -156.52 | -156.38 | (no convergence) | -150.38 | 6.00 |

With D counted from N − 1 the optimal filter is **on the theorem within 0.03-0.5 dB**, converging as D grows, and the Kaiser
window tends to 6.0 dB above it. The optimum can lie *below* the formula: both are asymptotic values, not lower bounds.

**Error of using πD/2 as the exponent when the edge is elsewhere** (the critical Green-function value against Δω/2,
same script): 20-22.05 kHz at 705.6 kHz +0.06 dB at 200 dB; at 88.2 kHz +0.18 dB; 20-24.1 kHz at 705.6 kHz +0.22 dB. Only wide
transitions depart from it, and in the designer's favour: 20-60 kHz at 705.6 kHz +7.6 dB at 200 dB, so for the slow filters
used on high-rate sources the simple law overestimates the length by about 4 %.

**Why three routes agree.** Slepian's energy bound (§1.2), Kircheis-Potts-Tasche's windowed-sinc error bound
`N e^{-mπλ/(1+λ)}` = `N e^{-πD/2}` ([error-bounds.md](error-bounds.md) §2.3) and (M) all have the exponent πD/2 in
amplitude: 13.64 dB per unit of D. They differ only in the prefactor (polynomial in D or N). The exponent is the
time-frequency limit; the prefactor is what a design method can still win.

## 3. Numerical checks (computed here)

**Kaiser and DPSS windows at their best parameter** (`scripts/tbw_rate.py`, N = 2049, cutoff fs/4, worst of
passband and stopband error):

| D | Kaiser err (best β) | DPSS err (best NW) | (M) limit | Kaiser 1974 law 14.36D + 7.95 |
|---|---|---|---|---|
| 4 | -65.4 dB (β 6.26) | -66.8 (NW 2.05) | -70.5 | -65.4 |
| 6 | -94.0 (9.42) | -95.7 (3.04) | -99.6 | -94.1 |
| 8 | -122.3 (12.56) | -123.9 (4.04) | -128.1 | -122.8 |
| 10 | -150.4 (15.70) | -152.0 (5.03) | -156.4 | -151.5 |
| 12 | -176.0 (18.52) | -179.9 (6.03) | -184.5 | -180.3 |
| 14 | -206.3 (21.99) | -207.9 (7.02) | -212.4 | -209.0 |
| 16 | -234.1 (25.13) | -233.7 (7.95) | -240.3 | -237.7 |
| 18 | -261.8 (28.26) | -263.0 (9.02) | -268.1 | -266.4 |

(The (M) column for D = 14-18 is evaluated from the formula.) Local slopes: 14.0-14.4 dB per unit D for both windows,
matching 13.64 plus the 10/(D ln 10) dB contributed by the √D in the prefactor. **The best Kaiser β is πD/2 to within
0.3 % at every D (6.26 vs 6.28, 12.56 vs 12.57, 25.13 vs 25.13), and the best DPSS NW is D/2.** That is a clean
design rule: for an equal-ripple windowed sinc, choose the transition, then β = π·N·Δf/(2fs). (At D = 12 the Kaiser
optimiser stopped in a local minimum; the trend line passes -178.6.)

**Parks-McClellan against the limit** (`scripts/minimax_bound_check.py`; scipy `remez` only converges at moderate N):

| D | PM, N = 201 | PM, N = 401 | best Kaiser, N = 401 | (M) |
|---|---|---|---|---|
| 4 | -70.1 | -70.5 | -65.0 | -70.5 |
| 6 | -98.3 | -99.1 | -93.5 | -99.6 |
| 8 | -126.9 | -127.4 | -121.6 | -128.1 |
| 10 | -154.0 | (no convergence) | -149.7 | -156.4 |
| 12 | -182.7 | (no convergence) | -177.6 | -184.5 |

The optimal equiripple filter sits 0-2.4 dB above (M) in this table *(corrected: the text said
0-1.8)*. Almost all of that is the script's bookkeeping, not a real gap: it uses D = N·Δf/fs where the theorem has N − 1
and N = 4m + 1 taps, whose highest cosine is even about fs/4 and does not help, so the filter is no better than one of
N − 2 taps; at N = 201, D = 10 the two together are 2.0 dB of the 2.4. The table of §2.1, with N = 4m + 3, has the
optimum on the theorem. The Kaiser window is 5.5-6.9 dB worse than (M) at equal N here, against the exact asymptotic
6.02 dB of §2.1: a length penalty of only ΔD ≈ 0.4.

**Agreement with topic 02.** Topic 02 fitted length laws to full designs at 60-260 dB, including a
40-digit Remez to 254 dB and Filip's published 106k-tap design: minimax `D = (A − 14.5)/14.1`, the four parametric
window families `D ≈ (A − 8)/14.4` [topic 02 README items 2 and 4]. Evaluated against (M) (computed here, plain
arithmetic): at D = 4, 8, 13, 18 topic 02's minimax fit gives 70.9, 127.3, 197.8, 268.3 dB and (M) gives 70.5, 128.1,
198.5, 268.1 dB, **within 1 dB over the whole range**; its window fit gives 65.6, 123.2, 195.2, 267.2 dB, the same
0.9-5 dB window penalty as the tables above. So the analytic limit derived here from Eremenko-Yuditskii and topic 02's
measured minimax law are one law: the fit's slope 14.1 is 13.64 plus the local slope of the 20 log₁₀(π√D) prefactor.
Topic 02's statement that "the tail-integral law ... D at attenuation A does not depend on N" is the same fact as the
D-only form of (M) here. Two differences of wording, not of substance: topic 02's "minimax buys 2-8 % over the best
window" is my "Kaiser needs ΔD ≈ 0.4 more", and its 28-41 % gain from a relaxed passband is outside (M), which
assumes equal pass- and stopband error.

## 4. The limit in audio numbers

`scripts/tf_limit_table.py` (computed here): D from (M) and from Kaiser's law, and taps at 705.6 kHz for typical
44.1k-family transitions (to compare with the [engineering page on very long filters](../../engineering/very-long-filters.md), whose Kaiser D values are best-β measured, close to the
1974 law):

| Depth | D minimax | D Kaiser | excess | 20→22.05k | 21→22.05k | 21.8→22.05k | 50 Hz wide | 10 Hz wide |
|---|---|---|---|---|---|---|---|---|
| 100 dB | 6.03 | 6.41 | 6.3 % | 2,075 / 2,206 | 4,051 / 4,308 | 17,016 / 18,092 | 85k / 90k | 425k / 452k |
| 140 dB | 8.84 | 9.20 | 4.0 % | 3,042 / 3,165 | 5,940 / 6,179 | 24,946 / 25,954 | 125k / 130k | 624k / 649k |
| 160 dB | 10.26 | 10.59 | 3.2 % | 3,530 / 3,644 | 6,893 / 7,115 | 28,950 / 29,885 | 145k / 149k | 724k / 747k |
| 200 dB | 13.11 | 13.37 | 2.0 % | 4,513 / 4,603 | 8,810 / 8,987 | 37,004 / 37,747 | 185k / 189k | 925k / 944k |
| 300 dB | 20.30 | 20.34 | 0.2 % | 6,987 / 7,000 | 13,642 / 13,667 | 57,297 / 57,401 | 286k / 287k | 1.43M / 1.44M |

(cells: minimax taps / Kaiser taps.) And the other direction, the narrowest 200 dB transition a length can buy at
705.6k: 4,096 taps (5.8 ms) → 2.26 kHz; 65,536 (93 ms) → 141 Hz; 1,048,575 (1.49 s) → **8.8 Hz**; 16.8 M (23.8 s)
→ 0.55 Hz.

Readings:
1. **The window method is within 2-7 % of optimal length at the depths used** (and the excess shrinks with depth,
   because the prefactors matter less as the exponent grows). The [engineering page on very long filters](../../engineering/very-long-filters.md) estimated equiripple at 5 % shorter for
   equal ripple, which agrees; its "up to 30 % shorter" applies only to designs with a relaxed passband ripple, which
   (M) does not cover (it is an equal-ripple statement) and which bring Dunn's passband echoes (the [engineering page on windowed sincs](../../engineering/windowed-sinc.md)).
2. **HQPlayer's sinc-M** (a million taps, by its manual): its length can buy, at best, an 8.8 Hz transition at 200 dB.
   Measured from outside, its transition is placed below 22.05 kHz: −3 dB at 21.024 kHz (`../09-hqplayer-and-commercial-upsamplers/`).
3. **There is no design trick that beats (M)** for a single time-invariant *linear-phase* filter of that length (a
   minimum-phase one can be up to 25 % shorter for the same magnitude, §2.1): the exponent
   is a property of entire functions of exponential type, not of a design method. Ways around it change the problem:
   relax the passband ripple, accept aliasing/imaging in the transition (SoX `-a`, the [engineering page on windowed sincs](../../engineering/windowed-sinc.md)), use a
   time-varying or signal-adaptive reconstruction ([generalised-sampling.md](generalised-sampling.md) §6,
   [research-front.md](research-front.md)), or change the criterion from sup-norm to a weighted or perceptual one
   (topic 13's H∞ sampled-data designs, `../13-frontier-optimal-reconstruction/`).

## 5. The time-domain side

The same D governs ringing: a filter whose response changes from 1 to 0 over Δf must ring for about 1/Δf seconds,
because the transition is the spectrum of its tail. For a linear-phase design half of that is before the main peak.
The [engineering page on windowed sincs](../../engineering/windowed-sinc.md) tabulated ringing extents (a 200 dB, 1,048,575-tap Nyquist filter has pre-ringing above -144 dB for
504 ms). The uncertainty limit says this is not a property of a particular window: any filter that achieves a narrow
transition must have a long response, and the level of its tail at time t from the peak is set by how much transition
remains unresolved at that duration. Phase choices (minimum, intermediate) move the ringing in time but cannot
shorten it for the same magnitude response; that is topic 04's subject (`../04-phase-time-domain-apodizing/`).
Topic 04 makes the statement exact and agrees with it: the impulse response is `2f_c·sinc(2f_c t)·G(t)`, a tone at
the centre of the transition band under an envelope G that is the inverse transform of the transition shape, so
its length is ~1/Δf and its tail law is the transition's smoothness; Gibbs overshoot (≈ 8.9 % linear phase, ≈ 22 %
minimum phase) does not depend on length; and the ring is excited only in proportion to the signal's energy inside
the transition band. The long filter our chain uses, HQPlayer's sinc-Mx, was measured from outside to ring above −100 dB for 160 ms
before the peak, at 21.02 kHz [topic 04 README items 1-3]. The "minimum phase is not shorter" result is theirs too
(item 5).

## 6. What this means for our chain

1. Choose filter length from (transition, depth) with (M) or the Kaiser law; any design method lands within a few
   percent. Effort on "better windows" for equal-ripple sinc filters has almost nothing left to gain (7 % in
   length at 100 dB, 3 % at 200 dB, from the exact 6.02 dB of §2.1). Use Kaiser with β = πD/2, or DPSS with NW = D/2.
2. Effort should go where (M) does not bind: the passband-ripple/stopband split (unequal ripple), the placement of
   the transition relative to the ADC's own transition (what is actually in the file there, see
   [oversampling-and-reconstruction.md](oversampling-and-reconstruction.md) §4), and phase.
3. When someone claims a long filter gives "better time resolution", (M) answers it: length buys only transition
   narrowness; timing precision of the reconstructed signal is set by SNR and bandwidth
   ([beyond-bandlimited.md](beyond-bandlimited.md) §4).

## 7. Limits

- (M) is asymptotic and for one isolated edge with equal ripple; the discrete theorems of §2.1 remove the isolated-edge
  assumption but are still asymptotic in N (Fuchs' two-sided bound holds for all n, with constants he did not give).
- Unequal pass- and stopband ripple is outside every theorem quoted here; topic 02 measured it (the length follows the
  geometric mean of the two ripples).
- The Slepian asymptotic constant 4√(πc) was checked numerically (§1), not against Slepian's 1965 paper.
