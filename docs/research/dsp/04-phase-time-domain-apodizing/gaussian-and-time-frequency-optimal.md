# Gaussian and other time-frequency-optimal filters: what "optimal" can mean, and what it costs

**Summary.** "Time-frequency optimal" has three different exact meanings, and vendors rarely say which. (1) Minimum
RMS duration × RMS bandwidth: only the Gaussian reaches the bound 1/(4π) (computed 0.0796; a cubic B-spline 0.0798);
a brickwall's RMS duration diverges, so in this sense every sharp filter is maximally bad. A Gaussian *magnitude*
cannot be a brick wall: attenuation in dB grows as f², so −3 dB at 20 kHz means −3.65 dB at 22.05 kHz and −100 dB only
at 115 kHz (dCS's "Gaussian" Filter 5 is consistent with this law at the three
points measured). (2) Maximum energy concentration in a band for a given
duration: the prolate spheroidal (DPSS) window, which Kaiser matches to within 2-4 dB; a Gaussian window is 34 dB
worse at NW = 4 and 112 dB at NW = 10. (3) For a *given* sharp magnitude, the transition shape whose ringing envelope is shortest in
RMS terms: an erf (Gaussian-smoothed) transition, i.e. a sinc times a Gaussian window; computed, it needs a 1.45-1.6×
wider transition than a Kaiser window for the same length and stopband. HQPlayer's "gauss" filters say "optimal
time-frequency response" without saying which; the evidence (half-band variants, apodizing variants, very long
variants) points to meaning (3).

**Contents**
1. The uncertainty principle for filters
2. Why a Gaussian cannot be a brick wall; dCS Filter 5 as a test case
3. Prolate spheroidal functions: the optimal compromise in the energy sense
4. Gaussian-windowed sincs: the shortest ring for a given sharp edge
5. What HQPlayer's "gauss" filters are, as publicly described
6. Analogue analogues: Bessel/Thomson and Gaussian filters
7. Design recipe and consequences

Script: `scripts/gaussian_tf.py` (`.out`).

---

## 1. The uncertainty principle for filters (established theory)

For an impulse response `h` with energy `E`, define the RMS duration `Δt² = ∫(t − t̄)²|h|² dt / E` and RMS bandwidth
`Δf² = ∫ f²|H|² df / E` (two-sided, about 0 for a low-pass). Then

```
Δt · Δf ≥ 1/(4π) ≈ 0.0796,   equality iff h(t) = C·exp(−(t − t̄)²/(2σ²))·e^{j...}  (Gabor 1946; Heisenberg-Weyl)
```
(standard result, stated here without re-reading Gabor; it is the Cauchy-Schwarz inequality applied to `t·h` and `h'`.)

Computed (`gaussian_tf.out`): a Gaussian with −3 dB at 20 kHz has `Δt = 4.68 µs`, `Δf = 17.0 kHz`, product 0.07957;
a cubic B-spline at 44.1k (the 4th-order B-spline of Stuart & Craven's hierarchy) 0.0798, near the bound because
B-splines tend to the Gaussian (central limit theorem) [stuart-craven2019 §4.2]. A sinc cut at 21 kHz has product
0.156, 0.502, 1.586 for 101, 1001, 10001 taps: `|sinc|² t²` does not decay, so `Δt` grows like `√N` without limit;
a Kaiser 120 dB, 20-22.05 kHz design sits at 0.413. **In the RMS sense, sharpness and compactness are exactly
opposed**; this is the precise form of Laako's "inversely proportional ... through a 1/x relationship"
[laako-as-quote] and of Story's (dCS, 1997) argument: "Gaussian filters have a non ringing transient response - if a filter rolls off faster
than a Gaussian, it starts to ring" [story1997]. (As a rule of thumb it holds. Strictly, a B-spline's magnitude has zeros, so
it falls faster than any Gaussian there, and its response is still non-negative.)

The RMS measure weights the far tails by t², so it punishes ringing heavily; it says nothing about stopband depth.
That is why the "optimum" depends on what is being optimised.

## 2. Why a Gaussian cannot be a brick wall

`|H(f)| = exp(−f²/(2s²))` gives `A(f) = 4.343·f²/s²` dB: attenuation grows with the square of frequency, so the
ratio of the −100 dB frequency to the −3 dB frequency is `√(100/3) = 5.77`, whatever `s` is. Computed:

| −3 dB at | at 20 kHz | at 22.05 kHz | at 24.1 kHz | −100 dB at |
|---|---|---|---|---|
| 20 kHz | −3.00 dB | −3.65 dB | −4.36 dB | 115.5 kHz |
| 10 kHz | −12.0 dB | −14.6 dB | −17.4 dB | 57.7 kHz |
| 4.2 kHz | −68.0 dB | −82.7 dB | −98.8 dB | 24.2 kHz |

