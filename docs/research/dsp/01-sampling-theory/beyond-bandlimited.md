# Beyond bandlimited: finite rate of innovation, sparsity, declipping, and the true timing resolution of sampled audio

**Summary.** Signals with a finite number of free parameters per unit time (finite rate of innovation: streams of
Diracs, piecewise polynomials) can be sampled at the rate of innovation and recovered exactly with an annihilating
filter, even though they are not bandlimited; with noise the recovery degrades sharply, and audio is not such a signal,
so FRI and compressive sampling matter to an upsampler only as *models* for repair (declicking, declipping), not for
acquisition. The timing resolution of a sampled bandlimited signal is not the sample period: the Cramér-Rao bound for
locating a known waveform is `1/(2π f_rms √SNR_total)`, which sampling leaves exactly unchanged, and at 44.1 kHz/16 bit
it is about 160 ps for a full-scale 1 kHz tone over 10 ms and 0.8 ps at 24 bits (computed here, and met by a
Monte Carlo estimator). What *is* limited by bandwidth is the separation of two nearby events, a different question.

## Contents
1. Finite rate of innovation (Vetterli, Marziliano, Blu)
2. Compressive and sub-Nyquist sampling, as far as it bears on audio
3. Declipping as a consistent inverse problem
4. Timing resolution: derivation, computation, and the fallacy
5. Locating one event vs separating two
6. What an upsampling player could exploit
7. Limits

---

## 1. Finite rate of innovation

*Short form; the theory with proofs, algorithms, noise thresholds and a computed audio case is in
[finite-rate-of-innovation.md](finite-rate-of-innovation.md).*

