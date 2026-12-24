# Noise shaping

## What is established

**Error-feedback structure.** [B-W97 §5.2; B-LV01 §1]: the quantiser's total error e (dither included) is fed back
through H(z), which contains at least one delay:

```
v[n] = x[n] − Σ_{k≥1} h_k · e[n−k]
y[n] = Q(v[n] + d[n])
e[n] = y[n] − v[n]                      (total error incl. dither)
⇒ Y(z) = X(z) + NTF(z)·E(z),  NTF(z) = 1 − H(z) = Σ_{k≥0} n_k z^−k,  n_0 = 1
```

Lipshitz and Vanderkooy: "The signal in this loop is very small as long as the quantizer does not overload … with
TPDF dither, E has zero mean, constant variance, and a constant white power spectral density, independent of the
input signal … the negative feedback loop is stable as long as there is no overload, and this is easily achieved
with a multi-bit quantizer Q" [B-LV01 §1].

**Dither inside a noise shaper.** The theory is not automatic, because the quantiser input now contains past dither
through the feedback path. Wannamaker generalises it (Theorem 5.3 / Corollary 5.3 [B-W97 p. 116-117]): in an NSD
shaper with *arbitrary* error feedback and iid mRPDF dither with m ≥ 2, the total error e is wide-sense stationary,
input-independent, and its PSD is the dither-plus-quantisation PSD (white for iid TPDF) times |NTF|².

Two important refinements from the same section:

- **High-pass ("difference") TPDF fails the general theorem.** Wannamaker: the corollary "is not satisfied by
  simple highpass dither formed from the difference of two successive samples of an RPDF random process". His
  counter-example is a one-tap feedback filter with coefficient −0.5 [B-W97 p. 117, Fig. 5.7]. The deviations
  "decrease in size with increasing gain and complexity of the noise-shaping filter", because the quantiser input
  then carries "a large weakly-correlated Gaussian noise which will act as a suitable dither signal" [B-W97 p. 119].
- **Craven's integer-coefficient result.** "A remarkable result has been obtained for one important special class
  of NSD noise shaper designs by Craven. These shapers employ feedback filters, H(z), whose filter coefficients are
  all integers. Craven has shown that any such system produces precisely the same output as the system of Fig. 5.9,
  which employs no feedback" (that is, an equivalent filtered-dither system), as long as 1 − H(z) is minimum phase
  [B-W97 p. 122]. For such shapers the broader class of shaped dithers, high-pass TPDF included, gives the expected
  input-independent spectrum (his Fig. 5.10).
  **`(1−z^−1)^N` has integer coefficients**, so the binomial family is in Craven's class.

Computed here, as a check: N = 3 shapers at fs = 705.6k with static inputs 0, 0.25 and 0.5 LSB.
The total-error PSD normalised by the predicted PSD stays within ±1.2 dB, which is the estimator's own scatter. That
held for iid TPDF and high-pass TPDF, in both the integer binomial shaper and a non-integer, Legendre-optimised one.
So at these loop gains the high-pass-dither defect is below measurement, consistent with Wannamaker's remark.

**Gerzon-Craven noise-shaping theorem** [B-GC89, as restated by Magrath, Theorem 2.2, B-M96 p. 48]:

> "A transfer function NTF_K(z) scaled such that ntf_K(0) = 1, satisfies the relationship
> ∫ log|NTF_K(θ)| dθ ≥ 0. Equality is obtained if and only if NTF_K(z) is minimum phase."

Interpretation [B-M96 p. 48]: on a log-amplitude / *linear*-frequency plot, the area of the NTF above 0 dB must at
least equal the area below it. Noise can only be moved, never removed, and minimum-phase NTFs are the optimum
(Gerzon: they preserve channel capacity). Lipshitz and Vanderkooy use the same theorem to argue about 1-bit
headroom [B-LV01]. Stuart uses it to size a "minimum channel" [B-Stuart].

Consequences:

- *total* noise power always rises: Σ n_k² ≥ 1, by Jensen on the theorem;
- every dB of in-band suppression is paid for, area for area, out of band.

