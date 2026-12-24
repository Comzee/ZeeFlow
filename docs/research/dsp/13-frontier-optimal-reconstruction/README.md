# 13 · The frontier: optimal reconstruction beyond the sinc

This topic asks whether anything known in research could reconstruct a 44.1 kHz file better than the long
sinc-type filters that HQPlayer, Chord's M-Scaler and PGGB already use. "Better" here means closer to what the
microphone captured, not just a different sound. The candidates were: control theory's sampled-data H∞
reconstruction (the "YY filter" Sanyo put in millions of chips), Bayesian and model-based estimation, neural
super-resolution, signal-adaptive filters, optimal linear designs nobody ships, and model-predictive (look-ahead)
quantisation. It also re-tests the ideas topics 01-08 proposed against fresh prior-art searches. The short answer:
below 20 kHz nothing can improve on a competent long filter, because the file is already exact there. Between 20
and 22.05 kHz, linear filtering of steady, noise-like content gains a fraction of a dB, and there is a proof with stated
conditions. A signal model can separate aliasing from the partials of a single clean note there, but it breaks on denser material, and what it does for the sound has not been tested. What room remains is on the DAC side: a noise shaper that knows the
individual ladder DAC's measured levels, worth at most about 23 dB near full scale on a DAC like the Gustard R26 (topic 08's example). The principle is old. On a real 16-bit
ladder DAC (2017) it gained 12 dB at 99 Hz but only 3 dB at 999 Hz. And one test is still to be made: no controlled comparison of long
against short filters exists.

## The ten things to know

1. **Yamamoto-Nagahara sampled-data H∞ reconstruction is real, deep and shipped.** It minimises the worst-case
   *analog* error for signals from a model F(s), without assuming a band limit. Sanyo shipped it in 65 million+
   chips to restore the top octave of lossy files; the patent (US 7,324,024, expired) confirms that use (a/c).
   → [`sampled-data-hinf-and-wiener.md`](sampled-data-hinf-and-wiener.md) §1-2
2. **With unlimited delay and a free output stage, the H∞ optimum is the Wiener filter.** This is a published result (Meinsma and
   Mirkin 2010), re-derived here with its conditions. With Yamamoto's fixed hold the two can differ; computed for his
   published examples, the worst cases agree from 4 samples of delay on (a/e). → same §3
3. **YY as published is the wrong tool for a CD file, not a wrong theory.** The framework has a place for the ADC's anti-alias filter; the audio examples leave
   it out or make it negligible, because they target signals that were not sharply filtered. Used on a CD file it rolls off the treble (−3.7 to
   −5.9 dB at 20 kHz) and adds images. With the ADC in the model it becomes the long low-pass we already have (e). → same §5
4. **Topic 01's 0.5-0.7 dB Wiener result holds under stated conditions.** Per time-frequency cell the gain over
   droop-corrected pass-through is exactly 10·log10(1 + α), if true and folded content are uncorrelated. Sounds shorter than about 2 ms
   escape it: with known timing, a burst of 1 ms gains 19 dB (an upper bound, computed) (e/a). → same §6
5. **Line spectra escape that bound too, in clean cases.** On a steady harmonic tone through a half-band ADC, a harmonic model
   cut the 20-22.05 kHz error from −12.8 to −122 dB. A tracker that flags lines whose vibrato is *mirrored* reached −36 to −72 dB on one
   note through a realistic ADC filter, 4-6 dB better than nothing on two notes, and no gain on a glide, dense lines or a 16-bit noise floor. It never made things
   worse (e). The mirrored motion is textbook knowledge; this use of it was not found in print.
   → [`model-based-reconstruction.md`](model-based-reconstruction.md) §3
6. **Neural super-resolution invents rather than reconstructs.** The field's benchmarks stop at 48 kHz, its metrics
   are spectral and perceptual, not sample-level, and embedding classifiers separate its output from real wideband
   audio almost perfectly. One paper reaches 192 kHz, by cascade. It is useful only for lossy sources (Apollo-class
   restoration). Speed is no longer an obstacle: 2025-2026 models claim 14-190x real time (c/b). → [`learned-reconstruction-and-super-resolution.md`](learned-reconstruction-and-super-resolution.md)
