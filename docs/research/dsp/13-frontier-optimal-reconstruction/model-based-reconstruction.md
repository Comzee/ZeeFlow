# Model-based reconstruction: Bayesian, sparse, sinusoidal and harmonic models of the band a filter cannot fix

**Summary.**
1. For a Gaussian stationary signal model the Wiener filter is the best estimator of any kind, and topic 01's
   0.5-0.7 dB is what it gives for music-like spectra (`sampled-data-hinf-and-wiener.md` §6). Real music is neither Gaussian nor stationary.
   Its sustained partials are *lines*, and a folded partial generally lands on a different frequency from every true
   one, so a model that knows where the lines are can remove the alias.
2. Computed here on a harmonic tone through a half-band ADC model (true partial at 20.46 kHz, folded partial at
   21.78 kHz, alias 12.8 dB below the true content in 20-22.05 kHz): a frame-wise harmonic model with f0 estimated from
   the alias-free partials removes the alias to −122 dB relative; with piano-like inharmonicity a model that also
   fits the inharmonicity B gets −105 dB; with vibrato a tracker that calls a line "folded" when its frequency
   modulation is *mirrored* against a lower partial's gets −62 dB. **These are clean, single-note, loud-treble cases.** With a real ADC filter and harder material
   (§3b) the tracker still works for one modulated note, needs an amplitude law to do well (−36 or −72 dB), gains 4-6 dB with two notes at once, and gains nothing for a glide, close
   lines, a low note, or a folded line near the noise.
3. Noise-like content (cymbals, breath, reverb) has no lines, and its folded part stays: in the mixed case the error
   floor was the folded noise (−62 dB relative), which no model touched.
4. The stakes are small in absolute terms. The band holds the recording's weakest content, the folded part of it
   is 13-16 dB lower again, and none of it is audible on the evidence of topic 05. The method is a real piece of
   signal processing (using the mirrored-FM cue to classify ADC aliases in one recording was not found in print), but as a product feature it is a research
   curiosity until topic 04's Experiment A shows sustained partials near 20-24 kHz in real recordings.
5. Classical model families (AR/LPC extrapolation, spectral band replication, sinusoidal modelling, sparse and FRI
   recovery, consistent dequantisation and declipping) either invent content (bandwidth extension) or repair known
   damage. None improves the faithful reconstruction of an undamaged 44.1 kHz file below 20 kHz.

## Contents
1. The estimation problem and the Bayesian view
2. Model families and what each can do for a 44.1 kHz file
3. Experiment: separating the folded partials in 20-22.05 kHz
   3b. How robust is it?
4. Alias unfolding: recovering content above Nyquist from the ADC's transition band
5. Deconvolving the ADC's droop: when it helps and when it hurts
6. What it would take to make this real
7. Results

---

## 1. The estimation problem and the Bayesian view

What is uncertain in a 44.1 kHz file (topic 01 §4, topic 12): (i) in 20-22.05 kHz the true content attenuated by the
ADC's transition A(f), plus the content of 22.05-24.1 kHz folded about 22.05 kHz; (ii) everything above about 24 kHz,
which the ADC removed; (iii) the requantisation noise; (iv) sometimes clipping and lossy coding. Below 20 kHz a
competent ADC leaves 94-126 dB of alias protection (topic 01) and there is nothing to estimate.

The Bayesian answer is the posterior mean E[x_c | samples] under a prior for x_c. For a Gaussian stationary prior it
is linear: the Wiener filter, which is optimal among all estimators. That is topic 01's result, with its conditions in
`sampled-data-hinf-and-wiener.md` §6. Any gain must come from a non-stationary or non-Gaussian prior:
- *line (sinusoidal) structure*: sustained partials, harmonic or nearly so;
- *sparsity* in time or time-frequency: transients (a burst of known timing under about 2 ms escapes the bound even linearly, same §6), few active components;
- *learned priors*: diffusion or flow models (`learned-reconstruction-and-super-resolution.md`), used as posterior
  samplers [moliner2022].