**The `(1 − z^−1)^N` family ("MODN", Tewksbury and Hallock 1978).** This is the pure N-fold differentiator: all N
zeros at DC, FIR, no poles. Magrath: "These filters are optimal in the sense of minimising the baseband noise power
in a manner which is independent of oversampling ratio … The disadvantage of these structures is that the NTF has a
very wide transition band leading to a high power gain by the Noise Shaping Theorem" [B-M96 §2.3.2]. They are what
makes **1-bit** modulators of order > 2 unstable. They are *not* inherently unstable with a multibit quantiser
(next item).

**Stability: multibit versus 1-bit.**

- **Multibit.** Schreier gives the guaranteed-stable condition [B-Schreier-slides p. 15]:
  > "A modulator with NTF = H and STF = 1 is guaranteed to be stable if |u| < u_max at all times, where
  > u_max = nlev + 1 − ‖h‖₁ … In MODN H(z) = (1 − z^−1)^N … ‖h‖₁ = H(−1) = 2^N … nlev = 2^N implies u_max = 1 …
  > This result is quite conservative."

  Units: quantiser step 2, levels ±1, ±3, …. For an M-level quantiser this is simply *no overload*. If the
  quantiser never saturates, |e| stays bounded (≤ Δ/2 undithered, ≤ 1.5 Δ with TPDF), and an FIR NTF makes the
  output error bounded too: |y − x| ≤ ‖NTF‖₁ · max|e|. There is no dynamical instability left. The only failure mode
  is **clipping at full scale**, which turns e into a large error that the shaper then amplifies (the integrator
  wind-up / saturation limit cycles of [B-M96 §2.4]).

  Inference, from the slide's formula plus the TPDF bound: with a 24-bit quantiser and TPDF dither, a binomial
  order-N shaper is guaranteed stable if the signal stays below full scale by **1.5·2^N LSB**. That is the headroom
  column in the table below.
- **1-bit (DSD/SDM).** With two levels the quantiser is *always* in overload in the multibit sense, so stability
  is empirical. **Lee's rule**: the toolbox's `synthesizeNTF` documentation says "Lee's rule states that H_inf < 2
  should yield a stable modulator with a binary quantizer" [B-DSToolbox]. Its default is H_inf = 1.5
  [B-pyDS-synth: `synthesizeNTF(order=3, osr=64, opt=0, H_inf=1.5, f0=0.0)`], and "the parameter H_inf is used to
  enforce the Lee stability criterion". The often quoted "‖NTF‖∞ < 1.5" is the toolbox's conservative default;
  the rule as the toolbox states it says < 2. Both apply to binary quantisers only and are neither necessary nor
  sufficient. `(1−z^−1)^N` has ‖NTF‖∞ = 2^N (+6.02 N dB at fs/2), which is why it is useless for 1-bit above
  order 2 and irrelevant for multibit.

**1-bit is imperfectible; multibit is not.** Lipshitz and Vanderkooy [B-LV01, abstract]: "Single-stage, 1-bit
sigma-delta converters are in principle imperfectible … when properly dithered, they are in constant overload.
Prevention of overload allows only partial dithering … distortion, limit cycles, instability, and noise modulation
can never be totally avoided … multi-bit sigma-delta converters, which output linear PCM code, are in principle
infinitely perfectible." They show a fully TPDF-dithered 7th-order shaper at DSD rates needs "up to ±4 levels; that
is, a 3-bit quantizer is needed to avoid overload" [B-LV01 §4].

The SACD side answered with look-ahead and trellis modulators. Kato's Trellis SDM, then Janssen and Reefman's
Efficient Trellis and Pruned Tree SDM, explicitly optimise the 1-bit decisions over a look-ahead horizon. They are
analysed in Janssen's thesis [B-J10]: trellis gives "an improvement of the signal conversion quality, compared to a
normal SDM … but at a very large computational cost", and there "appears to be a limit on the SNR that can be
achieved with a fifth order 1-bit SDM" [B-J10 §1.4]. The Reefman and Janssen Philips tutorial "Signal processing
for Direct Stream Digital" (2002) is cited as "available upon request" [B-J10 refs] and was not obtained. **None of
the 1-bit machinery (look-ahead, trellis, H_inf tuning) is needed for a 24-bit multibit target.**