7. **Switching filters per track or per block is safe when the filters agree below about 20.8 kHz.** The switching
   error lives only where they differ. Switching *phase* (linear ↔ minimum) is not free: a time-aligned fade sweeps
   1-2 deep notches through roughly 15-21 kHz, with −3 to −4 dB at 15 kHz, for the length of each fade (derived and
   computed, (e)). → [`adaptive-and-time-varying-reconstruction.md`](adaptive-and-time-varying-reconstruction.md) §2-4
8. **Look-ahead (MPC) requantisation cannot pay for 24-bit PCM.** The ceiling is 1.53 dB over plain feedback (a sphere bound, derived). Computed:
   0-0.3 dB at horizons 2-3, 0.7-0.9 dB with a 64-path search. Published gains of 2.6-9 dB at 3-5 bits (Goodwin et al. 2003 and
   followers) are an overload effect near full scale: with 2 LSB of headroom the same test gives 0.9 dB (reproduced, e). → [`frontier-quantisation.md`](frontier-quantisation.md) §2-3
9. **Knowing the ladder's real levels helps far more than looking ahead, but by at most about 23 dB on an R26-like DAC.** In a coarse 8-bit model with large errors a shaper fed
   the exact levels gains 61 dB. With that ladder and its analog noise, topic 08 computes 23 dB at full scale, 5 dB at −20 dBFS and nothing
   at −60, and zero if the full-scale error sits in the output stage. The idea is known: inside converters since 1988-89, and tested host-side on a real
   16-bit ladder by Eielsen and Fleming (2017): +12 dB at 99 Hz, +3 dB at 999 Hz, since drift, glitch and bit interaction are not shaped. (Adhikari et al.'s
   41.5 → 67.0 dB in 2024 was on an *emulated* error.) A model with one weight per bit can make quiet signals worse (e/b). → same §3-4
10. **Topic 07's moment-shaped one-bit placement is a known family** (Craven's 1991 patent matches moments inside the loop; Adams's master/slave modulators,
    ISI-shaping DEM), and the "optimal LTI designs nobody ships" are all known convex problems. Their useful forms
    are already topic 02's right-sized filter and topic 08's droop correction. Choosing the criterion matters more
    than the optimiser: a total-MSE-optimal FIR was 58 dB worse below 20 kHz than a Kaiser sinc (e).
    → [`frontier-quantisation.md`](frontier-quantisation.md) §5;
    [`optimal-lti-designs-nobody-ships.md`](optimal-lti-designs-nobody-ships.md) §1

## Settled
- Without a delay limit and with a free output stage, H∞ and H2 (Wiener) reconstruction coincide (published). With the real ADC in the model the gain over a long
  low-pass is 0.2-1.2 dB worst case, 0.2-1.0 dB in mean square to 24.1 kHz, and nil below 20 kHz.
- Linear and Gaussian estimation of *stationary* content in the alias band is bounded (conditions in §6 of the sampled-data doc).
- Look-ahead requantisation does not help 24-bit PCM in any way that matters.
- Neural SR adds invented, detectable content; it does not reconstruct.
- The principle of a shaper fed with a DAC's levels is published (converters 1988-89) and tested host-side on a real 16-bit ladder (2017: 12 dB at 99 Hz, 3 dB
  at 999 Hz). On a discrete audio ladder it is untested as far as found.

## Contested
- Whether a per-recording 20-22.05 kHz policy helps audibly: three products ship one (HQPlayer aclean, PGGB Dynamic
  Filtering, AuraEngine) with unpublished rules and no measurements.
- Whether transient-adaptive phase is better or worse than a fixed phase: its artefact is now computable, its
  audibility untested.

## Open
- How often real recordings hold sustained partials or any energy at 20-24 kHz (the library survey, agenda P1).
- Whether an external ladder DAC's bit weights are stable enough for a host-side shaper (topic 06 E5).
- Whether trained listeners can tell long from right-sized from apodizing filters under control (agenda P4).
- Whether a real method can use the transient escape (thing 4), which was computed only with the timing known.
- Whether a joint line tracker survives polyphony and reverberation (thing 5).

