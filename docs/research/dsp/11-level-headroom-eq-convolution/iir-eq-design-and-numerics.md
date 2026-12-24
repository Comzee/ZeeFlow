# Equalisation by IIR and FIR: design, cramping, numerical noise at 705.6k, de-emphasis and RIAA

**Summary.** The RBJ cookbook biquads are bilinear designs: exact at f₀ but "cramped" towards Nyquist, by up to 2.7-4.2 dB at 20 kHz
for a 10-15 kHz band at 44.1k (computed here), and by ≤ 0.012 dB at 705.6k (+6 dB bells; ≤ 0.022 dB for +12). There the same biquads meet a second problem: the
information about a bass filter sits in the 8th-9th decimal of a₁, a₂. **In float32 every direct form fails** (a +6 dB bell anywhere
between 25 and 35 Hz realises between −5 and +12 dB, one in seven is unstable; below ~270 Hz the error can pass 0.1 dB); in float64 it is safe
(worst −188 dBFS over a wide sweep). **The state-variable filter is safe in float32 only in its low-noise form** (states updated by
increments: worst −117 dBFS in band); the form usually copied falls to −67 dBFS on loud, high-Q bass, and the coupled form to
−97. CD de-emphasis is a first-order shelf, within 0.004 dB by any simple design at 705.6k. Extends the engineering notes (which has no EQ
section); dsp-02 owns FIR design methods, dsp-10 run-time numerics in general.

## Contents
1. The second-order section and its analogue prototypes
2. Bilinear cramping, and the fixes: Orfanidis, Vicanek's matched biquads, designing at the output rate
3. Numerical noise and coefficient sensitivity at very low f₀/fs: computed for DF1, DF2, DF2T, three SVFs, coupled,
   delta-operator and lattice forms in float32/64; the sweep over the whole EQ range; what the literature says
4. Which structure, which precision, at which rate (a recipe)
5. Linear-phase, mixed-phase and graphic EQ (pointer)
6. CD pre-emphasis: the standard, detection, and de-emphasis designs compared
7. RIAA in the digital domain
8. Open questions

---

## 1. The second-order section (a)

H(z) = (b₀ + b₁z⁻¹ + b₂z⁻²)/(1 + a₁z⁻¹ + a₂z⁻²). Every parametric EQ band is the bilinear image of an analogue
prototype; the peaking ("bell") prototype with centre ω₀, quality Q and linear peak gain G is

    H_EQ(s) = (s² + s·ω₀·√G/Q + ω₀²) / (s² + s·ω₀/(√G·Q) + ω₀²)

unity at DC and at infinity, |H(jω₀)| = G [vicanek-2016 eq. 42]. The RBJ cookbook writes the same with A = √G =
10^(dB/40), w₀ = 2πf₀/fs, α = sin(w₀)/(2Q): b = (1+αA, −2cos w₀, 1−αA), a = (1+α/A, −2cos w₀, 1−α/A), normalised by a₀
[rbj-cookbook]. The bilinear transform s = K(1−z⁻¹)/(1+z⁻¹) with K = ω₀/tan(w₀/2) ("prewarping") makes the digital
response equal the analogue one exactly at f₀ and compresses the analogue axis 0…∞ onto 0…fs/2 by f_a = (fs/π)·tan(πf/fs).

## 2. Cramping and its fixes

### 2.1 How large (e)

Because the analogue frequency ∞ lands on fs/2, every bilinear bell is forced back to unity at Nyquist, so its upper
skirt is squeezed ("cramped") when f₀ is a sizeable fraction of fs/2. Error of the RBJ bell (+6 dB) against its
analogue prototype, maximum over 20 Hz-20 kHz and at 20 kHz (`scripts/eq_design_checks.py` part A):