**Optimised zeros.** Schreier's `ds_optzeros` (used by `synthesizeNTF(opt=1)`) spreads the N zeros across the band
to minimise in-band noise power [B-pyDS-optzeros]. The tabulated normalised zero positions are exactly the
Gauss-Legendre nodes:

- N = 2: ±1/√3;
- N = 3: 0, ±√(3/5);
- N = 6: ±0.2386, ±0.6612, ±0.9325;
- the table runs to N = 14.

The zeros sit at `exp(±j·r_i·π/OSR)` with OSR = fs/(2B).

Side note: in python-deltasigma 0.2.2 the `opt=1` entry for n = 10 repeats the four n = 8 values; it should hold
five P₁₀ roots. That looks like a bug. The Legendre roots were computed directly instead.

**Psychoacoustically weighted shapers** (Gerzon-Craven 1989; Wannamaker 1992; Lipshitz, Vanderkooy and Wannamaker
1991). These are designed for 44.1/48 kHz, where there is no out-of-band region, so the noise has to be put where
the ear is least sensitive *inside* the audio band. SoX ships them as FIR error-feedback filters [B-SoX]:

- `lipshitz` (5 taps, 44.1k): `2.033, −2.165, 1.959, −1.590, 0.6149`
- `f-weighted` (9 taps): `2.412, −3.370, 3.937, −4.174, 3.353, −2.205, 1.281, −0.569, 0.0847`
- `modified-e-weighted` and `improved-e-weighted` (9 taps), Gesemann's IIR filters, and Shibata 16-20 tap filters
  for 8k-48k.

SoX's "f-weighted" is commonly attributed to Wannamaker's 9-coefficient F-weighted design (JAES 40(7/8):611-620,
1992). Those coefficients were not checked against the paper itself.

At 705.6k the target can differ from the one these shapers have. An audio-band-weighted shaper at 44.1k spends its noise budget at 15-22 kHz;
at 705.6k there are about 330 kHz of inaudible spectrum to dump noise into. The target that uses this is a **flat-band** (in-band-minimising) NTF, which is what `(1−z^−1)^N` and the optimised-zero NTFs are.

**Out-of-band noise in practice.** TI SLAA313 [B-SLAA313 §1.3]: out-of-band noise affects measurement equipment
("slew-rate-limiting of the input stage, aliasing in an ADC, or improper scaling of an auto-ranging circuit"). When
re-processed by a Class-D PWM modulator or another ADC, "the out-of-band noise is modulated or aliased back into the
audible band". TI recommends low-pass filtering in front of such stages.

## Formulas

```
NTF_N(z) = (1 − z^−1)^N = Σ_{k=0}^{N} (−1)^k C(N,k) z^−k
|NTF_N(e^{jω})| = (2 sin(ω/2))^N;  0 dB at ω = π/3, i.e. f = fs/6 (117.6 kHz @705.6k, 128 kHz @768k)
‖NTF‖₁ = Σ|n_k| = 2^N            ‖NTF‖∞ = 2^N (at fs/2)        ‖NTF‖₂² = Σ n_k² = C(2N, N)
Shaped total-error PSD (one-sided):  S(f) = (Δ²/4)·(2/fs)·(2 sin(πf/fs))^{2N}      (iid TPDF)
In-band power:   P_B = (Δ²/4)(2/fs) ∫₀^B (2 sin(πf/fs))^{2N} df  ≈ (Δ²/4)(2/fs)·(2π/fs)^{2N} B^{2N+1}/(2N+1)
Total power:     P_T = (Δ²/4)·C(2N,N)
No-overload headroom (multibit, TPDF):  |x| ≤ FS − 1.5·Δ·‖NTF‖₁ = FS − 1.5·2^N·Δ        (inference from [B-Schreier-slides])
Gerzon-Craven:   ∫₀^π ln|NTF(e^{jθ})| dθ ≥ 0, equality iff minimum phase (all zeros on/inside unit circle)
                 (check: ∫₀^π ln(2 sin(θ/2)) dθ = 0, so the binomial NTF meets it with equality)
Optimised zeros: z_i = exp(±j r_i ω_B), r_i = roots of Legendre P_N, ω_B = 2πB/fs
```

