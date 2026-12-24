# Sampling signals that are not bandlimited: subspace, minimax and Wiener reconstruction, applied to an audio ADC

**Summary.** No recorded signal is bandlimited and no converter has an ideal prefilter, so the useful question is not
"does the theorem hold" but "given these samples, this prefilter and this much knowledge of the signal, what is the
best waveform to output, and how wrong can it be". The answer depends on the prior: a known subspace gives exact
recovery (even of non-bandlimited signals), a smoothness bound gives a minimax filter, a power spectrum gives the
Wiener filter, and the last two are the same formula. Applied to a 44.1 kHz file it names the choices a player has in
the top band (pass, invert the ADC, regret-optimal, Wiener) and bounds the error of each.

*[generalised-sampling.md](generalised-sampling.md) §6 has consistent sampling in short
form; this page is the full theory and its audio case.*

## Contents
1. The setting and the four priors
2. Subspace prior: exact recovery without a band limit
3. A prescribed output space: consistent reconstruction and its angle
4. Smoothness prior: the minimax filter, and minimax regret
5. Stochastic prior: the hybrid Wiener filter, and why it is the same filter
6. Several channels: Papoulis without the band limit
7. Stability from finitely many samples
8. The audio ADC as an instance
9. Which criterion should a player use
10. Limits