The per-cell identity (5) of that doc, gain = 10·log10(1 + α) for uncorrelated content, still holds per time-frequency cell. Line spectra
escape it because a true partial and a folded partial occupy *different* cells when resolution is fine enough
(α is 0 in one and ∞ in the other), not because the bound is wrong.

## 2. Model families and what each can do for a 44.1 kHz file

| family | what it assumes | what it can do here | evidence |
|---|---|---|---|
| AR / linear-prediction extrapolation | the spectrum is an all-pole envelope | extends the envelope above 22.05 kHz (bandwidth extension) or fills gaps; cannot tell alias from signal inside the band | (a) classical; speech BWE literature surveyed in [yang2026-survey] |
| spectral band replication (HE-AAC) | high band ≈ transposed low band with transmitted envelope | invents highs; for codecs, not for lossless files | (a) |
| sinusoidal / harmonic modelling (McAulay-Quatieri, Serra's SMS lineage) | the signal is a sum of slowly varying partials plus noise | **separates folded partials from true ones** when the partial frequencies are known or trackable (§3) | (e) computed here |
| sparse and compressive recovery | few non-zero coefficients in some dictionary | dequantisation and declipping within consistency sets [zaviska2020-dequant; zaviska2020-declipping]; music is not sparse enough to recover the band above Nyquist | (a/c) |
| finite rate of innovation | a few parameters per unit time (spikes, piecewise polynomials) | exact in theory; noise-sensitive for some families [benhaim2010-fri]; music does not fit | (a); topic 01 `beyond-bandlimited.md` |
| learned priors (diffusion, flow, bridge) | the data distribution | invent plausible highs; detectably synthetic [silaev2026] | (c) |

## 3. Experiment: separating the folded partials in 20-22.05 kHz (computed here, (e))

**Setup** (`scripts/alias_separation.py`, output `scripts/out/alias_separation.out`). A 1.5 s tone with f0 = 1,860 Hz
and 13 partials at −6 dB per octave (fundamental 0.3 of full scale), 24-bit TPDF requantisation. The ADC is the
PCM1804-class half-band decimator used throughout this topic, modelled exactly for *steady* line spectra (with vibrato the true gain would move with the frequency; the script keeps it
fixed, an error corrected in §3b): a partial at
ν < fs/2 appears with gain A(ν); one at fs/2 < ν < fs appears at fs − ν with gain A(ν). In 20-22.05 kHz the file
holds the true 11th partial at 20,460 Hz and the folded 12th partial (22,320 Hz → 21,780 Hz, A = −12 dB). The target
is the acoustic content below 22.05 kHz at full amplitude; the metric is the error power in 20-22.05 kHz relative to
the target's power there ("rel"). Frames of 4,096 samples (93 ms), hop 1,024; the first and last 0.2 s excluded.

Methods: *pass* (a Nyquist filter, file as is); *corr* (pass with the ADC droop divided out); *Wiener-oracle* (the
per-bin linear gain computed from this signal's own long-term cross-spectrum with the target, an upper bound for
signal-adapted linear filtering); *model* (per frame, f0 refined from partials 1-7, which are alias-free; the true and
folded partial frequencies predicted; their amplitudes fitted by weighted least squares in 19.5-22.05 kHz; folded ones
subtracted, true ones droop-corrected); *model, f0 and B fitted* (the same with f0 and inharmonicity B first fitted
globally from the peaks of partials 1-9); *oracle* (the same with exact instantaneous frequencies); *tracked*
(find the lines in the band, track each one's instantaneous frequency by analytic signal, call a line folded
if its frequency track is anti-correlated (r < −0.5) with the fundamental's, subtract it along its own track; the first version called this blind, but it is given the nominal fundamental, and the droop correction is given the ADC's A).

**Results** (error in 20-22.05 kHz, dB relative to the target there):

| case | pass | corr | Wiener-oracle | model (f0) | model (f0, B) | tracked, FM-sign | oracle |
|---|---|---|---|---|---|---|---|
| steady harmonic | −12.8 | −10.3 | −124.6 | **−122.4** | −122.4 | −10.3 (no FM, no cue) | −122.4 |
| vibrato ±0.5 %, 5.5 Hz | −12.8 | −10.2 | −89.9 | −15.0 | −13.3 | **−62.4** (r = +1.00 true, −1.00 folded) | −119.8 |
| inharmonic, B = 10⁻⁴ | −17.9 | −16.6 | −100.7 | −17.9 | **−105.4** (B fitted to 1.00·10⁻⁴) | −16.6 (no cue) | −122.3 |
| steady + flat noise floor to 40 kHz | −12.8 | −10.3 | −60.6 | **−61.7** | −61.7 | −10.3 | −61.7 |

What the table shows:
1. **Line structure beats the linear ceiling.** Pass-through leaves the alias 12.8 dB below the true content, the
   number topic 01 found for a half-band ADC. A model that knows where the lines are removes it to the numerical
   floor. Even the *linear* per-bin oracle succeeds on steady lines (−125 dB), because a fine-resolution linear
   filter can notch the folded line; it needs the target to design it, which is what the model supplies.
2. **Droop correction alone makes things worse** (−10.3 against −12.8 dB): dividing by A boosts the alias too. This
   matches topic 01's table (corrected −11.8 against pass −13.0).
3. **Each model fails exactly when its assumption breaks.** A stationary harmonic model per 93 ms frame cannot follow
   vibrato (−15 dB); a strictly harmonic model misses inharmonic partials (−17.9 dB, no gain) until B is fitted.
   Robustness needs a combination: a fitted partial-frequency law for steady tones, and line tracking for modulated
   ones.
4. **The mirrored-FM cue works in this case.** When the fundamental rises, a folded partial's frequency *falls* (it sits at
   fs − n·f0). With vibrato the correlation of each line's track with the fundamental's is ±1.00, so the
   classification is unambiguous, and the subtraction reaches −62 dB, limited by the 4 ms smoothing of the
   instantaneous-frequency estimate. Without modulation the cue is absent (r ≈ 0), and the frequency-law model must
   do the work.