| f₀, Q | RBJ at 44.1k | RBJ at 96k | RBJ at 705.6k | Vicanek matched at 44.1k | Orfanidis at 44.1k |
|---|---|---|---|---|---|
| 1 kHz, 0.7 | 0.042 dB | 0.009 | 0.000 | 0.013 | 0.015 |
| 5 kHz, 0.7 | 0.84 (−0.76 at 20k) | 0.20 | 0.004 | 0.27 | 0.18 |
| 10 kHz, 0.7 | **2.65** (−2.65) | 0.54 | 0.010 | 0.59 | 0.76 (0.40\*) |
| 15 kHz, 0.7 | **4.19** (−4.19) | 0.41 | 0.006 | 0.38 | 0.72\* |
| 5 kHz, 2 | 0.34 | 0.07 | 0.001 | 0.044 | 0.050 |
| 10 kHz, 2 | 1.36 | 0.28 | 0.005 | 0.21 | 0.18 |
| 15 kHz, 2 | 3.10 | 0.64 | 0.012 | 0.45 | 0.48 |

(Orfanidis column: `scripts/orfanidis_eq_check.py`; its gains at DC, f₀ and Nyquist come out exactly as prescribed. Bandwidth taken at half the peak gain in dB; \* at the level
√(G·G₁) instead, `scripts/exam_orfanidis_fielder.py`; the other rows change by less than 0.06 dB.)