So a Gaussian reconstruction filter for 44.1k either destroys the top two octaves or leaks images at nearly full
level; it is usable only when the sample rate is far above the audio band. That is exactly how dCS uses it:
"Filter 5 has a Gaussian response (which has no overshoot on transients, with a relaxed roll-off)" for 176.4-384k
only [dcs-vivaldi-manual]. **Check (computed):** Hi-Fi News measured dCS's Filter 5 with 192k input at −0.4 dB at
10 kHz, −1.6 dB at 20 kHz and −6.5 dB at 40 kHz [hfn-vivaldi-one]; a Gaussian through the 20 kHz point predicts −0.40
dB and −6.40 dB. The fit is to
0.1 dB, but three points above −7 dB do not single out a Gaussian. Scaled through the same 20 kHz point
(`tail_and_shape.out` §4a), a cubic B-spline (sinc⁴) gives −0.40 / −1.60 / −6.59 dB, a triangle (sinc²) −6.81 and a
6th-order Bessel −7.00 dB at 40 kHz. The Gaussian and the B-spline both fit within measurement error and part only
beyond 80 kHz (−25.6 against −30.6 dB). So: **consistent with dCS's description, not proof of it.**

## 3. Prolate spheroidal functions: the energy-optimal compromise

Slepian, Landau and Pollak (Bell Syst. Tech. J. 40:43 and 40:65, 1961; the discrete case, Slepian, BSTJ 57:1371, 1978 [wiki-prolate]) asked the question a reconstruction filter designer actually faces: among
sequences of length N, which puts the largest fraction λ of its energy inside `|f| ≤ W`? The answer is the first
discrete prolate spheroidal sequence (DPSS, Slepian sequence), the top eigenvector of the `sin(2πW(m−n))/(π(m−n))`
kernel; its eigenvalue λ₀ is the best achievable concentration and `1 − λ₀` falls roughly like `e^{−2πNW}` (secondary:
standard result, e.g. in scipy's `dpss` documentation and Percival & Walden; not re-read here). Kaiser's I₀-sinh window
is a close closed-form approximation of it with `β = πNW` [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)]. Computed (N = 1001):

| NW | DPSS out-of-band energy | Kaiser β = πNW | best Gaussian window |
|---|---|---|---|
| 4 | −95.3 dB | −93.4 dB | −61.3 dB |
| 6 | −149.0 dB | −146.5 dB | −89.1 dB |
| 8 | −202.9 dB | −199.8 dB | −117.2 dB |
| 10 | −256.9 dB | −252.6 dB | −144.9 dB |

(Recomputed by summing the energy *outside* the band (`tail_and_shape.out` §5a); the first version
formed 1 − λ, which bottoms out near −155 dB. Slepian's asymptote `4√π·2√c·e^{−2c}`, c = πNW, is within 3 dB.)

So the "time-frequency optimal" window *in the energy sense* is the DPSS, Kaiser is within 2-4 dB of it, and a Gaussian
window is 34-112 dB worse at the same time-bandwidth. A Gaussian is optimal for RMS spread (§1), a prolate for energy
leakage (here); they are different optimisation problems with different winners. For an upsampler, whose job is to
keep images below a level (energy outside a band), the prolate/Kaiser family is the right "optimal"; the [engineering page on windowed sincs](../../engineering/windowed-sinc.md)
already recommends Kaiser/DPSS windows for the sinc [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)]. The minimax (equiripple) design is the third
optimum, for peak rather than energy leakage (topic 02).

## 4. Gaussian-windowed sincs: the shortest ring for a given sharp edge

A sinc times a Gaussian window `w(t) = exp(−t²/(2σ_t²))` has, by the product theorem (`ringing-and-gibbs.md` §1),

```
H(f) = rect(f/2f_c) * N(0, σ_f²)   →  an erf-shaped transition, 10-90 % width 2.563·σ_f,  σ_f = 1/(2π σ_t)
h(t) = sin(2π f_c t)/(π t) · exp(−t²/(2σ_t²))   →  the ring envelope falls as a Gaussian, faster than any power
```

Among transitions with a given RMS width, the erf transition is the one whose ring envelope `G(t)` has the smallest
RMS duration (§1 applied to `g` and `G`; my derivation). That is a defensible, exact meaning of "optimal time-frequency
response" for a sharp filter: for a given steepness of the edge, the Gaussian window gives the least RMS ringing.
Computed envelope (`ringing-and-gibbs.md` §2): with a 2050 Hz 10-90 % transition, the ring is −64 dB at 0.5 ms and
−152 dB at 1 ms, against −48 dB and −60 dB for a linear-ramp transition of the same width.

**The cost** is in stopband per tap. A Gaussian window must be truncated; to keep truncation sidelobes below −A dB the
window must have decayed to `10^{−A/20}` at the ends, so `σ_t` is small compared with the length and the transition is
wide. Computed, best Gaussian against best Kaiser, same length, same stopband (`gaussian_tf.out`):