## Coefficients of `(1 − z^−1)^N`, N = 1…10

Computed here and asserted in code: Σ|c| = 2^N and Σc² = C(2N,N).

| N | coefficients n₀ … n_N | Σ\|n_k\| = 2^N | Σn_k² = C(2N,N) | power gain dB | gain at fs/2 dB |
|---|---|---|---|---|---|
| 1 | 1 −1 | 2 | 2 | 3.01 | 6.02 |
| 2 | 1 −2 1 | 4 | 6 | 7.78 | 12.04 |
| 3 | 1 −3 3 −1 | 8 | 20 | 13.01 | 18.06 |
| 4 | 1 −4 6 −4 1 | 16 | 70 | 18.45 | 24.08 |
| 5 | 1 −5 10 −10 5 −1 | 32 | 252 | 24.01 | 30.10 |
| 6 | 1 −6 15 −20 15 −6 1 | 64 | 924 | 29.66 | 36.12 |
| 7 | 1 −7 21 −35 35 −21 7 −1 | 128 | 3432 | 35.36 | 42.14 |
| 8 | 1 −8 28 −56 70 −56 28 −8 1 | 256 | 12870 | 41.10 | 48.16 |
| 9 | 1 −9 36 −84 126 −126 84 −36 9 −1 | 512 | 48620 | 46.87 | 54.19 |
| 10 | 1 −10 45 −120 210 −252 210 −120 45 −10 1 | 1024 | 184756 | 52.67 | 60.21 |

In error-feedback form, H(z) = 1 − NTF(z), so the feedback taps are `h_k = −n_k` for k ≥ 1. For example, N = 2
gives `v = x − (−2 e[n−1] + e[n−2]) = x + 2e[n−1] − e[n−2]`. Faust's `dither_shaped` implements exactly this for
K = 1, 2 [B-Faust].

## Numbers: in-band versus total noise, 24-bit TPDF

Computed here. In-band means 0-20 kHz, by numerical integration of the exact |NTF|². "Total" is
0…fs/2. "RMS" is the rms output error y − x in LSB. "Peak bound" is 1.5·2^N LSB, the worst-case |y − x| (and so the
required headroom), in dB relative to FS peak.

**fs = 705.6 kHz** (flat TPDF in-band = −153.9 dBFS)

| N | \|NTF\| at 20 kHz | in-band dBFS | total dBFS | rms (LSB) | peak bound (LSB / dBFS pk) |
|---|---|---|---|---|---|
| 0 | 0 dB | −153.9 | −141.5 | 0.5 | 1.5 / −135.0 |
| 1 | −15.0 | −173.7 | −138.5 | 0.7 | 3 / −128.9 |
| 2 | −30.0 | −190.9 | −133.7 | 1.2 | 6 / −122.9 |
| 3 | −45.0 | −207.4 | −128.5 | 2.2 | 12 / −116.9 |
| 4 | −60.0 | −223.5 | −123.0 | 4.2 | 24 / −110.9 |
| 5 | −75.0 | −239.3 | −117.5 | 7.9 | 48 / −104.8 |
| 6 | −90.0 | −255.1 | −111.8 | 15.2 | 96 / −98.8 |
| 7 | −105.0 | −270.7 | −106.1 | 29.3 | 192 / −92.8 |
| 8 | −120.0 | −286.2 | −100.4 | 56.7 | 384 / −86.8 |
| 9 | −135.0 | −301.7 | −94.6 | 110 | 768 / −80.8 |
| 10 | −150.0 | −317.1 | −88.8 | 215 | 1536 / −74.7 |

**fs = 768 kHz** (flat TPDF in-band = −154.3 dBFS). Total, rms and peak are identical to 705.6k, because they
depend only on N.