Evidence classes, as in [how claims are graded](../../README.md#how-claims-are-graded): (a) established theory, (e) own derivation or computation, (f) own judgement.

---

## 1. The setting and the four priors

A signal x(t) passes a prefilter and is sampled (T = 1 here): `c[n] = ⟨s(t − n), x⟩`, S the space spanned by the s(t − n).
The samples say exactly one thing about x: its orthogonal projection P_S x. Everything in S^⊥ is invisible. A
reconstruction is a digital filter h followed by a kernel w: `x̂(t) = Σ_n (h * c)[n] w(t − n)`, output space W. Write

```
φ_{UV}(e^{iω}) = Σ_k U*(ω − 2πk) V(ω − 2πk)
```

for the sampled cross-correlation of two kernels. What one may ask for depends on what is known about x
[eldar-michaeli2009 Tables I-III]:

| Prior | Free kernel | Kernel prescribed | 
|---|---|---|
| subspace: x ∈ A | **exact**: w = a, `H = 1/φ_{SA}` | best possible: the exact x projected on W |
| smoothness: ‖Lx‖ ≤ U | minimax = smoothest consistent (§4) | consistent, or minimax regret |
| stationary, PSD Λ | hybrid Wiener (§5) | Wiener for the period-averaged error |
| sparse / finite innovation | nonlinear ([finite-rate-of-innovation.md](finite-rate-of-innovation.md)) | |

Shannon's theorem is the first row with A = S = the bandlimited space.

## 2. Subspace prior: exact recovery without a band limit

**Theorem** [eldar-michaeli2009 §II-A, eqs. 9-13]. Let {a(t − n)} and {s(t − n)} be Riesz bases of A and S. Every x ∈ A is
recovered from c[n] by the kernel a and the filter `H(e^{iω}) = 1/φ_{SA}(e^{iω})` if and only if `L₂ = A ⊕ S^⊥`, which for
shift-invariant spaces means `|φ_{SA}(e^{iω})| ≥ α > 0` for almost every ω. The map is the oblique projection onto A along
S^⊥. (a)

No band limit appears. The example worth keeping [ibid., eqs. 18-19]: an impulse train d[n] excites an RC circuit,
`a(t) = τ^{-1}e^{−t/τ}u(t)`; the output has jumps and an infinite spectrum. Sample it after an **ideal low-pass at the
Nyquist frequency**, which throws most of that spectrum away. On the band `φ_{SA} = 1/(1 + iωτ)` never vanishes, so the
signal is recovered *exactly* by

```
H = 1 + iωτ on |ω| < π:     h[0] = 1,   h[n] = τ(−1)^n / n  (n ≠ 0)
```

(checked here by the inverse transform of iω) and an identical RC circuit. The signal has one degree of freedom per
sample, and that, not its bandwidth, is what sampling needs to match.

Three cautions the slogan "non-bandlimited signals can be recovered exactly" omits:

- **The space must be known, including its phase.** The same RC pulses at half-sample offsets lie in a different A; with
  the wrong A the error is not small, it is an oblique projection of the mismatch.
- **Noise is amplified** by the mean of |H|²: here `1 + π²τ²/3`, 5.6 dB at τ = 0.9 samples, 15 dB at τ = 3 (e).
- **Music has no such space.** The room, instrument and microphone do not produce shifts of one pulse on the converter's
  grid. The theorem's use in audio is for *devices*: a DAC's output pulse is a known a(t) on a known grid
  ([converter-chain.md](converter-chain.md)).

## 3. A prescribed output space: consistent reconstruction and its angle

If the output kernel is fixed, ask that x̂, sampled again by the same device, give the same numbers. If
`L₂ = W ⊕ S^⊥` the answer is unique: `H = 1/φ_{SW}`, the oblique projection E_{W,S^⊥} of x onto W [unser-aldroubi1994;
eldar-michaeli2009 eq. 33]. Its error is controlled by the angle between the two spaces:

```
‖x − P_W x‖  ≤  ‖x − x̂‖  ≤  (1/cosθ)·‖x − P_W x‖,       cosθ = ess inf_ω |φ_{SW}| / √(φ_{SS} φ_{WW})             (C)
```

[unser2000 §III; unser-aldroubi1994]. So consistency is near-optimal exactly when the sampling and output kernels are
similar, and "can, in some cases, grow without bound" when they are not [eldar-michaeli2009 §III-B]. Consistency is a
property of the samples, not a guarantee about the waveform. (a)

## 4. Smoothness prior: the minimax filter, and minimax regret

Now nothing is known but `‖Lx‖ ≤ U`, L a weighting operator that penalises what is unlikely (high frequencies). Among all
signals consistent with the samples, take the reconstruction with the smallest worst-case error. **The minimax solution does
not depend on U and coincides with the smoothest consistent signal** [eldar-michaeli2009 eqs. 27-31]:

```
w̃(ω) = S(ω)/|L(ω)|²,         H(e^{iω}) = 1/φ_{S W̃} = 1 / Σ_k |S(ω − 2πk)|²/|L(ω − 2πk)|²                              (MM)
```

With L = 1 this is the minimum-norm reconstruction `S(ω)/Σ_k|S(ω − 2πk)|²`, i.e. simply P_S x.

If the output kernel is also prescribed, worst-case error is too pessimistic a criterion (for L = 1 it returns x̂ = 0).
Eldar and co-authors replace it by the worst-case *regret*, the error in excess of the best possible in W. Its
solution is the projection of (MM) onto W, `H = φ_{W W̃}/(φ_{S W̃} φ_{WW})` [eq. 37]; for L = 1 it is
**x̂ = P_W P_S x**, two orthogonal projections, with these properties [§III-B]:

- `‖x̂ − x‖ ≤ 2‖x‖` always, where the consistent solution has no bound;
- its gain is at most that of the consistent filter at every frequency, so it is quieter with noisy samples;
- it needs no direct-sum condition.

Which is better for a given signal depends on where the signal lies: consistent is exact for x ∈ W, regret is optimal
for x ∈ S.

## 5. Stochastic prior: the hybrid Wiener filter, and why it is the same filter

Let x be stationary with PSD Λ(ω). The linear estimate of x(t) from the c[n] with least mean square error at every t is
[eldar-michaeli2009 eqs. 41-42]

```
W(ω) = S(ω)Λ(ω),       H(e^{iω}) = 1 / Σ_k |S(ω − 2πk)|² Λ(ω − 2πk)       (+ noise PSD in the denominator)            (HW)
```

**(HW) is (MM) with Λ = |L|^{−2}**: the smoothness operator of the deterministic problem is the whitening filter of the
stochastic one. Ramani, Van De Ville, Blu and Unser reach the same equivalence from regularisation theory, with noisy
samples, and show that the best output space is then a shift-invariant space of generalised B-splines, "generally not
bandlimited" [ramani2008 abstract]. Eldar and Unser give the noisy, prescribed-kernel case [eldar-unser2006 abstract]. (a)

**What this settles for the neighbouring topic.** Topic 13 finds that the sampled-data H∞ optimum and the Wiener filter
coincide without a delay limit *and with a free analogue output stage*, a published result [meinsma-mirkin2010, via topic 13
`sampled-data-hinf-and-wiener.md` §3]. The equality above is the H₂/minimax version of the same fact: for each
alias family {ω − 2πk} the problem is a vector with one linear measurement, and each of these quadratic criteria, weighted
by the same prior, picks the same direction, `S*Λ` in that vector. The three routes differ in what they assume, not in
what they output (e; the H∞ proof was derived twice, independently). With a *prescribed* output kernel the
coincidence is lost on both sides: §3-4 here (consistent, regret and Wiener differ), a fixed hold in topic 13.

**When the error is zero.** The sampling theorem for stationary processes is the case where (HW) leaves nothing over.
The first published proof is Balakrishnan's of 1957. The condition is not "bandlimited to fs/2" but **alias-free**: the
mean-square error is zero if no two points of the process's spectrum differ by a multiple of 2π/T, which Yaglom's 1949
error formula already implied; Lloyd (1959) made "the spectrum is disjoint from each of its translates" the general
theorem [drascic2007 §2; Lloyd's wording from the JSTOR abstract]. For a closed band [−π/T, π/T] one more condition is needed: there may not be a
discrete line at both ends [drascic2007 §2], the random-process form of the tone at exactly fs/2 in
[classical-theorem.md](classical-theorem.md) §3. A bandpass process therefore obeys the same zone rule as a
deterministic one ([bandpass-sampling.md](bandpass-sampling.md) §1). (a)

Two consequences that are easy to miss:

1. **The optimal reconstruction is not bandlimited.** (HW) puts energy above fs/2: from one number c(ω) it estimates
   *every* member of the alias family. For the pair (f, fs − f) with ADC gains H₁, H₂ and source powers Λ₁, Λ₂, the image
   at fs − f is emitted with weight `H₂Λ₂/(H₁²Λ₁ + H₂²Λ₂)` and lowers the full-band error by
   `(H₂Λ₂)²/(H₁²Λ₁ + H₂²Λ₂)` (e). For audio the target stops at the audible band, so this part is dropped; but it is the
   correct statement of what a slow roll-off filter "does right", and it is significant only in 22.05-24.1 kHz of a
   half-band recording, where H₂ is not small.
2. **The output is cyclostationary** unless the kernel is bandlimited to π: its statistics repeat at the *sample*
   rate, and with a prescribed kernel no single filter minimises the error at all instants, only its average over a
   period [eldar-michaeli2009 §IV-B]. Images in a DAC's output are that effect seen in frequency.

## 6. Several channels: Papoulis without the band limit

Unser and Zerubia extend Papoulis' expansion ([generalised-sampling.md](generalised-sampling.md) §2) to inputs in L₂ and an
arbitrary output space: exact recovery is given up, consistency with all M channels is kept, and the system is again an
oblique projector onto W [unser-zerubia1998 abstract]. Existence requires the M × M cross-correlation matrix between
analysis and synthesis functions to be boundedly invertible, and the noise and mismatch sensitivity is its condition
number over the band [unser-zerubia1997 Theorem 2]. The practical message for interleaved converters: the correction
matrix is the one Papoulis gives, *and the out-of-band residue of the input goes through it with the same gain as
noise*. Ill-conditioned interleaving therefore amplifies aliasing, not only noise.

## 7. Stability from finitely many samples

All of the above assumes infinitely many samples. With finitely many, truncating the infinite system to a square one
can be unstable even when the infinite problem is not. Adcock and Hansen prove that one can always reconstruct stably
in any Riesz basis from "sufficiently many" samples in another, provided the truncated system is **oversampled** (more
samples than coefficients, solved by least squares) rather than square, and that "sufficiently many" can be computed for
a given pair of bases [adcock-hansen2012 abstract, §1]. For this project the rule applies wherever a finite block is
fitted: bandlimited extrapolation at a stream edge, declipping, nonuniform-sample correction. Never fit as many
coefficients as there are samples. (a; the application is f)

## 8. The audio ADC as an instance

Map the symbols. s(−t) is the ADC's whole prefilter with response H(f) (analogue filter times decimator), W is what a
long interpolation filter can output, the band |f| < fs/2, and x is the microphone signal. In each alias pair, with
`H₁ = |H(f)|`, `H₂ = |H(fs − f)|`, f < fs/2, the four criteria are the four filters

| Criterion | Gain at f | Meaning |
|---|---|---|
| none (pass-through) | 1 | evaluate the file's bandlimited function |
| consistent, (C) | 1/H₁ | undo the droop of the ADC |
| minimax regret, L = 1 | H₁/(H₁² + H₂²) | assume nothing about the spectrum |
| Wiener = weighted minimax | H₁Λ₁/(H₁²Λ₁ + H₂²Λ₂ + N) | assume the spectrum |

**The angle.** `cosθ = min_f H₁/√(H₁² + H₂²)`. For any half-band decimator `H₁ = H₂ = ½` at fs/2, so **cosθ = 1/√2**: inverting
the ADC's droop can cost up to 3 dB over the best possible reconstruction, and no more. For a decimator that is only
−1.6 to −3 dB at fs/2 (the asymmetric designs of current chips) H₁ = H₂ there too, because fs/2 is its own mirror: **the
worst case is 1/√2 for every continuous, monotonically falling prefilter that does not vanish at fs/2** (e). What differs between converters is how wide
the bad region is, not how bad its worst point is.

**Pass-through is not one of the optimal answers but it is close to one.** For a half-band `H₁ + H₂ = 1` (linear phase,
transition region), so the regret filter is `H₁/(1 − 2H₁H₂)`: equal to 1 at H₁ = 1 and at H₁ = ½, and at most 1.21
(+1.6 dB, at H₁ = 0.71, by differentiating) between. For a half-band ADC and a flat prior, **doing nothing is within 1.6 dB of the
regret-optimal gain everywhere in the band**. That is the simple reason behind the 0.5-0.7 dB of
[research-front.md](research-front.md) Idea 1 (e).

**How much the figures depend on the ADC and on the source** (`scripts/exam_adc_sensitivity.py`; MSE over 19-22.05 kHz
relative to the target, noise floor −90 dB; source slope in dB per octave around 20 kHz, 0 to −96):

| Last decimator (2fs → fs) | gain at fs/2 | alias/true, 20-22.05k | pass-through | 1/H | cut at 20k | regret (flat prior) | Wiener | Wiener over pass |
|---|---|---|---|---|---|---|---|---|
| half-band .453/.547, slope 0 | −6.0 dB | −13.3 | −13.0 | −11.8 | −1.7 | −13.5 | −13.5 | 0.4 dB |
| same, −24 | | −15.7 | −15.7 | −14.9 | −2.7 | −16.4 | −16.4 | 0.7 |
| same, −96 | | −23.7 | −26.1 | −26.5 | −7.1 | −27.7 | −28.0 | 1.8 |
| wide half-band .42/.58, slope 0 | −6.0 | −10.2 | −10.8 | −9.6 | −1.7 | −11.2 | −11.2 | 0.4 |
| same, −96 | | −21.6 | −22.9 | −24.9 | −7.1 | −25.6 | −26.3 | 3.4 |
| asymmetric .47/.58, slope 0 | −0.7 | **−4.5** | −6.3 | −6.1 | −1.7 | −8.0 | −8.0 | 1.7 |
| same, −24 | | −7.1 | −9.9 | −9.7 | −2.7 | −11.1 | −11.3 | 1.4 |
| same, −96 | | −15.7 | −22.8 | −22.5 | −7.1 | −21.3 | −23.8 | 1.0 |
| asymmetric .458/.581, slope 0 | −1.5 | −5.8 | −7.7 | −7.1 | −1.7 | −8.9 | −8.9 | 1.2 |
| same, −96 | | −16.9 | −23.9 | −23.2 | −7.1 | −22.8 | −24.5 | 0.6 |
| sharp SRC .465/.500, slope −24 | −119 | −129 | −8.9 | −14.5 | −2.7 | −20.0 | −20.3 | 11.4 |

(all columns after the first in dB; two designs of the first filter, equiripple and Kaiser, agree within 0.1 dB, so the
design method does not matter, the band edges do.) Reading it (e):

1. **The alias level is a property of the converter's corners, not a constant.** "13-16 dB below the true content" is the
   classic half-band with a source falling 0 to 24 dB per octave. For the asymmetric filters of many current chips it is
   only 4.5-8.4 dB for the same sources, and with steep sources it is 16-24 dB for all of them.
2. **A linear Wiener transition still gains little**: 0.4 to 1.8 dB over pass-through for every ADC-direct model
   except the wide half-band with the steepest source (3.4 dB). The regret filter, which assumes a flat spectrum, is
   within 0.3 dB of Wiener up to −24 dB/oct and can be *worse than doing nothing* for steep sources behind an
   asymmetric filter.
3. **"Keep the band" also survives in mean square, with a smaller margin**: pass-through beats the cut by 11-19 dB for the
   half-band, but by 4.6-8.5 dB for asymmetric chips with sources of 0 to −24 dB per octave.
4. **1/H is the worst of the informed choices for ADC files**: it loses 1.3-1.9 dB to Wiener throughout, as the angle
   predicts (at most 3 dB).
5. **For a file made by a sharp converter-to-converter SRC the problem is a different one.** There is no alias; the
   content between the SRC's passband edge and fs/2 is only attenuated, and pass-through leaves 11 dB on the table. That
   is droop correction, limited by the noise floor: the −90 dB floor of the model is kind, real content at 21 kHz is
   often near the dither, and the gain then vanishes. It also needs the SRC's response, which the file does not carry.

## 9. Which criterion should a player use

- **Below about 20 kHz the four filters are the same** to the ADC's passband ripple. The choice exists only in the
  transition band of the recording's converter. (e)
- **The prior that matters is H, and it is not in the file.** A wrong H turns 1/H₁ into a boost of the alias. Pass-through
  is the only one of the four that needs no knowledge, and §8 shows how little it loses. (f)
- **A mean-square criterion does not know what is audible.** It weighs an alias at 21 kHz like true content at 21 kHz. If
  the aim is to remove what never was in the room, the filter is a cut, and it is chosen by psychoacoustics (topic 05) or
  taste, not by any theorem here. (f)
- **For the DAC side** the subspace prior is exact, H is known from the data sheet or a measurement, and the consistent
  filter is the right one ([converter-chain.md](converter-chain.md)). (f)

## 10. Limits

- Everything is linear and shift-invariant. For *stationary* Gaussian signals the Wiener filter is also the best nonlinear estimator;
  for music it is not, and topic 13 owns that question.
- Stationarity makes the members of an alias family uncorrelated. A transient has a coherent spectrum, so f and fs − f are
  related and (HW) is not the optimum for it; no linear time-invariant filter can use that relation, since it changes
  with the transient's position relative to the sampling grid (e). Topic 13 computed what a *time-varying* linear estimator
  gains over 1/H if it knows when and how long a burst is, an upper bound: 19 dB at 1 ms, 2.8 dB at 5 ms [topic 13 `sampled-data-hinf-and-wiener.md` §6].
- Eldar-Unser 2006, Ramani 2008 and Adcock-Hansen were read at abstract and introduction level
  (`sources.md`); Eldar-Michaeli 2009 nearly in full.
- The originals on sampling random processes (Balakrishnan 1957, Lloyd 1959) were not read; §5 takes their statements
  from Draščić's history. Unser-Zerubia 1998 likewise only at abstract level.