## What this means for our chain (ranked, judgement (f))
1. **Run the library survey first** (topic 04 Experiment A plus a line detector): it decides whether any
   20-22.05 kHz cleverness has anything to act on. → [`research-agenda.md`](research-agenda.md) P1
2. **Ship the right-sized filter and the DAC-aware droop correction** (topics 02 C1, 08 D(f)): same output, a
   fraction of the cost. → P5
3. **Measure the DAC before a ladder-aware shaper** (as topic 08 concludes). The shaper pays only if the full-scale error is in the ladder,
   static at 1 kHz and measurable, and then near full scale only; the one real-ladder test gained 3 dB at 999 Hz. → P2
4. **If the survey finds content, publish a measured band-edge detector and policy**, and switch only between
   filters that agree below 20.8 kHz. → P3
5. **Run the controlled blind test** that is still missing. → P4
6. **No gain on lossless files**: YY/H∞ reconstruction (within 1.2 dB of the long filter), adaptive Wiener (10·log10(1 + α) dB per cell),
   neural SR (invented content), MPC for PCM (≤ 1.53 dB), learned modulators (no audio result found). Offer neural restoration only as a separate "restore lossy source" feature, if ever.

## Deep documents

| document | what it covers |
|---|---|
| [`sampled-data-hinf-and-wiener.md`](sampled-data-hinf-and-wiener.md) | YY formulation, history, Sanyo use; H∞ = Wiener: theorem, conditions, prior art, fixed hold, finite delay; computed tables; YY outside its scope; topic 01 tested harder; what sampled-data theory still offers |
| [`model-based-reconstruction.md`](model-based-reconstruction.md) | Bayesian view; model families; the alias-separation experiment and its robustness test; alias unfolding above Nyquist; droop deconvolution; what it would take |
| [`learned-reconstruction-and-super-resolution.md`](learned-reconstruction-and-super-resolution.md) | neural SR/BWE 2017-2026, why it is disqualified for fidelity, consistent dequantisation and declipping, learned filters and modulators, real-time cost |
| [`adaptive-and-time-varying-reconstruction.md`](adaptive-and-time-varying-reconstruction.md) | shipped adaptive schemes; switching-error theory; the phase-switch comb (computed); per-recording detection; results |
| [`optimal-lti-designs-nobody-ships.md`](optimal-lti-designs-nobody-ships.md) | the criterion problem (computed); DAC-aware, weighted, time-constrained, joint-with-shaper and multistage designs |
| [`frontier-quantisation.md`](frontier-quantisation.md) | MPC theory; the 1.53 dB ceiling; look-ahead against ladder levels (computed); ladder-aware shaper prior art; pattern-placement prior art |
| [`evaluation-methodology.md`](evaluation-methodology.md) | reference-master pipeline, metrics, limits of PEAQ/ViSQOL/LSD, test material, mistakes caught |
| [`research-agenda.md`](research-agenda.md) | table of 15 candidates; ranked projects P1-P8; what gains nothing and why; what counts as an advance |
| [`sources.md`](sources.md) · [still to read](../still-to-read.md) | every source with read level; what could not be obtained |
| [`examination.md`](examination.md) | a second check of the topic: what was corrected and why, what stays unsettled |
| `scripts/` | `sd_hinf.py`, `sd_wiener.py`, `alias_separation.py`, `mpc_ladder.py`, `phase_switch_comb.py`, `yoneya_lookahead.py`, `goodwin_mhoq.py`, `hinf_finite_delay.py`, `cell_bound_conditions.py`, `alias_robustness.py`, `lookahead_lattice.py`; outputs in `scripts/out/` |

Pointers: classical sampling → [`../01-sampling-theory/`](../01-sampling-theory/README.md); FIR design →
[`../02-fir-design-long-filters/`](../02-fir-design-long-filters/README.md); ΔΣ basics →
[`../07-delta-sigma-dsd/`](../07-delta-sigma-dsd/README.md); noise shaping →
[`../06-dither-noise-shaping/`](../06-dither-noise-shaping/README.md); DAC architecture →
[`../08-dac-architecture/`](../08-dac-architecture/README.md); audibility →
[`../05-psychoacoustics-audibility/`](../05-psychoacoustics-audibility/README.md).
