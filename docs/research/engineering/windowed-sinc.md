# Windowed-sinc interpolation

## What is established

**Ideal reconstruction.** A signal band-limited to below fs/2 is fully determined by its samples
and is rebuilt by the Whittaker–Shannon sum, x(t) = Σₙ x[n]·sinc((t − nT)/T), with
sinc(u) = sin(πu)/(πu). This is the ideal low-pass filter (cutoff fs/2) applied to the impulse
train [A1-jos-resample §2–3; A1-lavry2004 pp. 1–8]. Integer-ratio upsampling by L (44.1k → 705.6k
is L = 16, 48k → 768k is L = 16) is the same operation on a grid: insert L − 1 zeros, then
low-pass at the old Nyquist with gain L. In polyphase form, output phase k (k = 0…L−1) uses the
sub-filter h[k + mL]. JOS's resampler stores one "wing" of a Kaiser-windowed sinc and walks
it at L samples per zero-crossing [A1-jos-resample-impl].

**Truncation.** The ideal sinc is infinitely long and decays only as 1/|t|. Cutting it with a
rectangle gives a stopband with "only slightly more than 20 dB rejection"; a Kaiser taper to the
same fifth zero-crossing starts the stopband "close to −80 dB" [A1-jos-resample, Figs. 4–5]. The
window method therefore designs h[n] = h_ideal[n]·w[n]. The frequency response is the ideal
brick-wall convolved with the window's transform W(f). The main-lobe width of W sets the
transition width, and the integrated sidelobe energy of W sets the stopband and passband ripple.
Because the brick-wall is convolved, the passband ripple δp and the stopband ripple δs of a
windowed design are essentially equal; you cannot set them separately, unlike Parks–McClellan
[A1-selesnick-remez p. 25; A1-scipy-kaiserord: "The Kaiser method accepts just a single
parameter to control the pass band ripple and the stop band rejection"].

**The Nyquist (L-th band) property.** If the cutoff is exactly fs_in/2 (the sinc argument is n/L),
then every L-th tap of the ideal sinc is zero except the centre one, at any window. The k = 0 branch is
then a pure delay, and the original samples pass through unchanged. This is a deliberate design
choice. It puts the −6 dB point at 22.05 kHz, so the transition band straddles Nyquist and the
images of 22.05k − ε are only half-attenuated. The alternative is a cutoff below Nyquist (passband
to 20k, stopband from 22.05k), which suppresses imaging completely but loses the exact
pass-through.

**Window families (definitions, coefficients, verified sidelobe levels).**

- *Kaiser (I0-sinh) window* [Kaiser 1974, via A1-heinzel2002 §C.8 and A1-scipy-kaiser_beta]:
  `w[n] = I0(β·sqrt(1 − (2n/(N−1) − 1)²)) / I0(β)`, n = 0…N−1. Heinzel et al. parameterise it
  as β = πα and tabulate the peak sidelobe level (PSLL) against α: α = 3 → −69.6 dB, 4 → −94.4,
  5 → −119.8, 6 → −145.5, 7 → −171.4 dB [A1-heinzel2002 Table 4]. It approximates the discrete
  prolate spheroidal (DPSS/Slepian) window, which maximises energy in the main lobe. Computed
  here, the DPSS at its best NW needs the same transition width as the best Kaiser to within 0.5 %,
  so the Kaiser loses nothing that matters.
- *Cosine-sum windows* `w_j = Σ c_k cos(k·2πj/N)` [A1-heinzel2002 eqs. 79–85, 159–160]:
  - Blackman–Harris minimum 4-term ("BH92", [Harris 1978]): c = 0.35875, −0.48829, 0.14128,
    −0.01168; PSLL −92.0 dB, first zero at ±4 bins, sidelobes fall off as f⁻¹ [A1-heinzel2002 §C.6].
  - Nuttall's windows [Nuttall 1981], as tabulated by Heinzel (Table 3):

    | Name | c0 | c1 | c2 | c3 | SLDR | PSLL dB |
    |---|---|---|---|---|---|---|
    | Nuttall3 | 0.375 | −0.5 | 0.125 | 0 | f⁻⁵ | −46.7 |
    | Nuttall3a | 0.40897 | −0.5 | 0.09103 | 0 | f⁻³ | −64.2 |
    | Nuttall3b | 0.4243801 | −0.4973406 | 0.0782793 | 0 | f⁻¹ | −71.5 |
    | Nuttall4 | 0.3125 | −0.46875 | 0.1875 | −0.03125 | f⁻⁷ | −60.9 |
    | Nuttall4a | 0.338946 | −0.481973 | 0.161054 | −0.018027 | f⁻⁵ | −82.6 |
    | Nuttall4b | 0.355768 | −0.487396 | 0.144232 | −0.012604 | f⁻³ | −93.3 |
    | Nuttall4c ("Blackman–Nuttall") | 0.3635819 | −0.4891775 | 0.1365995 | −0.0106411 | f⁻¹ | −98.1 |

    Heinzel's rule: Σc_k = 0 gives continuity at the boundary and f⁻³ sidelobe decay, Σk²c_k = 0
    gives f⁻⁵, and Σk⁴c_k = 0 gives f⁻⁷ [A1-heinzel2002 eqs. 86–88].
  - A 7-term Blackman–Harris (c = 0.27105140069342, −0.43329793923448, 0.21812299954311,
    −0.06592544638803, 0.01081174209837, −0.00077658482522, 0.00001388721735) is widely
    reproduced and usually attributed to Albrecht's cosine-sum family (ICASSP 2001). **Its
    source was not verified**; computed here, its PSLL is −180.0 dB with the first null at ±7 bins.

**How much transition each window costs.** For a windowed sinc the main-lobe width *is* the transition width.
Computed here (N = 4097, cutoff 0.1 fs) is the transition factor D = N·Δf/fs needed to hold passband and stopband error
≤ δ = 10^(−A/20):

| Window | A = 140 dB | 160 dB | 180 dB | 200 dB |
|---|---|---|---|---|
| Kaiser, best β per A | 9.28 (β 14.57) | 10.68 (β 16.77) | 12.15 (β 19.08) | 13.55 (β 21.28) |
| Kaiser, textbook β = 0.1102(A − 8.7) | 9.48 | 11.41 | 13.53 | 16.24 |
| DPSS, best NW | 9.21 | 10.62 | 12.09 | 13.49 |
| BH7 (−180 dB PSLL) | 12.74 | 13.25 | 13.59 | 27.4 (marginal) |
| BH92 / Nuttall4b / 4c | ≥ 56 (fail) | fail | fail | fail |
| Kaiser 1974 formula (A − 7.95)/14.36 | 9.20 | 10.59 | 11.98 | 13.37 |

The 4-term BH and Nuttall windows cannot reach 140 dB as sinc windows at all. A
windowed sinc reaches roughly PSLL + 30 to 40 dB of stopband: a Kaiser with −109.7 dB PSLL gives
140 dB and one with −163.9 dB gives 200 dB, because the convolution integrates the sidelobes
(computed here).

**Cutoff, transition and stopband trade-offs.** Three choices interact: where the passband ends
(20 kHz is conventional), where the stopband starts (22.05 kHz for no imaging at all, or later if
imaging above the passband is tolerated), and the depth A. The length follows from the
transition width and A ([Very long filters](very-long-filters.md)). Practical anchor points:

- SoX `rate`: bandwidth 95 % (3 dB point) by default, 99 % with `-s`; "very high" quality is
  "95 %, 175 dB rejection, 24-bit mastering". Its `-a` option "allow[s] aliasing/imaging above
  the pass-band", with "reduced (by almost half) transient echo artefacts". Its manual warns
  that bandwidths above 99 % "can cause excessive transient echo" [A1-sox-manpage, `rate`].
- Mastering-grade 44.1k anti-alias specification (as reviewed by Melchior): passband loss
  < 0.1 dB at 20 kHz, "peak ripple 0.00001 dB for highest mastering quality", stopband
  > 120 dB [A1-melchior2019 Table 1].
- *Apodising* filters (Craven 2003/2004) reach the stopband at about 90 % of the lowest Nyquist
  in the chain. They replace the steep roll-off and ringing of earlier filters in the chain, and
  are typically minimum phase [A1-melchior2019 §4, citing Craven JAES 52:216–242 (2004) and AES
  conv. paper 5822 (2003); Craven's own papers: `../dsp/04-phase-time-domain-apodizing/apodizing.md`].

**Passband ripple is a pair of echoes.** Dunn shows that cosine-shaped passband ripple of
amplitude ε at period Δ (Hz) is, in time, a pair of echoes of total amplitude ≈ ε at ±1/Δ
seconds. His table of real converter filters runs from −51 dB to −118 dB echoes at ±0.3 to
0.8 ms. Lagadec & Stockham found ±0.2 dB ripple with a 23 Hz span (echoes of −32 dB at ±40 ms)
"quite perceptible even with untrained listeners" [A1-dunn1998 §2.1, Table 1, citing Lagadec &
Stockham 1984]. A 200 dB Kaiser has passband ripple ≈ 10⁻⁹ dB (computed here), which puts any such echo near −200 dB. For a windowed sinc this mechanism
is negligible; it matters for Parks–McClellan designs with relaxed δp.

**Linear, minimum and intermediate phase.**

- *Linear phase* (symmetric h): constant group delay (N−1)/2 samples. Ringing at the cutoff
  frequency is split equally before and after the main peak.
- *Minimum phase*: same |H|, all zeros on or inside the unit circle. There is no response before
  the main energy, but the group delay depends on frequency and rises toward the band edge.
  Derivations:
  1. *Homomorphic / real cepstrum*: ĉ = IFFT(log|H|); fold it, ĉ_min[0] = ĉ[0],
     ĉ_min[n] = 2ĉ[n] for 0 < n < M/2, ĉ_min[M/2] = ĉ[M/2], and 0 for the negative-time half; then
     h_min = IFFT(exp(FFT(ĉ_min))). This is the method behind scipy's `minimum_phase` and SoX's
     `lsx_fir_to_phase`.
  2. *Hilbert transform* of log|H| (the same thing in the frequency domain).
  3. *Spectral factorisation* (design a filter for |H|², factor it) and *zero flipping* (move each
     zero outside the circle to 1/z*). Both need root-finding, which is hopeless for N in the
     thousands; scipy points to them as alternatives [A1-scipy-minimum_phase, Notes].
- *Numerical issues of the cepstral route* (documented and computed here):
  - The cepstrum of an FIR is infinitely long, so a finite FFT aliases it in time. scipy sets the
    error as ε = 2·n_stop/n_fft (n_stop = number of stopband zeros) and defaults to
    `n_fft = 2**ceil(log2(2(len(h)−1)/0.01))`, i.e. about 200× the length [A1-scipy-minimum_phase].
  - **Trap:** scipy's homomorphic method by default (`half=True`) returns a filter of half the
    length whose magnitude ≈ the *square root* of the original. A 200 dB design came back with a
    96 dB stopband (computed here). `half=False` keeps the full length and
    magnitude (200.0 dB, passband error 1e-7 dB).
  - log|H| of stopband zeros on the unit circle is −∞. A floor (here −250 dB) is harmless for
    the stopband and slightly improves the passband.
  - The ideal minimum-phase response is longer than N, so truncating it to N adds passband
    error. Computed here, for N = 5403, 200 dB, cut back to N taps:

    | n_fft | stopband peak | max passband deviation |
    |---|---|---|
    | 2¹⁴ (3× N) | −196.6 dB | 1.7e-3 dB |
    | 2¹⁶ (12×) | −199.7 dB | 7e-4 dB |
    | 2¹⁸ (48×) | −200.0 dB | 1e-5 dB |
    | 2²⁰ (194×), floor −250 dB | −200.0 dB | 8e-7 dB |
    | 2²² (776×), floor −250 dB | −200.0 dB | 1.1e-8 dB |

    For a million-tap filter the 200× rule asks for a ~2²⁸-point FFT (4 GiB complex128). That is
    feasible offline, not at run time, so minimum-phase tables should be precomputed.
  - Group delay of that minimum-phase filter (computed here): 0.126 ms at 100 Hz to 1 kHz,
    0.158 ms at 10 kHz, 0.52 ms at 19 kHz, 0.81 ms at 20 kHz. The linear-phase original has
    3.83 ms everywhere. So the minimum-phase version has ≈ 0.7 ms of group-delay dispersion inside
    the audio band, all of it in the top octave. That is the "phase errors that can be
    significant at 44.1 kHz" which Melchior attributes to Craven and to Lesso & Magrath
    [A1-melchior2019 §4].
- *Intermediate phase* (SoX `-p 0…100`, `-I` = 25). SoX's code unwraps the phase of the
  linear-phase H (counting π-jumps at the zeros), computes the minimum phase by the cepstrum, and
  then **linearly interpolates the unwrapped phase** between the two:
  `phase = p·(linear-phase ramp) + (1−p)·(min-phase + π-wraps) − π-wraps`, with p = phase/50
  [SoX `src/effects_i_dsp.c`, `lsx_fir_to_phase`, read at
  https://raw.githubusercontent.com/chirlu/sox/master/src/effects_i_dsp.c]. Its FFT work length
  starts at 32 and doubles for every halving of the length, ≈ 16–32× the filter length. The
  manual: "with minimum phase, there is no pre-echo but the longest post-echo; with linear
  phase, pre and post echo are in equal amounts (in signal terms, but not audibility terms); the
  intermediate phase setting attempts to find the best compromise by selecting a small length
  (and level) of pre-echo and a medium lengthed post-echo" [A1-sox-manpage].

**Pre- and post-ringing: what the literature actually says about audibility.**

- *Where and when ringing happens.* A linear-phase low-pass rings at its cutoff frequency, and only
  input content near the transition band excites that ringing. Lavry: the "distortions will
  disappear completely when the input signal has no high frequency energy", and "all the
  objections regarding audio sampling at 44.1KHz, (including the arguments relating to pre
  ringing of an FIR filter) are long gone by increasing sampling to about 60KHz"
  [A1-lavry2004 pp. 1, 9]. SoX: if the lower rate is ≥ 44.1 kHz "the artefacts will lie outside
  the range of human hearing" [A1-sox-manpage]. Both are expert statements, not listening tests.
- *Energy-dispersal argument (pro high rates).* Story (dCS, 1997): sharp anti-alias filtering
  "inevitably causes a ringing transient response", and the energy of a transient is spread in
  time ("defocused"). A Gaussian does not ring, and the paper estimates how much extra bandwidth
  is needed to contain ringing [A1-story1997]. This is a hypothesis with no controlled test.
- *Echo argument.* Dunn (AES 104th conv., preprint 4734, 1998): passband ripple gives discrete pre-
  and post-echoes; a higher rate with a relaxed transition shrinks them. "More work is required to
  evaluate the limits on the perception of the echo effects" [A1-dunn1998 §7].
- *Phase-distortion thresholds.* Preis & Bloom, "Perception of phase distortion in anti-alias
  filters", JAES 32(11):842–848 (1984), measured audibility of the group-delay distortion of
  anti-alias filters [bibliographic data via A1-melchior2019 and search results; **paper not
  read**]. Lipshitz, Pocock & Vanderkooy, "On the audibility of midrange phase distortion", JAES
  30 (1982) is the classic companion [**not read**].
- *Jackson, Capp & Stuart (2014)*, the one controlled listening test of such filters, is taken apart in
  [hi res listening evidence](../dsp/05-psychoacoustics-audibility/hi-res-listening-evidence.md).
- *Reiss (2016) meta-analysis*, JAES 64(6):364–379, doi 10.17743/JAES.2016.0015. As summarised by
  Nittono: over "17 studies published between 1980 and 2016 … discrimination performance was
  only slightly better than chance (M = 52.3 % with a 95 % confidence interval of 50.6–54.0 %)";
  trained listeners scored better [A1-nittono2020, Introduction]. Melchior summarises it as "a
  clear, though small, audible difference that significantly increased when the listening tests
  included standard training" [A1-melchior2019 §4]. It is about high-res formats generally, not
  filter ringing in isolation.
- *Nittono (2020, Sci. Rep.)*: noise bursts at 192 kHz were resampled through 44.1k with
  Audition's default sinc (so carrying the anti-alias filter's time smearing) against the
  original. Neither mismatch negativity nor ABX discrimination showed a difference (N = 38). "The
  current finding indicates that temporal smearing of instantaneous sound onsets induced by the
  anti-alias filter was not detected in the cortex" [A1-nittono2020].
- *State of the debate.* Melchior's JAES review: "The relative amplitude and spectral composition
  of pre-echo peaks versus those of pre-ring have been debated although without clear
  conclusions or definitive studies [76, 81]. The mechanisms for detecting pre- and post-ring at
  the ear's basilar membrane have remained a matter of hypothesis." Minimum-phase filters "are
  causal without pre-ring but in consequence have increased post-ring that may be audible,
  although masked" [A1-melchior2019 §§4–5.1].

## Formulas

```
Ideal interpolation (gain-L, polyphase):   y[mL + k] = Σ_j x[m − j] · h[k + jL],  k = 0..L−1
Windowed-sinc design, cutoff fc (Hz), output rate fs = L·fs_in, N odd, M = (N−1)/2:
    h[n] = L · (2fc/fs) · sinc(2fc·(n−M)/fs) · w[n],      sinc(u) = sin(πu)/(πu)
Nyquist (L-th band) case: fc = fs_in/2  ⇒  h[M + jL] = 0 for j ≠ 0, h[M] = 1
Kaiser window:  w[n] = I0(β·sqrt((1−r)(1+r))) / I0(β),   r = (n−M)/M      (factored form)
I0(x) = Σ_{k≥0} ((x/2)^k / k!)²       (all terms positive; ~41 terms to 1e-17 at x = 25)
Kaiser (1974):  β = 0.1102(A−8.7) (A>50);  0.5842(A−21)^0.4 + 0.07886(A−21) (21≤A≤50);  0 (A<21)
Cosine-sum window: w_j = Σ_k c_k cos(2πkj/N);  Σc_k=0 → f⁻³,  Σk²c_k=0 → f⁻⁵,  Σk⁴c_k=0 → f⁻⁷
Echo from passband ripple (Dunn):  |H| = 1 + ε·cos(2πf/Δ)  ⇒  echoes ε/2 at t = ±1/Δ
Minimum phase by cepstrum (FFT size M_f):
    ĉ = IFFT(log max(|H|, floor));  ĉ_min = ĉ·u,  u = [1, 2,…,2, 1, 0,…,0];  h_min = IFFT(exp(FFT(ĉ_min)))
SoX intermediate phase (p = phase%/50, φ_lin = unwrapped linear phase incl. π-jumps):
    φ_p(ω) = p·φ_lin(ω) + (1−p)·φ_min(ω)
```

## Numbers

- Kaiser PSLL table (above). Kaiser PSLL vs β (Heinzel's α = β/π): β 9.42 → −69.6 dB,
  12.57 → −94.4, 15.71 → −119.8, 18.85 → −145.5, 21.99 → −171.4 dB [A1-heinzel2002 Table 4].
  Computed here: β 14.47 → −109.7 dB, 18.88 → −145.7, 21.08 → −163.9 dB.
- Transition factor D = N·Δf/fs at 140/160/180/200 dB: best Kaiser 9.28/10.68/12.15/13.55.
- Minimum-phase conversion: n_fft ≥ ~50× N keeps a 200 dB stopband with a 1e-5 dB passband
  error; ≥ ~200× with a −250 dB floor gives 1e-6 dB.
- Ringing extent (linear phase, computed here), the time before the peak during
  which |h| exceeds a threshold relative to the peak:

  | Design | half-length | > −60 dB | > −100 dB | > −120 dB | > −144 dB |
  |---|---|---|---|---|---|
  | 140 dB, 20–22.05k, 3331 taps @705.6k | 2.36 ms | 1.16 ms | 1.92 ms | 2.15 ms | 2.30 ms |
  | 200 dB, 20–22.05k, 4757 taps | 3.37 ms | 1.34 ms | 2.32 ms | 2.65 ms | 2.94 ms |
  | 200 dB, 1,048,575 taps, fc = 22.05k | 743 ms | 7.2 ms | 240 ms | 383 ms | 504 ms |

  In every case about −13 dB of the impulse's energy lies before the main lobe (outside ±1 input
  sample). The sinc's own sidelobe energy is set by the cutoff, not by the length. What length
  changes is *how long* the low-level 22 kHz ringing lasts.

## What it means for a build

- Use a Kaiser (or DPSS) window, with β tuned slightly above the textbook formula for
  A ≥ 160 dB (see [Very long filters](very-long-filters.md)). Do **not** use 4-term BH/Nuttall windows as sinc windows: they cannot reach the depth at all.
- Decide explicitly between a Nyquist filter (fc = 22.05k: exact sample pass-through, images just
  above 22.05k only half-attenuated) and a sub-Nyquist cutoff (20k–22.05k: no imaging). Make it
  a named option.
- Generate minimum- and intermediate-phase filters offline with an FFT ≥ 50–200× N and a
  log floor. Never use scipy's default `half=True` path. Store the result as a table.
- Treat "pre-ringing audibility" as an open question. Expose phase as a user choice (linear /
  intermediate / minimum) rather than baking in a claim.
