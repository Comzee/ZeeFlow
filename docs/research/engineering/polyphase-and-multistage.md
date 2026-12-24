# Polyphase and multistage structures

## What is established

**Polyphase decomposition.** An interpolator by L zero-stuffs and then low-pass filters at L·fs0. Most products in that filter multiply a zero, so the filter is split into L sub-filters ("phases") p_k(n) = h(nL + k), k = 0…L−1. Output sample m = nL + k is then the dot product of phase k with the most recent ⌈N/L⌉ input samples. Crochiere and Rabiner's tutorial develops this structure, and its dual for decimation, in its Section III [A2-crochiere1981]. Niemitalo states the practical consequence: "the instruction count per each obtained sample at the new samplerate remains the same as only every Nth tap needs to be computed", while the size of the tap table grows linearly with the ratio [A2-niemitalo2001]. For a rational ratio L/M (for example 160/147 for 44.1k→48k), the same L-phase table is used with an output-to-input step of M. Each output picks phase (m·M mod L) and input offset ⌊m·M/L⌋ [A2-crochiere1981].

**Multistage design (Crochiere and Rabiner).** Crochiere and Rabiner (IEEE TASSP 1975, and summarised in the 1981 Proc. IEEE tutorial) showed that a large factor is cheaper as a cascade of smaller factors. The required FIR length is proportional to F/ΔF: sample rate over transition width. Only the stage that runs at the lowest rate has to realise the narrow transition. Later stages only need to reject images of an already band-limited signal, so their transitions are wide [A2-crochiere1981, Sec. V].