5. **Noise-like content is untouched.** With a flat noise floor added, every method stops at the folded noise
   (−61.7 dB): there is no line to model, and the per-cell bound of the Gaussian case applies to that part.

**Limits of the experiment.** One synthetic tone, partials far louder at 20-22 kHz than most acoustic instruments
produce, one ADC model, 24-bit source, no reverberation, no polyphony, no transients. §3b removes some of these. It shows that the information is there and how each cue
behaves, not that a product would work on a real mix.

### 3b. How robust is it? ((e))

`scripts/alias_robustness.py`, output `scripts/out/alias_robustness.out`. Changes: the ADC is an FIR decimator run on the 88.2 kHz waveform, so a partial that moves along the transition band also changes
level; the tracker gets no nominal pitch (it compares each line with every strong line below 5 kHz); the material is harder. *Track* is the published tracker (constant amplitude per 93 ms frame);
*track+AM* adds a quadratic amplitude law per frame. Error in 20-22.05 kHz relative to the target:

| case | pass | track | track+AM | what happened |
|---|---|---|---|---|
| vibrato ±0.5 %, one note | −12.4 | −35.5 | **−71.7** | both lines classified right (r = ±1.00) |
| + noise in band, 20 dB below the folded line | −12.4 | −31.2 | −33.3 | floor set by the noise |
| + noise in band, equal to the folded line | −9.6 | −9.6 | −9.6 | correlation −0.18: left alone |
| treble partials 60 dB weaker, 24-bit file | −12.4 | −35.4 | −62.3 | works |
| treble partials 60 dB weaker, 16-bit file | −10.0 | −10.0 | −10.0 | correlation −0.37: left alone (the folded line, about −104 dBFS, is near the dither) |
| vibrato ±0.1 % (3.5 cents peak to peak) | −12.8 | −49.4 | −92.0 | even a small vibrato is enough when there is no noise |
| vibrato + inharmonicity B = 10⁻⁴ | −17.2 | −38.2 | −70.9 | the cue does not need harmonicity |
| glide of 3 % | −12.6 | −12.6 | −12.6 | the folded line is smeared; no peak found |
| two notes, 1,860 + 1,391 Hz, both with vibrato | −11.8 | −16.0 | −16.1 | one folded line found, a second left (r = −0.47) |
| two notes, 1,860 + 1,930 Hz | −15.4 | −15.4 | −15.4 | lines mix inside the ±250-500 Hz analysis bands: nothing done |
| vibrato note + steady note | −11.9 | −17.5 | −17.5 | the steady note gives no cue |
| 220 Hz note, vibrato (lines 220 Hz apart) | −13.6 | −13.6 | −13.6 | no line isolated |