| N | \|NTF\| at 20 kHz | in-band dBFS | total dBFS |
|---|---|---|---|
| 1 | −15.7 | −174.8 | −138.5 |
| 2 | −31.5 | −192.8 | −133.7 |
| 3 | −47.2 | −210.0 | −128.5 |
| 4 | −62.9 | −226.8 | −123.0 |
| 5 | −78.7 | −243.4 | −117.5 |
| 6 | −94.4 | −259.8 | −111.8 |
| 7 | −110.1 | −276.2 | −106.1 |
| 8 | −125.9 | −292.5 | −100.4 |
| 10 | −157.3 | −324.9 | −88.8 |

**Caveat on the very low in-band numbers.** Inference plus arithmetic, computed here: below about −330 dBFS the
in-band figures are mathematical only.

- In IEEE double, rounding v (|v| up to 1) adds a white error of ulp²/12 with ulp = 2^−53. That is −326.9 dBFS full
  band, or **−339 dBFS in 0-20 kHz at 705.6k**, and the NTF does *not* shape it. At high N the real in-band noise
  is set by arithmetic, not by the NTF.
- **In float32 the loop is broken.** For |v| in [0.5, 1) the float32 ulp is 2^−24, **half a 24-bit LSB**, so the
  rounding decision itself is corrupted. Its unshaped floor would be −164.7 dBFS in-band, worse than the flat-TPDF
  floor. The shaper state must be double or wide fixed-point.

**Where the shaped power goes.** Share of the total shaped power by band:

| fs, N | 0-20k | 20-50k | 50-100k | 100-200k | 200k-fs/2 |
|---|---|---|---|---|---|
| 705.6k, N = 5 | −121.9 dB | −78.4 | −46.2 | −16.7 | −0.1 |
| 705.6k, N = 10 | −228 | −145 | −84 | −28.9 | −0.0 |

So essentially all shaped noise lies between 200 kHz and Nyquist, above the NTF's 0 dB point at fs/6.

**Absolute ultrasonic level at the DAC output.** At 2 Vrms full scale (computed here):

| N | Total shaped noise |
|---|---|
| 3 | 0.75 µV rms |
| 5 | 2.7 µV |
| 8 | 19 µV |
| 10 | 73 µV |

A NOS DAC's zero-order hold attenuates this very little: sinc(f/fs) at fs = 705.6k is −0.3 dB at 100 kHz,
−1.2 dB at 200 kHz, −2.8 dB at 300 kHz and −3.9 dB at fs/2. The analogue post-filter has to do the work.

**Optimised zeros versus binomial** (computed here, product-form evaluation). In-band (0-20 kHz)
gain of the Legendre-optimised NTF relative to `(1−z^−1)^N`, the same at 705.6k and 768k:

| N | in-band change | ‖NTF‖₁ opt / binomial | power gain opt / binomial (dB) | ‖NTF‖∞ (dB) |
|---|---|---|---|---|
| 2 | −3.5 dB | 4 / 4 | 7.75 / 7.78 | 12.02 |
| 3 | −8.0 | 8 / 8 | 12.96 / 13.01 | 18.02 |
| 4 | −12.8 | 16 / 16 | 18.38 / 18.45 | 24.02 |
| 5 | −17.9 | 32 / 32 | 23.93 / 24.01 | 30.03 |
| 8 | −34.0 | 252 / 256 | 40.96 / 41.10 | 48.04 |
| 10 | −45.1 | 1005 / 1024 | 52.49 / 52.67 | 60.04 |

So spreading the zeros buys about 3.5 dB at N = 2, 18 dB at N = 5 and 45 dB at N = 10 of *in-band* noise, at almost
no cost in total power or ℓ₁ norm. Out-of-band behaviour (headroom, ultrasonic power) is essentially that of the
binomial.

The price is that the coefficients are not integers, which loses Craven's equivalence and the trivially exact
integer implementation (see implications).

**Simulation check** (computed here). A 24-bit quantiser with iid TPDF, x = −6 dBFS 997 Hz sine,
fs = 705.6k, 65 536 samples:

| N | e variance / (Δ²/4) | max\|e\| (LSB) | rms(y − x): measured / theory (LSB) | max\|y − x\| / bound (LSB) |
|---|---|---|---|---|
| 3 | 1.003 | 1.46 | 2.2 / 2.2 | 9 / 12 |
| 8 | 1.006 | 1.46 | 56.9 / 56.7 | 220 / 384 |