The same holds for shelves and for the K-weighting of BS.1770 (whose 48k coefficients, used at 44.1k without redesign,
shift the shelf; the scan here designs K-weighting from the analogue parameters at the file's rate).

### 2.2 The fixes (a, e)

- **Orfanidis (1996-97)** adds the gain at Nyquist (G₁, set to the analogue gain there) to the usual four conditions: gain at DC, peak frequency, peak gain,
  bandwidth. Five conditions fix the five coefficients, and the match is exact at DC, f₀ and Nyquist, with equal bandwidth [orfanidis-1996 §1, §3]. The level G_B at which
  the bandwidth is measured is free but must lie between G₁ and the peak (his eq. 37). With the usual half-way level a wide band near Nyquist breaks that rule (15 kHz, Q 0.7: G₁ = +4.6 dB
  against +3). He warns of this and suggests √(G·G₁) (§5), with which the design exists. His own program gives the same coefficients as ours. About as good as Vicanek's: better at 10 kHz, worse at 15 kHz (table).
  The filter is minimum phase, and a cut is the exact inverse of the matching boost. He notes himself that for low frequencies and widths it is "almost identical" to the plain design.
- **Vicanek (2016)** keeps the poles of the impulse-invariant map (z = e^{s·T}: no peak narrowing near Nyquist) and
  solves for the numerator from three conditions (unity at DC, |H(ω₀)| = G, a turning point at ω₀) in closed form via the
  squared-magnitude parametrisation |H|² = ΣBᵢφᵢ / ΣAᵢφᵢ, φ₀ = 1 − sin²(ω/2), φ₁ = sin²(ω/2), φ₂ = 4φ₀φ₁ [vicanek-2016
  eqs. 25-29, 42-45]. Implemented here: it cuts the 44.1k error 4-11× (table) but leaves 0.2-0.6 dB near 20 kHz for high
  bands, because a biquad has too few degrees of freedom to follow a bell whose analogue skirt extends past Nyquist.
- **The other published families.** Matched-z and impulse-invariant poles with a corrected numerator: Chauhan and Gunness's
  MZTi (2007), Christensen's generalised biquad (2003), Berners and Abel's shelves (AES 115th, 2003) (all abstract or citation level, paywalled). Massberg (AES 131st, 2011) treats low-pass filters only, first and second order, so it
  has no place in a table of bells; that is known now from de Soras's 2025 comparison, which implements eight published methods from the original papers and
  code [desoras-2025]. It adds four recent ones to the list: Sierra (JAES 2019, centre frequencies above Nyquist), Muranov (thesis, 2025), Ivantsov (2025)
  and Vaneev (2026). His verdict: every method is a compromise "between the accuracy in the cutoff frequency region and the
  asymptotical behaviour"; Ivantsov's designs are the best all-round, Vaneev's the more accurate for bells (c, one implementer's plots).
  None of it matters at 705.6k.
- **Design at the output rate.** At 705.6k the plain RBJ bell is within 0.012 dB of the analogue prototype at every
  f₀ up to 20 kHz (+6 dB, Q 0.5 to 2). At 20 kHz itself the largest errors are −0.006, −0.010 and −0.012 dB, for bells at 5, 10 and 15 kHz; for +12 dB it is at most −0.021 dB,
  and for a high shelf of +12 dB +0.009 dB (`scripts/exam_orfanidis_fielder.py`). A matched design has nothing left to correct. An upsampling player can therefore remove cramping entirely by applying its parametric EQ
  after the upsampler, at no design cost, provided it uses a structure that survives §3. Per biquad and channel this is
  5 multiply-adds × 705,600 = 3.5 M per second, irrelevant next to the upsampler.

## 3. Numerical noise and coefficient sensitivity at very low f₀/fs

### 3.1 Why the direct forms fail (a, e)

For a resonant pair at angle w₀ and radius r = e^{−q·w₀} (q = damping), a₁ = −2r·cos(w₀·√(1−q²)) ≈ −2 + (1+…)·w₀², and
a₂ = r² ≈ 1 − 2q·w₀. All information about the filter is in the small numbers 2 + a₁ = O(w₀²) and 1 − a₂ = O(w₀/Q). At
10 Hz and 705.6 kHz, w₀ = 8.9·10⁻⁵ and w₀² = 7.9·10⁻⁹, below the float32 spacing of numbers near 2 (2.4·10⁻⁷): the
coefficient cannot even be represented, let alone computed with. The poles sit at |1 − p| = 8.9·10⁻⁵ (computed table
below), so the recursion's noise gain is of order 1/|1 − p|² ≈ 10⁸ (+160 dB). The classic remedies all move the origin
to z = 1: error feedback with integer parts of a₁, a₂ split off, the "z − 1" (delta-operator) re-parametrisation, the
normal/coupled form, wave digital filters [tue-fwl-1988 §5, e.g. "a filter that has poles close to z=1 might profit
from a change of origin in the complex z-plane, as much from the point of view of sensitivity as of roundoff noise"].
The trapezoidal-integrator state-variable filter (Zavalishin's TPT/ZDF, Simper's "linear trap" SVF [simper-svf]) is one
of them: its coefficients are g = tan(πf₀/fs) (small, but represented with full relative precision) and k = 1/Q, and its
states are integrator outputs, not delayed copies of the signal.

### 3.2 Computed (e)

`scripts/biquad_numerics.py`, `biquad_numerics.out`. Round-off only: each structure run in float32 and in float64 with
its own rounded coefficients, against the same structure and coefficients in x86 80-bit long double (64-bit
significand); input white noise at −20 dBFS RMS plus a −6 dBFS 997 Hz tone, 200,000 samples. The SVF's transfer function
was checked against the RBJ biquad (impulse responses equal to 10⁻¹⁵). RMS error in dBFS (relative to a full-scale peak
of 1; the 24-bit TPDF floor is −144.5 dBFS):

| fs | section | f32 DF1 | f32 DF2 | f32 DF2T | **f32 SVF** | f64 DF1 | f64 DF2 | f64 DF2T | f64 SVF |
|---|---|---|---|---|---|---|---|---|---|
| 44.1k | bell 30 Hz Q2 +6 dB | −75.7 | −90.9 | −76.5 | −158.3 | −249.5 | −265.5 | −250.7 | −332.9 |
| 44.1k | bell 10 Hz Q4 +6 dB | −57.9 | −73.7 | −58.2 | −159.5 | −234.4 | −248.3 | −232.5 | −334.2 |
| 44.1k | HPF 20 Hz Q 0.707 | −77.9 | −88.1 | −78.5 | −155.1 | −251.4 | −262.7 | −253.5 | −329.8 |
| 44.1k | bell 1 kHz Q2 +6 dB | −117.7 | −108.3 | −117.8 | −138.5 | −292.3 | −282.9 | −292.5 | −313.0 |
| 705.6k | bell 30 Hz Q2 +6 dB | −40.8 | −53.2 | −42.7 | −154.7 | −213.1 | −225.1 | −214.9 | −329.4 |
| 705.6k | bell 10 Hz Q4 +6 dB | **−18.9** | −17.7 | **−9.9** | −159.1 | −200.8 | −211.5 | −203.3 | −332.2 |
| 705.6k | HPF 20 Hz Q 0.707 | −44.7 | −55.7 | −45.8 | −146.6 | −215.6 | −223.0 | −217.3 | −322.1 |
| 705.6k | bell 1 kHz Q2 +6 dB | −81.1 | −60.7 | −81.5 | −126.4 | −255.7 | −235.3 | −256.3 | −301.1 |

Coefficient rounding alone (direct-form coefficients rounded, response evaluated exactly):

| fs | section | float32: realised gain at f₀ | float32: worst response error 5 Hz-20 kHz | float64 |
|---|---|---|---|---|
| 44.1k | bell 10 Hz Q4 +6 dB | +6.028 dB | 0.45 dB | exact to print |
| 705.6k | bell 30 Hz Q2 +6 dB | **+2.18 dB** | 4.0 dB | exact |
| 705.6k | bell 10 Hz Q4 +6 dB | **+0.38 dB** | 5.6 dB | exact |
| 705.6k | HPF 20 Hz | −4.43 dB (should be −3.01) | 5.3 dB | exact |
| 705.6k | bell 1 kHz Q2 +6 dB | +6.0001 dB | 0.007 dB | exact |

Pole distances: |1 − p| = 2.7·10⁻⁴ (30 Hz) and 8.9·10⁻⁵ (10 Hz) at 705.6k, against 4.3·10⁻³ and 1.4·10⁻³ at 44.1k.
In these tables the form, precision and rounding are: direct-form coefficients computed in float64, normalised by a₀, and rounded to the
nearest float32; arithmetic in float32 with no fused multiply-add. "+2.2 dB" is one draw of a lottery, not a property of 30 Hz: §3.4.

### 3.3 Lattice, coupled and split-coefficient forms (e)

The other classical low-noise structures, on the same cases and signal (`scripts/biquad_structures2.py`; 100,000 samples).
In brackets: the gain error at f₀ from rounding the coefficients to float32.

| fs | section | f32 coupled (normal) | f32 lattice-ladder, 2 multipliers | f32 normalised lattice | f32 DF1 with −2 and 1 split off | f64: worst of these |
|---|---|---|---|---|---|---|
| 44.1k | bell 30 Hz Q2 | −155.5 | −121.7 | −154.2 | −77.8 | −252 (DF1) |
| 44.1k | bell 10 Hz Q4 | −155.6 | −100.3 | −153.2 | −61.4 | −233 (DF1) |
| 705.6k | bell 30 Hz Q2 | −152.3 | **−58.4 [−3.8 dB]** | −124.2 | −45.2 [+2.8 dB] | −220 (DF1) |
| 705.6k | bell 10 Hz Q4 | −155.5 | **−79.9 [−5.6 dB]** | −154.4 | −26.3 [+9.6 dB] | −203 (DF1) |
| 705.6k | HPF 20 Hz | −152.5 | −78.5 [+4.3 dB] | −149.7 | −47.3 | −218 (DF1) |
| 705.6k | bell 1 kHz Q2 | −131.1 | −90.2 | −131.2 | −84.0 | −259 (DF1) |

- **The coupled form matches the SVF** (its state update is a rotation times r, so state energy never builds up), with
  ≤ 0.01 dB of gain error even at 10 Hz/705.6k in float32.
- **"Lattice" alone is not the cure.** The two-multiplier lattice has k₁ = a₁/(1 + a₂) ≈ −1 + O(w₀²): the same lost
  digits as a₁, hence the same response error as a direct form in float32. The *normalised* lattice carries √(1 − k₁²) as a
  separate coefficient and recovers them; it costs about twice the multiplies.
- **Storing 2 + a₁ and 1 − a₂ separately does not fix a direct form.** The response error is still dB-sized, because the
  numerator's zeros sit next to z = 1 too and b₀, b₁, b₂ are still rounded, and the round-off gain is unchanged because the
  states still are.

### 3.4 The sweep over the whole EQ range (e)

The tables above rest on four filters and one input. `scripts/exam_biquad_sweep.py` (kernels in C, `exam_biquad_kernels.c`) repeats the test over 48 bells (10 Hz-15 kHz, Q 0.5, 2, 8,
±12 dB), 6 shelves and 4 high-passes (from 2 Hz), at 705.6k and 768k, with **a loud tone at the filter's own frequency** (−9 dBFS before the boost
is taken off) plus a 997 Hz tone and noise, 2²⁰ samples, against the same rounded coefficients in 80-bit arithmetic.

**Coefficients.** The realised gain of a +6 dB, Q 2 bell from a float32 direct form at 705.6k:

| f₀ | lowest | median | highest | not strictly stable |
|---|---|---|---|---|
| 25-35 Hz (201 values) | **−5.4 dB** | +4.8 | **+11.7 dB** | 30 of 201 |
| 55-65 Hz | +3.5 | +5.9 | +6.6 | 0 |
| 110-130 Hz | +5.8 | +6.0 | +6.0 | 0 |
| 240-260 Hz | +5.99 | +6.00 | +6.00 | 0 |

A bound that explains it (a): rounding a₂ moves 1 + a₁ + a₂ = O(w₀²) by up to u = 2⁻²⁴, so the error stays under a fraction ε of the
bell's height only above f_min ≈ (fs/2π)·√(u·Q·√G/ε): 428 Hz for 0.1 dB and 132 Hz for 1 dB at 705.6k. The sweep finds 268 and
106 Hz; at 44.1k 20 and 5 Hz, at 192k 87 and 25 Hz. The limit grows in proportion to the rate. In float64 the same law gives
0.02 Hz. The SVF and coupled coefficients cost at most 0.017 dB in float32, the delta and low-noise SVF forms 10⁻⁶ dB.

**Round-off**, worst case of the sweep at 705.6k, in dBFS (768k within 2 dB, except the coupled form's worst in-band figure, −96.6):

| structure | float32, total | float32, 20 Hz-20 kHz | float32, in band, median | float64, 20 Hz-20 kHz worst |
|---|---|---|---|---|
| DF1, DF2T | unstable | unstable | — | −212 (total −188) |
| SVF as usually published [simper-svf] (v₂ = s₂ + a₂s₁ + a₃v₃) | **−67** | **−67** (40 Hz, Q 8, +12 dB) | −125 | −284 |
| the same with the two small terms added first | −86 | −101 | −129 | −285 |
| coupled (normal) | −91 | −105 | −131 | −292 |
| **SVF, states updated by increments** | −107 | **−117** (2 Hz high-pass) | −136 | −294 |
| **SVF, Simper's 2011 "low noise" version** [simper-svf-2011] | −107 | **−117** (2 Hz high-pass) | −137 | −292 |
| **delta-operator DF2T** | −117 | **−122** (20 Hz, Q 8, +12 dB) | −136 | −296 |

- **This corrects the earlier claim that "a state-variable or coupled form is safe in 32 bits".** The published SVF reads −155 dBFS in §3.2
  only because no signal there reaches a high-Q bass resonance. With one, each sample adds to a large state a change of a few units
  in its last place, and the sum s₂ + a₂s₁ + a₃v₃, taken left to right, rounds twice. Adding the small terms first and only then the
  state gains 35-50 dB for nothing. Simper's own 2011 paper has that form, "a form that provides excellent numerical properties
  while using 32-bit floating point numbers"; the 2013 rewrite that most code copies does not [simper-svf-2011; simper-svf].
- Even the best float32 forms (−117 to −122 dBFS in band, worst case) are above the 24-bit floor of −157 dBFS in band and near the best DACs' own noise. In
  float64 every structure is at least 60 dB below anything that matters.
- **Noise law** (a, checked): a direct form's round-off power gain is 1/(4ζw₀³), so it rises 9 dB per doubling of fs/f₀. Measured
  +8.3 to +9.7 dB per octave from 44.1k to 705.6k, −257 to −220 dBFS for the 30 Hz bell in float64.

### 3.5 Against the literature (a, b)

- Direct forms at low frequency are the known weak case since Jackson's work around 1970. Dattorro (JAES 1988) prefers DF1 for
  fixed-point audio and gives the two classic cures: feeding the truncation error back, and splitting off the integer part of a₁ and a₂ ("residual
  coefficient coding"). He settled on 24-bit coefficients and signal with a 48-bit accumulator; 16-bit coefficients "was not enough" [dattorro-1988].
  §3.3 shows why the second cure alone does not save a float32 DF1 at 705.6k.
- Rane's design note says the same for floating point: "in general the response error can be severe" with 25 effective bits, and more
  than 32-bit float is needed [rane-157]. Martin's worked example puts the internal level of a 20 Hz, Q 32 bell at −140 dBFS at 48k and −163 dBFS at
  192k: the ζw₀-type loss of level that becomes loss of precision [tonmeister-8b].
- Stilson's thesis states the reason in one line: as the rate rises the coefficients "end up approaching binomial coefficients, regardless of
  the actual dynamics", while delta-operator coefficients "approach the continuous-time coefficients" [stilson-2006 §1]. Kauraniemi, Laakso and
  others (IEEE TCAS-II 1998) found the delta form of DF2T to have the least round-off noise of all direct forms (abstract) [kauraniemi-1998]: the sweep agrees.

### 3.6 Findings

1. **float32 direct forms are unusable for bass EQ at 705.6k**, and marginal at 44.1k (−58 to −78 dBFS of noise for 10-30 Hz sections, above a
   16-bit floor). Any engine with a float32 mode (CamillaDSP's optional 32-bit, most plug-in hosts, GPU paths) must not
   run them at high rates.
2. **float64 direct forms are adequate** everywhere tested, which is why CamillaDSP's DF2T in f64 [camilladsp-biquad] works at any rate in practice.
   The worst cases are high-passes at 2 Hz (−188 dBFS total, below 20 Hz).
3. **If float32 is unavoidable, use the increment SVF, Simper's 2011 SVF or the delta form**, and expect −117 dBFS at worst, −136 typically.
4. For bit-exact reproducibility the structure and the order of the additions must be pinned (PAPER Part D; dsp-10); §3.4 shows the order alone is
   worth 35 dB.

## 4. Recipe: which structure, precision and rate (f)

- **Parametric EQ, tone controls, loudness shelves, DC blockers:** at the output rate (cramping gone), **in double**, in any structure
  (the increment SVF is the best and costs nothing extra); coefficients designed in double from the analogue prototype (RBJ formulas are exactly the
  bilinear image, no other "fix" needed at 705.6k). Never float32 direct forms: their 0.1 dB limit is
  f₀ ≈ 20 Hz at 44.1k, 87 Hz at 192k, 268 Hz at 705.6k (§3.4).
- **If EQ must run at the source rate** (FIR from a measurement tool designed at 44.1k, or CPU budget): use a
  Nyquist-matched design (Orfanidis, Vicanek) for bands above ~5 kHz, or accept and state the cramping.
- **Gain staging:** an EQ boost is a level increase; peaks grow by the boost at the frequency of the peak and, for
  minimum-phase sections, by phase rotation as well (`intersample-peaks-theory.md` §6.2). Apply the EQ's maximum boost
  as pre-attenuation, or let the output-rate limiter catch it (`limiting-and-clipping.md`).

## 5. FIR EQ, linear and mixed phase; parametric and graphic

Moved to [graphic-and-linear-phase-eq.md](graphic-and-linear-phase-eq.md). EQ whose gain follows the level: [dynamic-eq.md](dynamic-eq.md).

## 6. CD pre-emphasis

### 6.1 The standard and its detection (a, c)

The CD standard (IEC 60908, Red Book) allows a first-order pre-emphasis with time constants 50 µs and 15 µs: the
de-emphasis response is H(s) = (1 + sτ₂)/(1 + sτ₁), τ₁ = 50 µs (3.18 kHz), τ₂ = 15 µs (10.6 kHz); computed, −0.37 dB at
1 kHz, −7.60 dB at 10 kHz, −9.49 dB at 20 kHz, asymptote −10.46 dB. It "was applied in the mastering of some CDs issued in
the early 1980s", many classical albums and some Beatles and Pink Floyd issues [sox-man deemph] (secondary).

**Where the flag lives, and why it gets lost** (c, d). The flag is a control bit in the Q subcode, and it appears in two
places: the table of contents and the subcode of each track. They can disagree. Some discs (Denon issues are the example
given) set it only in the tracks; current Exact Audio Copy versions report the TOC flag only, and iTunes silently
de-emphasises on the TOC flag and misses the track-only case [fugato-preemph]. A rip is raw: Exact Audio Copy
writes `FLAGS PRE` per track into the CUE sheet and leaves the samples pre-emphasised [as-preemph-60686] (d, an example
sheet is posted there); dBpoweramp can write a tag that foobar2000's de-emphasis component reads [archimago-2020] (c). A WAV
or FLAC file split from its CUE sheet carries nothing. Archimago also reports a disc whose spectrum suggests
pre-emphasis with no flag set in the CUE file [archimago-2020] (b/d: one listener's inference from a remaster comparison).
In the library scanned here, none of the 35 CUE sheets carries `FLAGS PRE` (e; most albums have no CUE sheet, so this
says little about the rest).

In an S/PDIF
stream the flag is a channel-status bit, and DAC chips can switch de-emphasis on from it automatically: the ES9038PRO
has de-emphasis filters for 32, 44.1 and 48 kHz only and an `auto_deemph` bit that follows the S/PDIF channel status
[es9038pro-ds, register 6]; the AK4499's IIR de-emphasis covers the same three rates [ak4499-ds §9.6] (c). At 705.6k or over I2S there is no flag and no chip filter: **a player feeding a DAC at a
high rate must de-emphasise itself** or the pre-emphasised disc plays ~+9.5 dB bright at 20 kHz.

### 6.2 De-emphasis designs compared (e)

Maximum error against the analogue response over 20 Hz-20 kHz (`eq_design_checks.py` part B):

| design | 44.1k | 48k | 705.6k |
|---|---|---|---|
| SoX `deemph` (RBJ high shelf, 5283 Hz, slope 0.4845, −9.477 dB at 44.1k; 5356/0.479/−9.62 at 48k) [sox-biquads] | **0.062 dB** | 0.055 | n/a (refuses) |
| bilinear, no prewarp | 0.97 | 0.85 | 0.004 |
| bilinear prewarped at 10 kHz | 0.90 | 0.79 | 0.003 |
| matched-z (pole and zero by e^{−T/τ}) | 0.38 | 0.26 | 0.000 |
| impulse-invariant pole, zero matched at Nyquist | 0.27 | 0.24 | 0.002 |

SoX's 0.06 dB claim ("maximum deviation … only 0.06dB (up to 20kHz)" [sox-man]) is reproduced. The first-order
designs fail at 44.1k because the analogue shelf is still falling at Nyquist; at the output rate all of them are exact
to 0.004 dB. Recommendation (f): read the flag (CUE `FLAGS PRE`, or a tag set by the ripper), and apply de-emphasis
at the output rate with the matched-z first-order section; never guess pre-emphasis from the spectrum alone (a bright
master and a pre-emphasised one are not separable without the flag; open question 8.3).

## 7. RIAA in the digital domain (e)

Vinyl ripped flat (no phono stage EQ) needs the RIAA playback curve (time constants 3180, 318, 75 µs). SoX's 44.1k RIAA
(fixed z-plane roots, normalised to 0 dB at 1 kHz [sox-biquads]) deviates from the analogue curve by up to **0.45 dB**
(+0.26 dB at 10 kHz, +0.45 dB at 20 kHz), for the same reason as de-emphasis: the 75 µs pole's analogue response is still
falling at 22.05 kHz. HQPlayer's RIAA plugin asks for an input rate of 192 kHz or more (dsp-09 §9) (c), consistent with
this. At 705.6k a bilinear or matched-z RIAA is exact to hundredths of a dB (same arithmetic as §6.2). Use double
precision: the 3180 µs pole (50 Hz) at 705.6k has |1 − p| = 4.5·10⁻⁴, the same regime as §3.

## 8. Open questions

1. Whether a 3rd-order Nyquist-matched section is worth having at the source rate (likely moot if EQ runs at 705.6k).
2. Listening relevance of cramping: a −2.6 dB error at 20 kHz from a 10 kHz shelf/bell at 44.1k is above the ~1 dB
   broadband detection threshold (dsp-05), but music has little energy there; no controlled test found.
3. How common pre-emphasised CDs are in a real library, and how reliably rippers wrote the flag (0 of 35 CUE sheets here,
   §6.1); a spectral heuristic would need validation against flagged discs.