Reading it:
1. The first version's −62 dB came from a simulation without the ADC's level change. With it, the same tracker gives −35.5 dB; the amplitude law recovers the rest.
2. **It fails safe**: in every failed case the error equals pass-through, because an unclassified line is left alone. No case got worse. That is worth keeping in any version.
3. It fails where music mostly lives: several notes, low notes with dense partials, weak treble in a 16-bit file. The dense cases are limits of this simple one-line-at-a-time tracker;
   a joint estimator (Vold-Kalman type order tracking separates close and crossing orders below Nyquist [vold-kalman], snippets) could do better and was not tried.
4. Not tested: reverberation, real instruments, percussion, a wrongly identified ADC. (The script's last case shifts the assumed ADC edge by 200 Hz and changes nothing, but only because the one true
   partial here lies where A is still 1; it is not evidence.)

**Prior art**:
- *The mirrored motion is textbook knowledge*: Välimäki and Huovilainen write that in vibrato or glissando "the frequency of some aliased components are changing in the opposite direction"
  [valimaki-huovilainen2007] (snippet); the same statement is in computer-music textbooks, on bat-call analysis pages, and in vibration engineering, where aliased orders run backwards on a run-up plot [sonobat-aliasing; prosig-orders] (snippets).
- *Removing aliases by their non-harmonicity* is done for nonlinear audio effects, where the excitation is known (for example 2025 work that fine-tunes neural distortion models on data
  with the non-harmonic components removed).
- *Tracking a frequency through aliasing from the smoothness of its path* is established in Doppler radar and ultrasound: Giovannelli et al. do it in one step with a Markov model and Viterbi search, unsupervised
  [giovannelli-tracking] (read in part). That is the nearest relative of the tracker, for one component, not a mixture.
- *Separating aliases from true lines by a second recording at another sampling rate*: Fonte, US 5,815,101, 1998 [fonte-us5815101]. A finished file has only one rate.
- *Learned unfolding* of aliased speech from 2 kHz to 16 kHz [gao2022-unfolding]: judged by speech recognition, not by waveform error.
- **Not found**: classifying the folded lines of a single finished recording by the direction of their modulation and subtracting them. About a dozen searches are not proof of novelty; each ingredient is known.

## 4. Alias unfolding: content above Nyquist from the ADC's transition band (derived here, (e))

A folded line that has been identified is not only an error to remove. It is a *measurement* of the acoustic
partial at fs − f_alias, attenuated by the known A. Dividing its fitted complex amplitude by A(fs − f_alias) and
placing it at its true frequency reconstructs acoustic content *above* 22.05 kHz from a 44.1 kHz file: the
sampled-data "beyond Nyquist" idea, done correctly with the ADC in the model. The estimate's noise grows as 1/A, so
with a half-band ADC it is usable from 22.05 kHz up to where A·(partial level) meets the noise floor (A is −12 dB at
22.3 kHz and −58 dB at 23.1 kHz in this model): roughly the first kilohertz above Nyquist, and only for identified
lines. In the experiment the oracle fit gives the folded line's amplitude to the numerical floor, so the 22.32 kHz
partial would come back with its true amplitude and phase. **Result: correct mathematics; what it restores lies at
22-23 kHz, above most hearing.** It does show that for line spectra the file holds information about frequencies above
Nyquist, which shows exactly where "a 44.1 kHz file contains nothing above 22.05 kHz" stops being true.