The observed peak is about half the bound. Undithered high-order shapers self-oscillate on a small DC input;
with TPDF the spectrum is the predicted smooth one.

## Overload, clipping and limit cycles

- **Multibit overload.** The only real instability is the quantiser clipping at ±FS. When it clips, e jumps far
  beyond 1.5 LSB and is fed back through ‖h‖₁ ≈ 2^N, so a high-order shaper can turn one clipped sample into a long
  burst of large errors (saturation limit cycle, [B-M96 §2.4]).
- **Fix.** Keep the shaper input below `FS − 1.5·2^N·Δ`. At N = 10 that is 1536 LSB, or
  −0.0016 dB below FS. The limiter in the volume stage must target
  that ceiling, not 0 dBFS. As a belt-and-braces measure, if a clip does happen, clamp e[n] to ±1.5 Δ before storing
  it (inference; SoX simply clips the output and counts clips [B-SoX]).
- **SoX's practice.** It pre-attenuates the signal by `(2·mult + 1)` LSB worth of headroom, where mult is the
  per-filter gain `gain_cB` "chosen so clips are few if any, but not guaranteed none" [B-SoX dither.c]. It also
  auto-disables dither on digital silence or on input that is already at target precision (a `history` of the low
  bits). That keeps true digital silence silent, but the shaper state is then reset.
- **Limit cycles and idle tones** are a dither problem, not an order problem. With iid TPDF inside the loop the
  error statistics are fixed (Theorem 5.3 [B-W97]) and there are no idle tones. Without it, see the simulation
  above.

## Ultrasonic energy and DAC/amp concerns at 705.6k

This list is inference unless cited.

1. **Level.** For N ≤ 5 the total shaped noise is ≤ −117 dBFS: below the DAC's own analogue noise, and harmless. At N = 10
   it is −89 dBFS rms, nearly all of it at 200-350 kHz: tiny for amplifiers and tweeters, and orders of magnitude below a DSD64
   stream's ultrasonic noise, but far above everything else in that part of the stream.
2. **It exercises the ladder.** At N = 10 the rms is 215 LSB, so about 8 low bits of an R-2R ladder toggle randomly at
   every sample. Ladder DNL, glitch energy at bit transitions and code-dependent settling are then driven hard by
   the noise. Any nonlinearity intermodulates the 200-350 kHz noise back into 0-20 kHz (the same mechanism TI
   describes for Class-D and ADC inputs [B-SLAA313]). With a flat-TPDF or low-order shaper only the bottom 1-3 bits
   toggle. **This is the main argument against a high N for a NOS R-2R target, and it can only be settled by
   measurement** (open question).
3. **Measurement artefacts.** Analysers with slew-limited inputs or auto-ranging misread such signals [B-SLAA313].
   Measure through a 20-80 kHz low-pass when judging in-band performance.
4. **No benefit in band.** The flat 24-bit TPDF floor at 705.6k (−154 dBFS) is already 10-30 dB below any analogue
   stage. N = 3 gives −207 dBFS in band. Every order beyond about 3 adds about 5.8 dB of ultrasonic power and
   doubles the peak excursion, and buys nothing that can reach the output.

## What it means for a build

- With a 24-bit output word, a shaper made only of feedback taps is stable as long as the input stays below full scale by
  1.5 LSB times the sum of the absolute NTF coefficients. Set the limiter ceiling from that figure. Lee's rule is for one-bit loops.
- At 705.6k and 24 bits, orders beyond about 3 to 5 bring nothing in band that can reach a DAC's output, and each one adds
  about 5.8 dB of ultrasonic noise and doubles the peak excursion. Keep the order a setting and choose it by measuring the DAC.
- For more in-band suppression at the same order, spread the zeros across the audio band (−18 dB at N = 5).
- Integer coefficients allow an exact 64-bit integer loop, which gives the same bits on every machine. In floating point,
  use double: single precision corrupts the rounding decision itself.
- Use independent TPDF dither inside the loop. Do not use 44.1k psychoacoustic shapers at 705.6k; they aim at the wrong band.