**Definition** [vetterli2002 §II]: let `C_x(t_a, t_b)` count the free parameters of x in [t_a, t_b]; the rate of
innovation is `ρ = lim_{τ→∞} (1/τ) C_x(-τ/2, τ/2)`. A bandlimited signal has ρ = 2W (Shannon's 2TW) in this asymptotic
sense, though not under the local definition used in later work [benhaim2010 §III-A]; a Poisson stream
of Diracs with rate λ has ρ = 2λ (a time and a weight per event); nonuniform splines and piecewise polynomials have
finite ρ although they are not bandlimited.

**Result** [vetterli2002 abstract, §III]: such signals "can be sampled uniformly at (or above) the rate of innovation
using an appropriate kernel, and then be perfectly reconstructed". For a τ-periodic stream of K Diracs filtered by a
sinc (or Dirichlet) kernel of bandwidth at least 2K + 1 Fourier coefficients, the samples give the 2K + 1 lowest
Fourier coefficients `X[m] = Σ_k c_k e^{-i2πm t_k/τ}`; these are a sum of K exponentials, which an **annihilating
filter** A(z) of K + 1 taps (zeros at `u_k = e^{-i2πt_k/τ}`) cancels: `(A * X)[m] = 0`. Solving this Toeplitz system
gives the u_k, hence the t_k, then the weights by least squares. Gaussian kernels work as well; infinite-length signals
with bounded *local* rate of innovation are handled by local reconstruction [vetterli2002 §§III-IV]. The method is
Prony's, recast as sampling theory.

**Limits.** The annihilating-filter step is a root-finding / spectral-estimation problem; with noise it needs
oversampling and denoising (total least squares and Cadzow iterations [blu2008]) and its accuracy degrades quickly when
Diracs are close. A recorded transient is not a Dirac stream: it is a bandlimited response of an acoustic system plus
reverberation plus noise, i.e. ρ is effectively the full 2W. FRI is therefore a *model* for specific defects
(clicks, impulsive noise) rather than for music.

## 2. Compressive and sub-Nyquist sampling, as far as it bears on audio

- **Sparse multiband signals** can be acquired at the Landau rate (occupied bandwidth) with known support and at twice
  that blindly [mishali-eldar2009 §II]; the modulated wideband converter does it with mixers and slow ADCs. Audio
  bands are contiguous and low, and uniform ADCs at 192-768 kHz are cheap, so there is nothing to gain in acquisition
  ([bandpass-sampling.md](bandpass-sampling.md) §8).
- **Sparsity as a prior for repair.** Music is approximately sparse in time-frequency dictionaries (MDCT, Gabor), and
  this prior drives the best audio declipping and inpainting methods ([zaviska2021], §3). In sampling-theory terms
  these are *consistent* reconstructions with a sparsity regulariser, i.e. Unser's consistency idea
  ([generalised-sampling.md](generalised-sampling.md) §6) with a nonlinear model space.
- **Bandwidth extension is synthesis, not recovery.** By the converse theorem ([classical-theorem.md](classical-theorem.md)
  §2) the samples are consistent with a bandlimited source; any content a player adds above the original fs/2 comes
  from a model, not from the file. This is worth stating because "restoring" ultrasonic content is sometimes claimed
  for upsamplers (no such claim is examined here; topic 09 surveys commercial claims).

## 3. Declipping as a consistent inverse problem

Hard clipping maps samples to `y_n = x_n` for `|x_n| < θ_c`, else `θ_c·sgn(x_n)` [zaviska2021 eq. 1]. The samples split
into a *reliable* set R and clipped sets H (high) and L (low); a solution is *consistent* if it equals y on R and lies
beyond ±θ_c on H and L [zaviska2021 §II, consistency taxonomy]. The best-performing families in their 44.1 kHz
evaluation are SPADE (sparse analysis/synthesis with hard thresholding), social sparsity, NMF and weighted ℓ1; SPADE
takes 14-64 s of computation per second of audio, plain ℓ1 about 20 s, NMF about 30 minutes [zaviska2021 §V-D, §VI].
Two sampling-theory remarks from the survey's conclusion: digital clipping produces wide-band distortion that *aliases*
("clipping aliasing"), whereas clipping in the analogue domain before an anti-alias filter does not, so "different new
declipping algorithms should be developed" for analogue or alias-free clipping [zaviska2021 §VI]. For a player: a
clipped master's samples define a PW function with inter-sample overs above the clipped plateau (the [engineering page on headroom](../../engineering/headroom-and-true-peak.md)),
which is the same information viewed by the reconstruction filter.

**Modulo ("unlimited") sampling: fold instead of clip.** If the converter folds its input into [−λ, λ]
(a self-resetting ADC) instead of saturating, a bandlimited signal of any amplitude is recoverable from the folded
samples, up to an additive multiple of 2λ, when `T ≤ 1/(2Ωe)` (an oversampling of 2πe ≈ 17 over Nyquist), with
stability to bounded noise including rounding [bhandari2020 §I, Thm 3]. The idea: finite differences of an
oversampled bandlimited signal shrink by ΩT per order (Bernstein), so a high enough difference is below λ and the
folds can be unwrapped. Guo and Bhandari's audio version (EUSIPCO 2026) needs `T < 1/(2Ω)` plus a sample-count
condition, and reports in hardware (modulo ADC at 250 kHz) and on 16-bit recordings: 4 MSBs recovered from 12-bit
wrapped data (16× dynamic-range expansion), ΔSDR > 25-32 dB where the best post-hoc declippers reach about 11 dB
(severe clipping) to 20 dB [guo2026-usf-audio §II-IV, Table I; class (b), authors' own measurement]. For a player
this changes nothing at playback (a released file is already clipped or not); it is the clean statement that
*oversampling buys amplitude range*, and that the information destroyed by a clip is not recoverable by sampling
theory, only guessed by a prior (the declippers above).

## 4. Timing resolution of a sampled bandlimited signal

**The fallacy.** "A 44.1 kHz system cannot place an event more finely than one sample period, 22.7 µs", often set
against psychoacoustic claims of 6 µs inter-aural or inter-speaker discrimination [kunchur2007 abstract]. It confuses
the sampling grid with the information in the samples: a bandlimited event shifted by δ < T changes every sample value,
and the shift can be estimated from them. The journal statement is Lipshitz and Vanderkooy's: for signals band-limited as
the theorem requires, the time resolution "is in fact infinitely fine" and "completely independent of precisely where the
samples happen to fall". They show it on a band-limited impulse and a band-limited step, each sampled at different offsets: the
reconstructions coincide, and "it is not necessary to use a high oversampling ratio to ensure the precise localization
of signal events in time" [lipshitz-vanderkooy2004 §1, Figs. 2-3]. A faster *rise time*, they add, does need a higher
rate: that is bandwidth, not localisation (§5). Montgomery shows the same on the bench [montgomery2013 00:20:57-00:21:45].

**Derivation (standard estimation theory; written out here, e).** Observe `x[n] = A·s(nT - τ) + w[n]`, s known and
bandlimited below fs/2, w white with variance σ². The Fisher information for τ is `J = (A²/σ²) Σ_n s'(nT - τ)²`, so any
unbiased estimator has

```
std(τ̂) ≥ σ / (A · sqrt(Σ_n s'(nT - τ)²)).                                                    (CRB)
```

Because s and s' are bandlimited below fs/2, Parseval for the cardinal series ([classical-theorem.md](classical-theorem.md)
eq. 2) gives `Σ_n s(nT)² = fs ∫ s² dt` and `Σ_n s'(nT)² = fs ∫ s'² dt = fs (2π)² ∫ f² |S(f)|² df` **exactly, for every
τ**. With `SNR_tot = A² Σ s²/σ²` (signal energy over noise variance summed over the samples) and
`f_rms² = ∫ f²|S|² df / ∫ |S|² df`:

```
std(τ̂) ≥ 1 / (2π · f_rms · sqrt(SNR_tot))                                                    (T)
```

The sample period does not appear: **sampling at or above Nyquist loses no timing information**; the limit is the
signal's rms bandwidth and the total SNR. (T) is the same bound as for the continuous-time observation with the noise
limited to the band.

"Infinitely fine" is the noiseless limit of (T). With quantisation, Lipshitz and Vanderkooy say that proper dither "preserves
the perfect time resolution", since it only adds an uncorrelated noise [lipshitz-vanderkooy2004 §2]; (T) puts the number on
that noise. **The condition is the dither.** TPDF dither makes the error zero-mean, white and of constant power q²/4
whatever the signal, which is what (T) with a fixed σ assumes. Without dither the error of a small signal is a distortion
correlated with it [ibid., Fig. 5]; it can shift the estimate instead of scattering it, and (T) does not apply.

**Computed here** (`scripts/timing_resolution.py`, fs = 44.1 kHz, noise = TPDF-dithered quantisation, total variance
q²/4):

| Signal | 16-bit CRB | 24-bit CRB |
|---|---|---|
| 1 kHz sine, 0 dBFS, 10 ms | 164 ps | 0.64 ps |
| 10 kHz sine, -20 dBFS, 10 ms | 164 ps | 0.64 ps |
| 1 kHz sine, -60 dBFS, 10 ms | 164 ns | 639 ps |
| 20 kHz band-limited click, peak 0 dBFS | 203 ps | 0.79 ps |
| same, peak -20 dBFS | 2.0 ns | 7.9 ps |
| same, peak -40 dBFS | 20 ns | 79 ps |

A Gauss-Newton delay estimator on dithered, quantised clicks reaches the bound (400 trials each): measured/CRB =
0.955 (16-bit, -20 dBFS), 0.945 (16-bit, -40 dBFS), 1.006 (24-bit, -40 dBFS). The sampling uncertainty of a 400-trial
standard deviation is ±3.5 %, so the 16-bit ratios are 1.3 and 1.6 standard errors below 1: compatible with chance.
*(the first version also blamed the non-Gaussian error. That can lower the true bound by at most
√(4/4.56), i.e. to 0.936, the information left in TPDF-dithered codes, [generalised-sampling.md](generalised-sampling.md)
§7; but a least-squares estimator uses only second moments and cannot collect it, so it is not the explanation.)* For contrast, the naive "one LSB"
heuristic `q/(2π f A)` (the shift that moves the steepest sample by one LSB) gives 4.9 ns for a 16-bit full-scale
1 kHz sine and 243 ps at 20 kHz: pessimistic because it ignores averaging over many samples, yet still five orders
below 22.7 µs. **Published versions (class (d), blog articles).** Rullgård states this heuristic with half an
LSB as the threshold, `t_min = 1/(2πfa(2^b − 1))`: 110 ps for a full-scale 22.05 kHz tone at 16 bits and 24 ns for
1 kHz at −20 dB [rullgard2018, read via the Internet Archive]; it is a single-sample, undithered threshold, so it
differs from (T) by the √(number of samples) averaging and by dither. Redmon [earlevel2021] and Martin [martin2021] repeat
for a general audience the two points Lipshitz and Vanderkooy made in 2004 (above): no threshold with dither, and a click between
samples reconstructs at its true time. None of them contradicts (T).

**Reading.** At 16 bits a full-level transient can be timed to a few hundred picoseconds and a quiet one (-40 dBFS)
to tens of nanoseconds; at 24 bits, sub-picosecond to tens of picoseconds. The 6 µs psychoacoustic figure is three to
five orders of magnitude coarser than what a 44.1k/16-bit channel can encode for any audible-level content. Kunchur's
experiment concerned a physical speaker displacement, which changes the high-frequency response (a comb-like
filtering), so it bears on *bandwidth*, not on timing quantisation; its audibility and interpretation are topic 05's
(`../05-psychoacoustics-audibility/`).

## 5. Locating one event vs separating two

(T) is about the *position* of one known waveform. *Resolving* two events closer than about 1/(2W) (separating two
clicks 10 µs apart at W = 20 kHz) is a different problem: their sum is a single bandlimited waveform that differs from
one click only in its higher-order moments, and estimating two positions requires SNR that grows steeply as the
separation shrinks below the Rayleigh-like scale 1/W. Candès and Fernandez-Granda make this exact for spike trains
observed through their Fourier coefficients up to a cutoff f_c: if the spikes are separated by at least
`2λ_c = 2/f_c`, total-variation (ℓ1) minimisation recovers locations and amplitudes exactly from noiseless data
[candes-fernandezgranda2014 Thm 1.2]; with bounded low-pass noise δ the ℓ1 error is at most `C₀·SRF²·δ`, where the
super-resolution factor SRF is the ratio of the sought resolution to the native 1/(2f_c) [Thm 1.5]. In audio terms,
with content to W = 20 kHz, events at least 2/W = 100 µs apart can be resolved by such a sparse model; closer events
cost SRF² in noise amplification. With exact noiseless data FRI separates them at any spacing (§1), and with noise the
spacing itself is much better determined than the two amplitudes ([finite-rate-of-innovation.md](finite-rate-of-innovation.md) §6-7). Below the separation scale the
cost is much steeper: for k spikes on a grid finer than the Rayleigh length, the minimax recovery error scales as
`SRF^{2k−1}·σ` (upper and lower bounds), "a partial answer to a question posed by Donoho in 1992"
[demanet-nguyen2014 abstract]. Two clicks closer than 1/W cost SRF³ in noise, three cost SRF⁵: each extra event in
a cluster costs two more powers of the super-resolution factor. So "a sampled system's timing
precision" is SNR-limited, while "its ability to separate events" is bandwidth-limited unless a strong model is
assumed. A higher sample rate helps the second only if the *content* has more bandwidth, i.e. if the source and the
ADC delivered it.

## 6. What an upsampling player could exploit

1. **Nothing for timing.** The reconstruction preserves every bit of timing information in the file; a filter that is
   accurate in the passband cannot improve it, and "time-domain accuracy" claims for longer filters reduce to
   transition-band behaviour ([time-frequency-limits.md](time-frequency-limits.md)).
2. **Optional repair stages with sampling-theory guarantees**: consistent declipping of clipped masters (offline, the
   cost is seconds per second of audio), FRI-based click repair for vinyl transfers. Both are synthesis under a model,
   to be offered as explicit processing, not as "reconstruction".
3. **Inter-sample-aware limiting** already uses the PW model (the [engineering page on limiting and chain order](../../engineering/limiting-and-chain-order.md)).

## 7. Limits
- (T) assumes a known waveform shape and small errors (the CRB's local regime); at very low SNR, ambiguity among
  cycles of a periodic signal (cycle slips) makes real estimators much worse than (T).
- f_rms of real music and real transients was not measured here.
- §5's separation and SRF² results are for sparse spike models observed through low-pass Fourier data; music is
  not such a model, so they bound what a sparse repair could do, not what reconstruction does.
