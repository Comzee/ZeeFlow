# Optimal LTI designs nobody ships: DAC-aware, weighted, time-constrained, joint with the shaper

**Summary.**
1. Every "optimal" linear interpolator is optimal for a *criterion*, and the criterion decides the result. Computed
   here: the finite-length FIR that minimises total analog MSE beats a Kaiser sinc on the total by 0.1 dB, yet is
   58 dB worse below 20 kHz, because the total is dominated by content above 24.1 kHz that no filter can recover
   (`sampled-data-hinf-and-wiener.md` §8). The audio band must be weighted explicitly.
2. The DAC-aware design (interpolator × inverse of the hold and the analog stage, topic 08's D(f)) is the
   sampled-data optimum at 16x into a NOS ladder. It is known theory, and the gain is small (0.0115 dB droop at 20
   kHz at 705.6 kHz) but measurable.
3. Psychoacoustic weighting, time-domain constraints (pre-ringing envelopes) and DPSS optimality are all convex
   design problems with known solutions (least squares, LP/SOCP, eigenvectors). Topics 02 and 04 already show the
   answers within 1.5 % of each other. The one with a measurable effect is the right-sized filter C1 (topic 02):
   weighting by "nothing above 21 kHz is needed" cuts length 86-fold.
4. Joint design of interpolator and noise shaper (images matched to the shaped-noise floor instead of to an absolute
   200+ dB) is standard in ΔΣ DAC chip design and is a cost saving, not a quality gain, for a host player with spare
   CPU.
5. Result: against a long filter the gain in 0-20 kHz is the droop correction of point 2; the useful designs are known
   and cheap (D(f) for NOS, C1). The frontier is not in LTI design.

## Contents
1. The criterion problem
2. DAC-aware design
3. Weighted and psychoacoustic criteria
4. Time-domain constrained designs
5. Joint interpolator and noise-shaper design; multistage
6. Results

---

## 1. The criterion problem ((e), computed)

`scripts/sd_wiener.py`, corrected second run (`scripts/out/sd_wiener.out`): half-band ADC, programme at −20 dBFS in
0-20 kHz, 16-bit source. Error power by band, signal term:

| design | 0-20 kHz | 20-22.05 kHz | total 0-352.8 kHz |
|---|---|---|---|
| Kaiser sinc 22.05 kHz, 32 taps/phase | −72.5 dBFS | −59.9 | −46.86 |
| FIR Wiener (total-MSE optimal), 32 taps/phase | **−79.0** | −65.8 | −47.06 |
| Kaiser sinc 22.05 kHz, 128 taps/phase | **−159.8** | −61.7 | −46.98 |
| FIR Wiener, 128 taps/phase | −102.2 | −72.0 | −47.11 |
| unconstrained Wiener (limit) | −152.4 | −72.4 | −47.11 |

At short lengths (512 taps) the total-MSE optimum is also better in band. At 2,048 taps it spends its freedom on the
20-24 kHz region and leaves the audio band 58 dB worse than a plain windowed sinc, while the total moves by 0.1 dB,
because the content above 24.1 kHz (−48.2 dBFS here) dominates it and cannot be recovered. **An "optimal" design
for this chain is a weighted design: hard constraints or very high weight on 0-20 kHz accuracy, then whatever the
criterion favours for 20-22.05 kHz.** This is why topics 02 and 04 specify filters by band-wise ripple and
attenuation rather than by one scalar error.

## 2. DAC-aware design

At 16x into a NOS ladder the output is a zero-order hold at 705.6/768 kHz with a gentle analog stage. The
sampled-data optimum is the ideal filter times the inverse of hold and analog response in band (derivation in
`sampled-data-hinf-and-wiener.md` §7.1; the target D(f) = 1/[sinc·H_a·H_τ] is topic 08's,
[`../08-dac-architecture/zoh-nos-mathematics.md`](../08-dac-architecture/zoh-nos-mathematics.md) §7). Droop at 20
kHz is 0.0115 dB at 705.6 kHz. The analog stage of the actual DAC (R26: about 1 dB down at 90 kHz, topic 08)
contributes less in band. **Known; tiny; cheap: fold it into the first stage's design once the DAC's response is
measured** (topic 08's experiments).

## 3. Weighted and psychoacoustic criteria

- **Weighting by hearing.** Below 20 kHz any competent filter's error is already 100+ dB under audibility (topic 05
  thing 7), so a hearing weight changes nothing there. Above 20 kHz hearing weights are zero, and the remaining
  question is what the playback chain does with ultrasonic content (intermodulation, topic 05). The useful form of
  "psychoacoustic weighting" is therefore a *band-split*: exact below about 20-21 kHz, free above. That is topic 02's
  right-sized filter C1 (12,207 taps, the same below 21 kHz as a million-tap filter). **Known in spirit; C1 is the
  concrete form, and topic 02 already proposes its null test.**
- **Weighting by the ADC** (this topic §1): the band where the file's content is uncertain (20-22.05 kHz) is the only
  place where the criterion has a choice; `sampled-data-hinf-and-wiener.md` shows that every criterion lands within
  0.2-1.2 dB there.

## 4. Time-domain constrained designs

Designing an FIR filter with constraints on its impulse response (a pre-ringing envelope below −X dB before −T,
bounded overshoot) and a minimax or least-squares frequency objective is a linear or second-order cone program.
This is classical: Rabiner's LP designs with time constraints (1972) and constrained least squares
(Selesnick-Lang-Burrus 1996) (a, secondary: not re-read here). Topic 04 maps the trade exactly: "time-frequency
optimal" has three meanings with three winners (Gaussian, DPSS, erf). Apodizing trades band-edge attenuation for ring length. A constrained optimiser
would produce designs *on* those trade-off curves, not beyond them. **Known; no fidelity gain beyond picking a point
on topic 04's curves, and topic 05 found no controlled test that says which point is audible.**

## 5. Joint interpolator and noise-shaper design; multistage

- **Joint design.** The shaper's NTF lifts requantisation noise into 24-352.8 kHz. Images of the programme left by
  the interpolator sit in the same region. ΔΣ DAC chips size the interpolator's stopband to the modulator's shaped
  floor and no further (standard practice in ΔΣ converter texts, (a), secondary). For a host player with spare
  CPU there is no cost pressure, and attenuating images far below the shaped floor costs nothing audible. **Known;
  a cost optimisation only.** One case is not only cost: on a NOS ladder the ultrasonic total (images + shaped
  noise) drives the analog stage's slew and IMD (topic 08), so the *sum* has a budget. Topic 06 D1 (convex NTF
  design with an out-of-band constraint) is the place to add the image residual as a fixed term.
- **Multistage cascades.** Topic 03 computed that a two-stage plan equals the single stage to 10⁻⁹ dB in band and
  −196 dB at the images, at about 4x fewer flops, and found r8brain's ×16 cascade 25-35 dB short of its own setting.
  **Known; an implementation choice.**

## 6. Results

| design | prior art | result |
|---|---|---|
| total-analog-MSE optimal FIR (unweighted) | Wiener; sampled-data H2 | **wrong criterion** for this chain (computed: −58 dB in band at 128 taps/phase) |
| DAC-aware (inverse hold and analog stage) | sampled-data theory; topic 08 D(f) | **known; small; do it** once the DAC is measured |
| psychoacoustic weighting | perceptual coding; topic 02 C1 | **known**; C1 is its useful form |
| time-domain constrained minimax | Rabiner 1972; Selesnick et al. 1996; topic 04 | **known**; points on known trade-off curves |
| DPSS-optimal window | Slepian; topic 02 | **known**; Kaiser within 1.5 % |
| joint interpolator + shaper | ΔΣ chip practice; topic 06 D1 | **known**; cost, plus an ultrasonic budget term for NOS |
| multistage cascade | Crochiere-Rabiner; topic 03 | **known**; implementation choice |