- **Stage specification (decimator; the interpolator is its transpose, with stages numbered backwards).** Stage 1 passband is 0 ≤ f ≤ Fp. Its transition band is Fp ≤ f ≤ F1 − Fs, and its stopband runs from F1 − Fs to F0/2 (eqs. 124a–c, where Fs is the edge of the protected baseband). Aliasing into the band that later stages remove is allowed. Each stage gets passband ripple δp/J; each stage gets the full stopband ripple δs. In the authors' words: "In the stopband the ripple constraint for the composite filter must be δs and this constraint must be imposed on each of the individual low-pass filters as well in order to suppress the effects of aliasing" [A2-crochiere1981, Sec. V-B].
- **Worked example (decimation by 64, δp = 0.01, δs = 0.001, 10 % transition).** A single stage needs 3251 taps and 1625 multiplications per second (per 1 Hz output). A six-stage half-band cascade needs 134 multiplications/s. An optimised three-stage design (M = 8, 4, 2) needs 183, which is 8.9 times less than one stage [A2-crochiere1981, Sec. V-C/D].
- **Closed-form optimum for two stages** (eq. 133a, read from an OCR'd scan, so check against the original before relying on it): M1,opt = 2M(1 − √(MΔf/(2 − Δf))) / (2 − Δf(M + 1)), with M2 = M/M1 and Δf = (Fs − Fp)/Fs. For J > 2 stages the authors used Hooke–Jeeves numerical optimisation. Their rule of thumb is that two or three stages capture almost all of the gain [A2-crochiere1981, Sec. V-D].
- **Half-band filters.** "approximately half of the filter coefficients are exactly zero. Hence the number of multiplications … is half of that needed for a linear phase design, and a quarter of that needed for an arbitrary phase FIR filter." There are two caveats. Passband and stopband tolerances must be equal (use min(δp, δs)). The response is only −6 dB at a quarter of the sample rate, so the first stage of an interpolator may need a full (non-half-band) design if it must reject everything above fs0/2 [A2-crochiere1981, Sec. V-C].

**CIC filters (Hogenauer 1981).** A CIC interpolator is N comb stages (1 − z^−M) at the low rate, a zero-stuffer by R, and N integrators at the high rate. It uses no multipliers, and its system function is H(z) = [(1 − z^−RM)/(1 − z^−1)]^N [A2-hogenauer1981]. The register width needed for exact (modulo) arithmetic is B_max = ⌈N log2(RM) + B_in − 1⌉ (eq. 11) [A2-hogenauer1981]. Hogenauer positions CIC filters as a front end at the high rate, followed by "conventional filters at the low rate" that "clean up" the frequency response [A2-hogenauer1981, Sec. I].

## Formulas

```
Polyphase interpolator, factor L, prototype h of length N (at rate L*fs0):
  y[nL+k] = sum_{j=0}^{ceil(N/L)-1} h[jL+k] * x[n-j]          k = 0..L-1
  MACs per output sample = N/L; MACs per input sample = N; MAC/s = N * fs_in

Rational L/M (polyphase, step M through the L phases):
  y[m] = sum_j h[jL + (mM mod L)] * x[floor(mM/L) - j]
  MACs per output = N/L; coefficient table = N values

Multistage cost (interpolation, stage i from F_{i-1} to F_i = L_i F_{i-1}):
  N_i ~ D(dp/J, ds) * F_i / dF_i          (Crochiere-Rabiner, any FIR length estimate)
  MAC/s = sum_i N_i * F_{i-1}              (no symmetry or half-band savings counted)
  Stage 1 transition: fp -> fs0/2 (or -> fs0 - fp if images in the transition band are allowed)
  Stage i>1 transition: fp -> F_{i-1} - fs0/2

Kaiser length estimate (used here; Kaiser 1974, see [Windowed-sinc interpolation](windowed-sinc.md)):
  N - 1 = (A - 7.95) / (2.285 * 2*pi*dF/F)

Half-band x2 interpolator: h[2k] = 0 except the centre tap, so one polyphase branch is a
  pure delay and the other carries ~N/2 taps (symmetric, so ~N/4 multiplies with pre-adds).

CIC (Hogenauer):  H(z) = [(1 - z^{-RM})/(1 - z^{-1})]^N
  |H(f)| / (RM)^N = | sin(pi f R M / F_hi) / (R M sin(pi f / F_hi)) |^N
  B_max = ceil(N*log2(R*M) + B_in - 1)
```

## Numbers

**Table 3.1.** Kaiser-estimate tap counts and costs for 44.1k→705.6k (L = 16), linear-phase FIR, with no symmetry or half-band zeros exploited. Passband edge 20 kHz; stage 1 stopband starts at 22.05 kHz.

| Plan | 150 dB taps per stage | 150 dB MAC per output (705.6k) | 180 dB taps | 180 dB MAC per output | 180 dB GMAC/s per channel |
|---|---|---|---|---|---|
| 1 × 16 | 3407 | 212.9 | 4126 | 257.9 | 0.182 |
| 2 × 8 | 427 / 153 | 45.8 | 517 / 185 | 55.4 | 0.039 |
| 8 × 2 | 1704 / 24 | 118.5 | 2064 / 29 | 143.5 | 0.101 |
| 4 × 4 | 853 / 53 | 66.6 | 1033 / 64 | 80.6 | 0.057 |
| 2 × 2 × 4 | 427 / 39 / 53 | 44.8 | 517 / 47 / 64 | 54.2 | 0.038 |
| 2 × 2 × 2 × 2 | 427 / 39 / 27 / 24 | 50.3 | 517 / 47 / 33 / 29 | 60.9 | 0.043 |

With fp = 21 kHz (a transition of only 1.05 kHz), the single-stage 180 dB design needs 8055 taps and 503 MAC per output, against 86.6 for 2 × 8. The optimum pattern is the one Crochiere and Rabiner predict: the cheapest plans put **a small factor (2) first, at the low rate, where the sharp transition lives**, then one or two wide-transition stages. Their eq. 133a gives the same answer: Δf = (22.05 − 20)/22.05 = 0.093 and M = 16 give M1,opt ≈ 8.9 for the high-rate stage, so the low-rate stage is ≈ 1.8, i.e. 2 (computed here).

**Kaiser lengths are for a "good enough" filter.** A very long windowed sinc (2^16…2^21 taps at 705.6k) is two to three orders of magnitude longer than the Kaiser minimum for 180 dB. The extra length buys a narrower transition (or a transition that ends exactly at fs0/2 with very low ripple), not more stopband. Table 3.2 shows what such lengths cost in direct polyphase form.

**Table 3.2.** Direct polyphase cost and table size for long single-stage filters at 705.6k (computed here).

| N (taps) | MAC per output | GMAC/s per channel | f64 table | One phase |
|---|---|---|---|---|
| 65 536 | 4 096 | 2.89 | 0.5 MiB | 32 KiB |
| 262 144 | 16 384 | 11.56 | 2 MiB | 128 KiB |
| 1 048 576 | 65 536 | 46.24 | 8 MiB | 512 KiB |
| 2 097 152 | 131 072 | 92.48 | 16 MiB | 1 MiB |

**Cache behaviour (inference from the table sizes).** Intel lists the i9-12900K with "30 MB Intel Smart Cache" and "Total L2 Cache 14 MB" [A2-intel-12900k]. The split of 1.25 MB per P-core plus 2 MB per E-core cluster is inferred from those totals and the 8P + 8E layout, not read from Intel. Consequences:

- With the natural loop order (each output sample computed in turn, phases cycling k = 0…15), a 1M-tap f64 table (8 MiB) is streamed in full from L3 every 16 output samples. That makes the job L3-bandwidth-bound.
- The standard fix is **loop interchange / phase-major blocking**. Compute a block of outputs that share one phase k (y[nL + k] for many n) while that phase's 512 KiB of coefficients sits in L2, then move to the next phase. The output is written with stride L. Each phase's coefficients are then read once per block, not once per output sample.
- f32 coefficients halve the footprint but cost accuracy (see [FFT convolution](fft-convolution.md), Table 4.2: f32 gives about −105 to −135 dB relative error). That is not acceptable for a 24-bit, ≥150 dB target.
- Even blocked, a 1M-tap direct polyphase at 46 GMAC/s per channel is far more expensive than the FFT route of [FFT convolution](fft-convolution.md) (≈ 70–120 flop per output).

**Rational case (computed here).** For 44.1k→48k (L/M = 160/147, prototype at 7.056 MHz, 150 dB, transition 20→22.05 kHz), Kaiser gives N ≈ 34 056 taps, i.e. ≈ 213 MAC per output and a 34 k-coefficient table (272 KiB f64). The cross-family ratios 44.1k→768k = 2560/147 and 48k→705.6k = 147/160·16 would need a 2560-phase table or a cascade (160/147, then ×16).

**Table 3.3.** CIC as a ×16 interpolator (R = 16, M = 1, output 705.6k) (computed here).

| N | Droop at 20 kHz | Gain at the 24.1 kHz image | Extra register bits |
|---|---|---|---|
| 1 | −3.16 dB | −4.8 dB | 4 |
| 3 | −9.47 dB | −14.3 dB | 12 |
| 5 | −15.78 dB | −23.9 dB | 20 |
| 6 | −18.94 dB | −28.6 dB | 24 |

A CIC applied directly to 44.1k data is useless for high-fidelity interpolation: tens of dB of passband droop and almost no image rejection near fs0. It only makes sense as a late stage after the signal has already been oversampled by 4 to 8 with a sharp FIR, which is Hogenauer's own framing. It belongs in DSD/ΣΔ or FPGA paths where multipliers are scarce.

## What it means for a build

- 2 × 8 or 2 × 2 × 4 cuts MACs 4–6× against a single ×16 stage at the same specification (Table 3.1).
- Use phase-major blocking for any polyphase table over about 1 MiB. Keep coefficients f64.
- Leave CIC out of a floating-point chain.
- Rational 44.1↔48 conversion is out of scope as long as each family maps to its own ×16 rate (705.6k / 768k). Avoid cross-family output rates.