## 5. Deconvolving the ADC's droop: when it helps and when it hurts

Topic 04 computed deconvolution of the recording's transition for *ringing* (its §4.5: 1-2.4 ms shorter system ring
for sharp-edged recordings, and fragile: an edge estimate 100 Hz too low gives a 299 ms ring). The MSE view adds:
- with a half-band ADC, dividing by A in 20-22.05 kHz amplifies the alias with the signal, and the error rises (−12.8
  → −10.3 dB in §3; topic 01: −13.0 → −11.8 dB). Linear deconvolution should therefore stop where the alias starts,
  about 20.5 kHz for a half-band decimator;
- with a sharp ADC (no alias below 22.05 kHz) the droop can be corrected up to where A meets the noise, the region
  where the Wiener gain in `scripts/out/sd_wiener.out` rises to +5.4 dB at 21 kHz.
**Result: known (consistent correction, Unser-Aldroubi; topic 01 Idea 3). Its value is a fraction of a dB of
response in 20-21.5 kHz, and only after the ADC has been identified.**

## 6. What it would take to make this real

1. **Prevalence** (decides everything): how often do real recordings have sustained partials at 20-24 kHz above
   the noise floor? Topic 04's Experiment A (a library spectrum at 10 Hz resolution) answers it offline; add a
   line detector to it (count of tonal peaks above −110 dBFS in 20-22.05 kHz per minute of music).
2. **A ground-truth test set**: 176.4/192 kHz recordings decimated to 44.1 kHz by a modelled half-band ADC and by a
   sharp SRC, so the true 0-22.05 kHz and 22.05-24.1 kHz content is known (method in `evaluation-methodology.md`).
3. **A combined separator**: joint tracking of several lines with amplitude laws (mirrored-FM cue; one line at a time fails, §3b) + fitted partial-frequency laws (harmonic, stiff
   string) + a "leave it" default for everything unexplained. Run it off-line on the test set and report the error
   in 20-22.05 kHz against pass-through, with the 0-20 kHz difference (must be nil).
4. **Cost**: per track, a few seconds of CPU off-line (frame-wise least squares on a handful of lines). Nothing in
   the real-time path.

## 7. Results

| idea | prior art | result |
|---|---|---|
| linear MMSE (Wiener) transition, adaptive or not | Wiener 1949; topic 01 | **gains at most 10·log10(1 + α) dB per cell** on stationary content (conditions in the sampled-data doc §6) |
| harmonic / sinusoidal separation of folded partials | non-harmonic alias suppression in nonlinear-effect processing (known excitation) | **works for steady, clean, isolated notes** (−105 to −122 dB computed), **not tested by ear**; a research subject until Experiment A |
| mirrored-FM classification of folded lines | the opposite motion is textbook knowledge; tracking through aliasing is known in Doppler; the use as a classifier on one recording was not found | **possibly a new use**; −36 to −92 dB on one clean modulated note, 4-6 dB on two notes, nothing on dense or noisy material |
| alias unfolding above Nyquist | sub-Nyquist frequency estimation is known in spectral analysis; not found for audio playback | **correct**; the content lies at 22-23 kHz, above most hearing |
| ADC droop deconvolution | Unser-Aldroubi; topic 04 | **known**; stop below the alias band |
| AR/SBR/learned bandwidth extension | standard | **wrong tool** for lossless files (invents content) |
| consistent dequantisation / declipping | Záviška et al.; PHADQ | **known; niche repair** (undithered or clipped masters only) |
