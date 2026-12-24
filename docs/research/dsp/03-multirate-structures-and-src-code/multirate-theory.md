# Multirate theory for sample-rate conversion: polyphase, multistage, half-band, CIC, recursive half-bands

**Summary.** Every SRC in this folder is built from five ideas: the noble identities (move a filter across an up- or
downsampler), polyphase decomposition (compute only the outputs that are kept), multistage factorisation (put the
sharp transition at the lowest rate), Nyquist (L-th band) filters (half of the half-band's taps are zero) and
recursive two-path allpass half-bands (an elliptic response for a handful of multiplies, at the price of phase
linearity). This doc states each at research level, gives the formulas the libraries actually use, and adds numbers
computed here: an elliptic polyphase-IIR half-band needs 14 coefficients (14 multiplies per two outputs) for 182 dB at
44.1→88.2 kHz where a Kaiser FIR half-band needs 315 taps, but its group delay varies by 269 µs across 0–20 kHz;
a CIC that takes 88.2 kHz to 705.6 kHz cannot reach 150 dB even sharpened (6th order: 126 dB with 3.7 dB droop), while
from 705.6 kHz upward a 5th-order one does it with 0.06 dB droop. A search over every factorisation of ×8 to ×256 (§4)
finds that a ×2 first stage is always best, that ×16 in stages costs 5–7× fewer multiplies than one stage, and that three
stages come within 4 % of the optimum for a steep filter. The [engineering page on multistage structures](../../engineering/polyphase-and-multistage.md) already has the Crochiere–Rabiner optimum, the Kaiser-estimate stage-cost table and
Hogenauer's CIC table: they are pointed to, not repeated.

## Contents
1. Notation and the two identities
2. Polyphase decomposition, type 1 and type 2, commutators
3. Rational L/M and the 147:160 problem
4. Multistage design: where the transition goes, and how to optimise the factors
5. Nyquist (L-th band) and half-band filters
6. Recursive half-bands: two-path allpass polyphase IIR (Valenzuela–Constantinides, Renfors–Saramäki, HIIR, SILK)
7. Wave-digital and lattice realisations
8. CIC, sharpened CIC and compensation
9. Filter banks, as far as SRC uses them
10. Pointers

---

## 1. Notation and the two identities

x[n] at rate fs; upsampler ↑L inserts L−1 zeros (X(z) → X(z^L), spectrum compressed, L−1 images appear);
downsampler ↓M keeps every M-th sample (X(z) → (1/M) Σ_k X(z^{1/M} W_M^k), M−1 aliases folded in). The **noble
identities** [crochiere-rabiner; vaidyanathan] (class (a), theory):

- G(z^L) after ↑L equals G(z) before ↑L: `↑L → G(z^L)` ≡ `G(z) → ↑L`.
- G(z^M) before ↓M equals G(z) after ↓M: `G(z^M) → ↓M` ≡ `↓M → G(z)`.

They are what make every efficient structure below possible: any filter that is a function of z^L can be moved to
the low-rate side, where it runs L times less often. ↑L and ↓M commute if and only if gcd(L, M) = 1. That property is
what allows *both* rate changers to be moved through the filter (each polyphase branch then decomposed again); it is not
needed for the ordinary L/M loop, which simply computes only the outputs that ↓M keeps, each from one branch of the ↑L
bank.

## 2. Polyphase decomposition

Type 1: H(z) = Σ_{k=0}^{L−1} z^{−k} E_k(z^L), with e_k[n] = h[nL + k]. Interpolator: `↑L → H(z)` becomes L branches
E_k(z) running at the input rate, whose outputs are interleaved by a commutator: output sample nL+k = (e_k * x)[n].
Type 2 (E'_k = E_{L−1−k}) is the transposed form used in decimators (`H(z) → ↓M` becomes M branches at the output
rate fed by an input commutator). Cost: an interpolator with an N-tap prototype needs N/L multiply–adds per output
(N per input), against N per output for the naive zero-stuff-then-filter: the polyphase saving is exactly L.
The [engineering page on multistage structures](../../engineering/polyphase-and-multistage.md) computes the cost for HQPlayer-length filters; all libraries here (libsoxr's poly stages,
libsamplerate, Speex, r8brain's fractional stage, zita, swr, PipeWire, WebRTC, Android) are this structure, differing
only in how many branches they store and whether they interpolate between branches (`arbitrary-ratio-and-asrc.md`).

Symmetry: a linear-phase prototype of N taps gives branch pairs that are time reverses of each other: branches k and
(N − 1 − k) mod L. A branch that is its own partner is symmetric and folds directly. For the others, the sum and the
difference of the pair are a symmetric and an antisymmetric filter, both foldable: run those two and take half the sum
and half the difference of their outputs, and the pair costs half the multiplies (the standard "symmetrised polyphase"
trick). None of the libraries read here does it, because on SIMD hardware the additions and the reversed reads cost as
much as the multiplies saved; they store all branches, or half of them and read the rest backwards (zita stores L/2+1,
`code-libraries.md` §4).

## 3. Rational L/M and 147:160

44.1k↔48k is L/M = 160/147 (and 147/160). A single polyphase stage needs L = 160 branches (upsampling to 48k) or
147 (downsampling), each output picking branch (n·M) mod L and advancing the input by floor((n·M)/L) [jos-resample].
The prototype runs at L·fs_in = 7.056 MHz and must cut at min(fs_in, fs_out)/2; at 24-bit quality with a 20→22.05 kHz
transition its length is about 34,000 taps (150 dB, Kaiser estimate) to 41,000 (180 dB), of which only N/L ≈ 210–260
are used per output. Alternatives:
- **Factorise**: 160/147 = (2·2·2·2·2·5)/(3·7·7); a cascade like ×2 → (×5/3) → (×16/49) is cheaper only if the sharp
  transition sits in the first stage at the lowest rate (Crochiere–Rabiner; §4).
- **Oversample then convert at a loose ratio** (libsoxr): ×2 with the sharp filter in a DFT stage, then a polyphase
  147:80 stage whose filter only has to stop images far above 20 kHz; traced here (`code-soxr-and-sox-rate.md` §10:
  48k→705.6k VHQ plan `2/1, 147/80, 4/1`).
- **Treat it as arbitrary**: libsamplerate, Speex, r8brain and zita treat any ratio with a stored table and coefficient
  interpolation; the ratio being rational then only matters for the phase pattern repeating.

## 4. Multistage design

The rule [crochiere-rabiner] (class (a)): with stages L = L_1·L_2·…·L_K, each stage's filter only needs to reject the
images that its own zero-insertion creates, and those are far from the band except in the first stage (interpolation)
or last (decimation). So the sharp transition (20→24.1 kHz for 44.1k) goes in the stage that runs at the lowest rate,
and the later stages get wide transition bands and short filters. Filter length scales as fs/Δf (Kaiser:
N ≈ (A − 8)/(2.285·2π·Δf/fs); Bellanger's equiripple estimate N ≈ (2/3)·log10(1/(10·δp·δs))·fs/Δf [bellanger]), so
cost per output of stage i ≈ N_i/L_i·(rate of stage i). Crochiere and Rabiner minimised the total over L_i and found
the two-stage optimum (the [engineering page on multistage structures](../../engineering/polyphase-and-multistage.md)) and the rule that 2–3 stages capture almost all of the saving;
its Table 3.1 gives 2×8 and 2×2×4 as the cheapest for 16× at audio specs.

**The search, done exhaustively** (computed here, `scripts/multistage_opt.py`, `multistage_opt.out`, class (e)): every
ordered factorisation of ×8 to ×256 from 44.1 kHz, Kaiser lengths, each stage rejecting only the images of its own
zero-insertion, a ×2 stage counted at half cost where it may be a half-band. Multiplies per 44.1 kHz input sample at
180 dB:

| Transition | ×L | One stage | Best plan | Best with 2 stages | Best with 3 stages |
|---|---|---|---|---|---|
| 20 → 24.1 kHz | 16 | 2,063 | 376 (2·2·2·2) | 500 (2·8) | 445 (2·4·2) |
| 20 → 22.05 kHz | 16 | 4,125 | 791 (2·2·2·2) | 901 (2·8) | 854 (2·4·2) |
| 21.6 → 22.05 kHz | 16 | 18,788 | 2,760 (2·2·2·2) | 2,824 (2·8) | 2,802 (2·4·2) |
| 20 → 22.05 kHz | 64 | 16,497 | 1,487 (2⁶) | 1,991 (2·32) | 1,646 (2·2·16) |
| 20 → 22.05 kHz | 256 | 65,983 | 4,209 (2⁸) | 5,181 (4·64) | 4,376 (2·8·16) |
| 21.6 → 22.05 kHz | 256 | 300,586 | 6,243 (2⁸) | 8,658 (2·128) | 6,352 (2·8·16) |

What it shows:
- **The first stage is ×2 in every best plan**, whatever the ratio, the steepness or the attenuation.
- **The steeper the filter, the less the rest matters**: at 21.6 → 22.05 kHz the sharp first stage is about 90 % of the
  ×16 total, so 2·8 is within 3 % of the best. Only for a gentle filter (20 → 24.1 kHz) does the number of later stages
  change the bill by a third.
- **Three stages are always within 20 % of the best and within 4 % for steep filters.** The fewest stored coefficients
  come from 2·2·4 (×16), not from the plan with the fewest multiplies.
- The five ×16 plans were also designed and measured, not only estimated: at a 180 dB target the worst image is
  −171.8 dB (one stage, 2,063 taps), −183.4 (2·8), −179.2 (4·4), −185.9 (2·2·4) and −184.2 dB (2·2·2·2), all with
  about 2·10⁻⁸ dB ripple and a total span of 2.9–3.5 ms. **Staging costs nothing in accuracy or in time spread.**

Zhu, Wang, Hu and Reiss [zhu-multistage] solved the same problem with Crochiere and Rabiner's cost and storage formulas and
state the rule that the factors should *ascend* for interpolation (descend for decimation), and that the transition width
hardly moves the optimum. The search agrees on the first factor and on the insensitivity; the ascending rule is broken by
the half-band saving (2·4·2 beats 2·2·4 by 1–2 %). Their table of 15 commercial ADCs and DACs is useful context: most
place the transition over 0.15–0.4 of the base rate, i.e. gentler than any filter discussed in this project.
These are counts of multiplies; for block-FFT stages, where the cost of length is logarithmic, see
`fast-convolution-and-staging.md` §2 and §5.

Extensions not in the engineering notes (theory, cited; not re-derived here):
- **Ripple budgeting**: passband ripples add across stages (δp_total ≈ Σ δp_i), stopband requirements do not (each
  stage's images are distinct), so stages are designed with δp/K each [crochiere-rabiner].
- **Optimising the factors as a search**: Coffey (IEEE SP Letters 2003, "Optimizing multistage decimation and
  interpolation processing", and a 2007 Part II) gives closed-form optimum factors for K stages under the Kaiser/
  Bellanger length model (secondary, through Zhu et al. [zhu-multistage]; the integer search above needs no closed form).
- **IFIR / frequency-response masking** (Neuvo–Dong–Mitra 1984; Saramäki's and Lim's work): a model filter in z^L plus a
  masking filter — the single-rate analogue of multistage, used when the output rate must stay the same (not used by
  any library read here).
- **The cost that matters is not only multiplies**: memory traffic, latency and the number of distinct filters. In
  libsoxr the planner is driven by the attenuation budget per stage (`code-soxr-and-sox-rate.md` §4); r8brain always
  cascades ×2 half-bands after one sharp stage; HQPlayer offers both one stage and "-2s"
  (`fast-convolution-and-staging.md` §4).

Measured consequence of getting it wrong: r8brain's ×16 cascade loses 25–35 dB at the images of 20–21 kHz in its third
×2 half-band. The cause is one condition in the planner, not the half-band designs: `CDSPResampler.h:218` passes
`IsThirdFirst || i > 1` as the "third" flag, so the stage from 352.8 to 705.6 kHz is taken from the table meant for
chains that start with ×3. That table's stopband only covers images of content up to 14.7 kHz (Nyquist_out/24), where
22.05 kHz is needed: the transition is too **wide**. Building the library with the condition reduced to `IsThirdFirst`
moves the worst image from −174.8 / −142.6 / −110.2 dB to −206.7 / −180.0 / −136.3 dB at the 206.91 / 180.15 / 136.45 dB
settings (computed here, `measure_real_x16.out`). It is deliberate: the change log of 7.4 says "Added preferential
utilization of `third` HB filters yielding 3% performance improvement in some cases" (`code-libraries.md` §3). The
multistage rule says the later stages are easy, but only if their stopbands cover the images of the whole *passband*.

## 5. Nyquist (L-th band) and half-band filters

A Nyquist or L-th band filter has h[n_0 + kL] = 0 for k ≠ 0 [mintzer; vaidyanathan]: its branch 0 is a pure delay, so an
interpolator built on it passes the input samples unchanged (the output at the input instants *is* the input) and
costs (L−1)/L of a general filter. Its frequency response satisfies Σ_k H(ω − 2πk/L) = L·h[n_0] (constant). At the
input Nyquist exactly two of the shifted copies are in their transition and by symmetry they are equal, so each is one
half: **the response at fs_in/2 is −6.02 dB for every L**, not only for L = 2 (given the usual design, where the
transition does not reach the next copy). For L = 2 the response is also symmetric about fs/4 of its own rate, so its
stopband ripple equals its passband ripple (δp = δs). Consequences:
- Every linear-phase half-band ×2 has −6.02 dB at 22.05 kHz, whatever its passband edge, and images just above
  22.05 kHz are attenuated only as fast as the transition allows. (The two-path allpass half-band of §6 is
  power-complementary instead and sits at −3.01 dB there [valenzuela-constantinides; fettweis-wdf].) The sharp first stages of soxr and r8brain
  reach full attenuation at 22.05 kHz because they are ordinary filters, not half-bands. A 24-bit half-band design must therefore put the passband edge at 20–21 kHz and the stop
  edge at 23–24 kHz *symmetric about 22.05 kHz*.
- The equiripple half-band trick (Vaidyanathan–Nguyen 1987): design a one-band filter G of half the length with Remez,
  then h[2n] = g[n]/2, h[odd] = 0 except the centre = 1/2: half the design problem, and the error is exactly
  equiripple in both bands (class (a), cited, not re-derived).
- Cost: N-tap half-band (N = 4m+3) has (N+1)/2 non-zero side taps, symmetric: per output pair, one branch is a delay,
  the other uses (N+1)/2 taps, foldable to (N+1)/4 multiplies. Computed here (`theory_calc.out` A): for 44.1→88.2k with
  passband 20k and stopband 24.1k, a Kaiser-window half-band needs N = 135 / 179 / 235 / 315 taps for 96 / 120 /
  150 / 180 dB, i.e. 34–79 multiplies per output pair after folding.
- Cascading half-bands (×2·×2·×2·×2) is the decimation/interpolation workhorse of chip DACs and r8brain; libsoxr's
  half-band tables reach 215 dB (`code-soxr-and-sox-rate.md` §7).

## 6. Recursive half-bands: two-path allpass polyphase IIR

The structure (Valenzuela & Constantinides 1983 [valenzuela-constantinides], read in full, who give it for any number N of
allpass branches and work out N = 2; the L-th band theory is Renfors & Saramäki 1987 [renfors-saramaki]): H(z) = ½[A_0(z²) + z^{−1}A_1(z²)], each A_i a cascade of first-order allpasses in
z²: (a_k + z^{−2})/(1 + a_k z^{−2}). By the noble identity each path runs at the low rate, so a ×2 interpolator costs
one multiply per coefficient per input sample: **n coefficients ⇒ n multiplies per two output samples**. The magnitude
is power-complementary (|H|² + |H_hp|² = 1, H_hp = ½[A_0 − z^{−1}A_1]), and an elliptic half-band of odd order
2n+1 maps exactly onto this form. HIIR's designer (`PolyphaseIir2Designer.cpp` [hiir-src]) computes the coefficients
in closed form from the transition width via the elliptic modulus k = tan²((1 − 2·tbw)π/4) and the nome
q (series in e), the order from order = ⌈log(a²/16)/log q⌉ with a = 10^{−A/10}/(1 − 10^{−A/10}), and each coefficient
from theta-function sums; it cites Valenzuela–Constantinides and Krukowski–Kale [hiir-src]. These are the 1983 paper's own
steps 1–5, formula for formula, and they reproduce its printed designs (`scripts/valenzuela_check.py`): 0.157606, 0.614840
and 52.99 dB for a transition of 0.2 of the output rate, to every printed digit.

Computed here with HIIR's formulas (`theory_calc.py` §A, `theory_calc.out`), 44.1→88.2 kHz, passband 20 kHz,
stopband from 24.1 kHz:

| Target | Order | Coefficients (= multiplies per 2 outputs) | Achieved | Passband group delay 0–20 kHz | GD variation 0–10 kHz | Kaiser FIR half-band for the same spec |
|---|---|---|---|---|---|---|
| 96 dB | 17 | 8 | 104.1 dB | 42–200 µs | 12 µs | 135 taps (34 mult/pair) |
| 120 dB | 21 | 10 | 130.0 dB | 52–247 µs | 15 µs | 179 taps (45) |
| 150 dB | 25 | 12 | 155.9 dB | 61–293 µs | 18 µs | 235 taps (59) |
| 180 dB | 29 | 14 | 181.8 dB | 71–340 µs | 20 µs | 315 taps (79) |

So the recursive half-band needs 4–6× fewer multiplies (4.3× at 96 dB, 5.6× at 180 dB) and has *lower* latency at low frequencies (≈70 µs against the FIR's
157 samples at 88.2 kHz = 1.8 ms), but its group delay rises by ~270 µs towards 20 kHz: a phase distortion
concentrated in the top octave. HIIR's own tables [hiir-src, `oversampling.txt`] give, for ×2 at 44.1k, 12 coefficients
→ 156.7 dB with bandwidth 19.97 kHz and phase delay 5 samples (designed to a phase-delay constraint at 4 kHz), and
cascades to ×4 and ×8 with fewer coefficients in later stages (the multistage rule again). Uses: Opus/SILK's 2×
resamplers (`code-system-and-voice-resamplers.md` §4) and plug-in oversampling. **Not** libDSP's `clIIRInterpolator`,
which an earlier version of this section listed here: libDSP stuffs zeros and runs its elliptic biquads at the high rate
(`IIRInterpolator.cc`). That is the "recursive elliptic" method the
1983 paper compares itself with, at about four times the multiplies. Whether a ~270 µs group-delay rise at 20 kHz is
audible is topics 04/05's question; for a "transparent" chain the IIR half-band is a cost tool, not a quality one.

What the 1983 paper adds to the formulas [valenzuela-constantinides]:
- **The passband looks after itself.** Because |H(ω)|² + |H(π − ω)|² = 1, the passband ripple is δp ≈ δs²/2: their 77 dB design
  ripples by 8·10⁻⁸ dB, and at 150 dB or more the ripple is below 10⁻¹⁴ dB (computed here). Only the stopband needs designing. For the
  same reason the gain at the input Nyquist is always −3.01 dB.
- **A rule of thumb** (from one of their reviewers): A ≈ 72·(n + 0.53)·(ΔF + 0.13) − 6 dB for n coefficients and a transition of ΔF times
  the output rate. Stated for n ≤ 5; checked here to n = 14, where it is 3 dB low at ΔF = 0.0465, 5 dB low at 0.075 and
  3 dB high at 0.2. For 44.1→88.2 kHz with 20/24.1 kHz edges (ΔF = 0.0465): 12.7 dB per coefficient.
- **Cost, theirs**: n multiplies, 2n additions and n + 1 stored samples per input sample. For 70 dB at ΔF = 0.075: 5 multiplies
  against 14 for a folded 55-tap FIR half-band and 22 for an elliptic filter run at the high rate. Their "one-fifth of the
  multiplications of the most efficient alternative" is against the elliptic filter; against the FIR in their own table it is
  one-third.
- **Coefficient word length**: 12 bits suffice for their 70 dB specification and 8 for 60 dB, where the direct elliptic filter needs 16.
  That robustness does not carry over to 24-bit work. Rounding the coefficients of the table above (computed here): the
  12-coefficient design falls from 155.9 to 136 dB at 24 fractional bits and 142 dB in float32; the 14-coefficient one from 181.8 to 145 and
  147 dB. **Past about 140 dB the coefficients must be double** (32 fractional bits still cost 3 dB at 180 dB), because the outermost
  pole sits close to the unit circle, a = 0.96–0.97 (inference).
- **Other factors than two**: allowed, with N branches and numerical optimisation, but the response at odd multiples of half
  the input rate is fixed by the number of sections and cannot be designed, so a "don't care" band is needed there; Renfors' unavoidable
  "additional peaks" (below) look like the same fact (inference). They recommend a cascade of prime factors.
- It treats the **phase** only as low group delay, an advantage over FIR; it does not discuss the delay's rise towards the
  band edge, which is the drawback in audio.
- Two misprints, for anyone using its numbers: in the five-coefficient example a₂ must be 0.233697, not 0.223697 (as printed the
  filter reaches 39 dB, corrected 77 dB); in the second example the powers of ten of e, q, q₁, k₁, d_s are wrong, the results right.

More primary sources:
- **Renfors, "Realization of digital filters using allpass subfilters"** (Tampere, c. 1986; scanned copy on T.
  Saramäki's home page, OCR here) [renfors-review]: the half-band IIR is H(z) = A_0(z²) + z⁻¹A_1(z²) of overall order
  2K + 2L + 1 needing "only K + L multipliers"; "when realizing decimation or interpolation by a factor of two, halfband
  filters offer additional computational savings because the allpass subfilters … can be realized at the lower
  sampling rate"; the recursive Nth-band generalisation (Renfors–Saramäki, Parts I and II) runs all computation at the
  low rate but its amplitude response "contains additional peaks which can not be avoided", i.e. transition-band
  aliasing, avoided only in a multistage design. The **approximately linear-phase** variant replaces A_0 by M = N − 1
  unit delays and designs the allpass so its phase tracks the delay branch (a Remez-type phase approximation):
  compared with linear-phase FIR, "the signal delay and also the computational complexity (e.g., the multiplication
  rate) are typically 30–60 percent lower"; compared with phase-equalised elliptic designs, "about the same or
  slightly higher".
- **Scott & harris, "Flexibility, performance and implementation advantages of recursive, linear and non linear phase,
  polyphase filters"** (SDR Forum 2002) [harris-scott2002]: for one ÷8 task (≈ 72 dB), a 104-tap polyphase FIR costs
  13 ops per input, an 8-path non-uniform-phase allpass IIR 2.7, its linear-phase version 5.3; as three cascaded
  half-bands, 2.25 (non-linear phase) and 2.38 (uniform phase) ops per input (vendor-independent academic claim,
  class (a)/(e) by the authors, not recomputed here). So linear phase costs the recursive structure about 2× in the
  single-stage case and almost nothing in a dyadic cascade, and both stay several times cheaper than FIR.

None of the libraries read here uses the linear-phase allpass variants.

## 7. Wave-digital and lattice realisations

The two-path allpass sum is the *lattice wave digital filter* when each allpass is realised as a WDF adaptor cascade.
Fettweis' review (Proc. IEEE 1986 [fettweis-wdf], §VI-A3 read) gives the link exactly: when the filter's characteristic
function is *bireciprocal* (Ψ(1/ψ) = 1/Ψ(ψ)), the two outputs have complementary losses that cross at a quarter of the
rate at 3 dB; half the coefficients of one branch and more than half of the other vanish; "this saving is further doubled
if … the use of the filter is combined with a doubling or halving of the sampling rate", because the branches then run at
the lower rate; for low-pass/high-pass filters all their poles are real, so only first-order sections are needed; and the
whole is "a special case of a polyphase arrangement for which the branch transfer functions are of all-pass type". That is
§6's structure, derived from network theory. Valenzuela and Constantinides prove the same link from the other side (their
appendix): any stable two-path allpass sum simulates a doubly terminated lossless lattice, so the *low coefficient
sensitivity belongs to the allpass structure itself*, wave-digital or not, and it is stable whenever every |a| < 1. What the
wave-digital form adds is behaviour under signal rounding and overflow: "free of zero-input limit cycles of either type"
[fettweis-wdf], which matters in fixed point. Gazsi 1985 gives explicit design
formulas [gazsi] (not read; HIIR's closed form does the same job). In floating point the direct first-order
allpass is used (HIIR; SILK in fixed point with Q15 coefficients). Recursive *interpolators* in the sense of "Rec" in
libDSP are something else: a recursion of ×2 stages (`code-system-and-voice-resamplers.md` §9).

## 8. CIC, sharpened CIC and compensation

Hogenauer's CIC (N integrator–comb pairs, differential delay M, rate change R) has H(f) = [sin(πfRM/fs_hi)/(R·M·sin(πf/fs_hi))]^N
with no multiplies; the [engineering page on multistage structures](../../engineering/polyphase-and-multistage.md) gives its image attenuation for audio. It is the right last stage of
a *sigma–delta modulator's* decimator (where the content in the band is tiny compared with full-scale shaped noise),
not of a 24-bit interpolator. Computed here as the last ×8 of 88.2k→705.6k (`theory_calc.out` D), band 0–20 kHz:

| N | Droop at 20 kHz | Worst image of 0–20 kHz | Kaiser–Hamming sharpened 3H²−2H³: droop | sharpened worst image |
|---|---|---|---|---|
| 2 | −1.47 dB | −22.5 dB | −0.59 dB | −36.0 dB |
| 4 | −2.94 dB | −45.1 dB | −1.94 dB | −80.6 dB |
| 6 | −4.42 dB | −67.6 dB | −3.74 dB | −125.7 dB |

Sharpening (Kaiser & Hamming 1977 [kaiser-hamming]; Kwentus, Jiang & Willson 1997 for CIC [kwentus]) roughly
doubles the image attenuation in dB but cannot remove the droop, which then needs a compensating FIR (an inverse-sinc
"CFIR" at the low rate) — and the droop grows with N.

**What decides is the input rate, not the CIC.** In the continuous limit an order-N integrator–comb fed at Fi has
the response sinc^N(f/Fi), so for 0–20 kHz content, per order (computed here, `theory_calc.out` D):

| Fi | Droop at 20 kHz per order | Worst image per order | Order for 150 dB | Its droop |
|---|---|---|---|---|
| 88.2 kHz | −0.75 dB | −11.4 dB | 14 | −10.5 dB |
| 176.4 kHz | −0.18 dB | −18.0 dB | 9 | −1.7 dB |
| 352.8 kHz | −0.046 dB | −24.5 dB | 7 | −0.32 dB |
| 705.6 kHz | −0.012 dB | −30.7 dB | 5 | −0.06 dB |
| 1411.2 kHz | −0.003 dB | −36.9 dB | 5 | −0.014 dB |
| 2822.4 kHz | −0.0007 dB | −42.9 dB | 4 | −0.003 dB |

Conclusion (class (e)+(f)): a CIC is the wrong last stage from 88.2 or 176.4 kHz, and a perfectly good one from 705.6 kHz
upward: order 5 gives 153 dB with a droop of 0.06 dB that a trivial correction in the previous stage removes. In software
its advantage (no multiplies) is worth little, since a 30-tap ×2 stage is also cheap; in a chip or an FPGA it is why the
final ×8–×64 before a modulator is a CIC or a plain hold. The CIC is a B-spline: the same kernel appears as the
polynomial interpolators of `arbitrary-ratio-and-asrc.md` §4 [zeineddine-survey]. A long line of work replaces its equal
zeros by spread ones (cyclotomic-polynomial decimators, Laddomada [laddomada-cp]); it matters for adder counts in silicon only.

## 9. Filter banks, as far as SRC uses them

- **Polyphase = filter bank**: the L branches of §2 are an L-channel uniform filter bank whose channel k has group
  delay (n_0 − k/L) samples (the AD1890 data sheet explains its ASRC exactly this way: 65,536 sub-filters with
  "decrementing, linear phase group delays" selected per output [ad1890]).
- **Frequency-domain interpolation as a synthesis bank**: libsoxr's DFT stage takes an FFT of a block at the input
  rate, replicates the spectrum L times, multiplies by the filter's spectrum and inverse-FFTs at the output rate
  (`code-soxr-and-sox-rate.md` §5); this is overlap-save filtering with the zero-stuffing done in the frequency domain.
- **Band-selective resampling** (libDSP `clRecInterpolator` "halves", sonar zoom): a ×2 stage that keeps either the low
  or the high half-band, recursively; the same tree-structured QMF idea.
- Non-uniform and perfect-reconstruction banks (subband coding) are outside SRC and not covered.

## 10. Pointers
Filter design maths (windows, Remez, least squares, Kaiser fits): topic 02. Phase, minimum phase and apodizing: topic 04.
Numerics, fixed-point coefficient quantisation and SIMD: topic 10. HQPlayer's own filters: topic 09.