| length N (at 88.2k) | stopband | Kaiser transition (−0.01 → −A dB) | Gaussian window | ratio |
|---|---|---|---|---|
| 255 | 100 dB | 2067 Hz | 3006 Hz | 1.45 |
| 1023 | 140 dB | 696 Hz | 1124 Hz | 1.61 |
| 4095 | 180 dB | 217 Hz | 348 Hz | 1.60 |

The ratio depends on where the transition is taken to start. Measured symmetrically, from where the *passband* error
exceeds 10^{−A/20}, it is 1.56, 1.79 and 1.78 at 100, 140 and 180 dB (`tail_and_shape.out` §5b), and topic 02 finds 1.85 at 200 dB
that way: the two topics agree once the definition is stated.

So for the same transition and stopband, a Gaussian-windowed sinc is about 1.5-1.8× longer than a Kaiser one. Its
reward is a tail that ends cleanly instead of a Kaiser tail that sits at the stopband level until the window's end:
"length" and "ringing duration" stop being the same thing.

## 5. What HQPlayer's "gauss" filters are, as publicly described

Vendor descriptions only [hqp-manual-631 §4.6]:
- poly-sinc-gauss-short / -medium / -long / -xla / -xl: "Gaussian polyphase sinc filter. Optimal time-frequency
  response", with "extremely high attenuation" for long/xla/xl; -xla is apodizing, -xl not;
- poly-sinc-gauss-hires-lp/-ip/-mp ("Gaussian filter for HiRes content");
- poly-sinc-gauss-halfband ("Slightly leaky around Nyquist, but extremely high attenuation") and -halfband-s;
- sinc-MG / sinc-MGa: "Gaussian constant time filter with million taps ... Variant of poly-sinc-gauss-xl / -xla".

Reading (an inference): "polyphase sinc" plus "Gaussian" plus "extremely high attenuation", "half-band"
and "apodizing" variants is consistent only with §4, a sinc windowed by a Gaussian (or a Gaussian-transition design),
not with a Gaussian magnitude (§2), which cannot be half-band, apodizing or highly attenuating near Nyquist. Laako's
own words on the gauss family, "shape of the roll-off curve is different" and "about 50 bits worth of
reconstruction accuracy" [roon-gauss-2021], and his general aim, "as short as possible in the time domain ... while giving as good a frequency domain reconstruction as
possible" [laako-as-quote], fit the same reading.

## 6. Analogue analogues: Bessel (Thomson) and Gaussian filters

The analogue filter with maximally flat group delay is the Bessel (Thomson, Proc. IEE III 96:487-490, 1949) filter;
as its order grows its impulse response approaches a Gaussian [wiki-bessel] and its step overshoot stays below 1 %. Computed (−3 dB at 30 kHz):
step overshoot Bessel 0.43 % (2nd order), 0.84 % (4th), 0.34 % (8th); Butterworth 4.3 %, 10.8 %, 16.3 %; group delay of
the 4th-order Bessel flat to 0.01 µs up to 20 kHz (`phase-and-minimum-phase.md` §7). Their magnitude is slow like a
Gaussian's, which is why they are used as anti-alias/reconstruction filters only where the sampling rate leaves room
(e.g. after a 705.6k DAC, where the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md) shows a gentle filter is enough). The digital counterpart of
"Bessel" is any filter with constant group delay, i.e. linear phase; the time-domain property people associate with
Bessel (no overshoot) belongs to non-negative impulse responses, not to phase.

## 7. Design recipe and consequences

1. Say which optimum a filter serves: RMS compactness (Gaussian/B-spline: no overshoot, slow), energy concentration
   (DPSS/Kaiser: best stopband per tap), or minimax (equiripple: best peak error per tap); and for sharp filters, the
   transition shape (erf = shortest ring for the edge).
2. **A "Gaussian" sharp filter for 44.1k** = sinc at the chosen cutoff × Gaussian window with `σ_t` chosen so the
   window has decayed to the stopband level at the kernel's end: `σ_t = T_half / √(2 ln 10^{A/20})`. For A = 180 dB,
   `σ_t = T_half/6.43`; the 10-90 % transition width is then `2.563/(2π σ_t)`. At a million taps at 705.6k (T_half = 0.743 s)
   that is σ_t = 0.116 s, a transition of 3.5 Hz: far sharper than any recording's edge, so the Gaussian shape buys a
   clean end to the ring, not a short one. For a short ring the transition must be wide (hundreds of Hz to kHz),
   which again runs into the 44.1k constraint of `apodizing.md` §2.
3. **For 88.2k+ sources** a Gaussian-like or B-spline-like reconstruction with a 20-40 kHz transition is clean,
   short and droop-free (apodizing.md §8); this is where the time-frequency optimal families earn their keep.
4. Experiment G: render the same track with Kaiser- and Gaussian-windowed sincs of equal transition centre and equal
   stopband, and difference them; the difference is the tail shape alone (§4), the cleanest possible test of whether
   ring *shape* matters when ring *frequency* and *level* do not change.
