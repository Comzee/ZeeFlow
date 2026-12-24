# Learned reconstruction: neural super-resolution, bandwidth extension, restoration, learned filters and modulators

**Summary.**
1. Neural audio super-resolution (SR) and bandwidth extension (BWE) invent plausible high frequencies from a learned
   prior. The literature's own framing is that the task is "inherently ill-posed" and that sample-level fidelity
   is *not* the goal; evaluation is by spectral distance (LSD) and opinion scores [yang2026-survey §2, §4].
2. Almost all of it targets 44.1 or 48 kHz output from 4-32 kHz inputs. Only one paper found goes above 48 kHz (AudioLBM, a
   2025 cascade claiming "any-to-192 kHz"), and it targets post-production, not fidelity [li2025-audiolbm].
3. For a 44.1 kHz lossless file the method has nothing to restore below 20 kHz (a long filter is already exact
   there; topics 02, 05). What it would add is invented content above 22.05 kHz, which embedding classifiers separate
   from real wideband audio with near-perfect accuracy even when the scores are state of the art [silaev2026].
   **Result: nothing gained below 20 kHz, invented content above 22.05 kHz.**
4. It has a narrow legitimate use: lossy or band-limited sources (MP3/AAC at 64-128 kbps, old 32 kHz broadcasts,
   telephone-band archives). Apollo restores MP3 music at 44.1 kHz, and is causal and streaming [li2024-apollo].
   This is the job the Sanyo YY chip did with a linear model (`sampled-data-hinf-and-wiener.md` §5). If ever
   offered, it should be an explicit "restore lossy source" option, kept out of the reconstruction filter.
5. Learned *design* (DDSP, differentiable filters) and learned *modulators* add nothing measurable where the
   optimisation is already convex or solved (FIR design, NTF design; topics 02, 06, 07).
6. **Speed is no longer an argument against these models.** Diffusion SR was slower than real time in 2023, but single-step and vocoder-type
   models of 2025-2026 claim 14 to 190 times real time or more, one of them on a CPU (§6). The case against them for lossless files is points 1-3 only.

## Contents
1. The problem these models solve, stated precisely
2. The line of models, 2017-2026
3. What they get right, and what disqualifies them for this chain
4. Restoration that is honest: consistency constraints, dequantisation, declipping
5. Learned filter design and learned modulators
6. Real-time feasibility at 705.6/768 kHz
7. Results and the one experiment worth running

---

## 1. The problem, stated precisely

Every model in this class learns a map f from a band-limited or low-rate signal x to a wideband signal y, trained on
pairs where x is made from y by a low-pass filter and/or decimation [yang2026-survey §2.1, eq. 1]. The survey
distinguishes BWE (restore bandwidth at the same rate), audio SR (raise the rate and restore content above the old
Nyquist) and speech SR, and calls all three "ill-posed inverse problems" (a). Two consequences follow:
- **The information is not in the input.** Above the input's Nyquist frequency the output is drawn from the prior.
  Discriminative (regression) models give the conditional mean, which is spectrally over-smoothed. Generative models
  (GAN, diffusion, flow, bridge) give a sample from the conditional distribution, which is sharper but different on
  each run unless the seed is fixed [yang2026-survey §8.1].
- **Sample-level error is not their metric.** The survey notes that SNR and SI-SDR "can underrate perceptually
  high-quality" outputs, because generated high frequencies "may not align sample-by-sample with the reference".
  LSD and MOS are the most co-reported metrics, MUSHRA and ViSQOL increasingly so for music [yang2026-survey §4.2] (a).
  An upsampler whose job is to evaluate the file's band-limited function (topic 01) has the opposite requirement.

## 2. The line of models (2017-2026)

All are (c)-class claims by their authors, unless marked; "read" levels are in `sources.md`.

| year | model | idea | rates | notes |
|---|---|---|---|---|
| 2017 | Kuleshov et al., audio SR [kuleshov2017] | U-Net-like CNN, waveform in/out, trained on pairs | 2x, 4x, 6x on speech and piano (16 kHz targets) | the field's starting point; "similar to image super-resolution" |
| 2019 | TFiLM [birnbaum2019] | recurrent feature-wise modulation to widen the receptive field | same benchmarks | an architecture component |
| 2021 | NU-Wave [lee2021-nuwave] | first diffusion model for SR | 16/24 → 48 kHz speech | 3.0 M parameters; ABX accuracy reported |
| 2022 | NU-Wave 2 [han2022-nuwave2] | one model for any input rate; STFT convolutions for harmonics | any → 48 kHz | |
| 2022 | NVSR [liu2022-nvsr] | mel-spectrogram BWE plus a neural vocoder | any → 44.1 kHz speech | vocoder-based |
| 2022 | AERO [mandel2022-aero] | complex-spectrogram encoder-decoder | 11.025 → 44.1 kHz music (MusDB) | author lists real-time streaming as future work |
| 2022 | CQT-Diff [moliner2022] | diffusion prior in the constant-Q domain, used as a problem-agnostic solver | BWE, inpainting, declipping | the inverse-problem route: one prior, many tasks |
| 2023 | AudioSR [liu2023-audiosr] | latent diffusion on mel-spectrograms, then a 48 kHz vocoder | 2-16 kHz bandwidth → 24 kHz bandwidth at 48 kHz | **replaces the output's low band by the input's** (a consistency step) |
| 2024 | Apollo [li2024-apollo] | band-sequence modelling for lossy music restoration | MP3 24-128 kbps → 44.1 kHz | causal; streaming; RTF reported on CPU and GPU |
| 2025 | FlashSR [im2025-flashsr] | single-step distilled diffusion | 4-32 kHz → 48 kHz | about 22 times faster than AudioSR (0.36 s for 5.12 s of audio on an A6000); its vocoder takes the low-rate waveform as input so that **no low-band replacement step is needed** |
| 2025 | AudioLBM [li2025-audiolbm] | latent bridge models, cascaded | any → 48 kHz, and a first "any-to-192 kHz" | motivation: 96/192 kHz for "mastering, post-production, spatial audio" |
| 2024 | AEROMamba [abreu2024-aeromamba] | AERO with state-space layers | 11.025 → 44.1 kHz music (MUSDB) | 2-4x less training memory than AERO |
| 2025 | A2SB [kong2025-a2sb] | Schrödinger bridge, end to end, no vocoder | BWE and inpainting of 44.1 kHz music | hour-long inputs |
| 2025 | FLowHigh [yun2025-flowhigh] | single-step flow matching | → 48 kHz speech | |
| 2025 | UniverSR [choi2025-universr] | flow matching on complex spectra, inverse STFT, no vocoder | → 48 kHz | names the vocoder as the bottleneck of two-stage systems |
| 2025 | SAGA-SR [im2025-sagasr] | text and roll-off conditioning | 4-32 → 44.1 kHz | |
| 2026 | FastWave [kuznetsov2026-fastwave]; FiPA-SR [abreu2026-fipasr] | small diffusion model; GAN with bandwidth conditioning | any → 48 kHz; 8/20/32 → 44.1 kHz class | FiPA-SR: over 60 times faster than AudioSR |
| 2026 | Vocos-BWE [sharma2026-vocos] | neural vocoder backbone plus a Linkwitz-Riley type crossover that keeps the original low band | 8-48 → 48 kHz | real-time factor 0.0053 on an 8-core CPU |
| 2026 | Koops et al. [koops2026-geometry] | not a new model: adds one fixed vector in a codec's latent space | music BWE | competitive with large diffusion models: a warning about what the metrics reward |
| 2026 | LatentFlowSR [liu2026-latentflowsr] | conditional flow matching in a latent space | 8-24 kHz → 44.1 kHz | |
| 2026 | Silaev et al. [silaev2026] | not a model: tests whether SR output is distinguishable from real wideband audio | 4→16 and 16→48 kHz, speech and music | linear classifiers on embeddings reach "near-perfect separation" even for state-of-the-art outputs |

The 2026 survey [yang2026-survey] is the current map (read in part: §2, §4, §8). The rows from AEROMamba to Koops, except LatentFlowSR,
rest on abstracts, apart from Koops and Vocos-BWE (read in part).

**Restoration and compressed music, 2022-2026** (abstracts, (c)): BEHM-GAN for historical recordings [moliner2022-behmgan]; the diffusion-restoration overview
by Lemercier et al. [lemercier2024-overview]; SonicMaster, text-controlled restoration and mastering [melechovsky2025-sonicmaster]; LOUDAR, restoration with an unknown degradation
[svento2026-loudar]; an end-to-end benchmark for orchestral historical music [cho2026-hmr]; MPASCNet, which models phase explicitly and claims to improve on Apollo for MP3 [deng2026-mpascnet].
The direction is towards general "restore this recording" tools. Two results bear on fidelity: artefacts of time-domain CNNs were traced to *phase distortion* by a listening test
[zhang2023-phaserepair], and diffusion SR is stochastic enough that picking the best of several runs is itself a research topic [jin2025-inference-scaling].

## 3. What they get right; what disqualifies them here

**Right (f, on the evidence above):** for sources that really are band-limited far below 20 kHz (telephone speech,
low-bit-rate codecs, archive transfers), a learned prior regenerates highs that listeners prefer. The Sanyo
YY chip and HE-AAC's spectral band replication did the same with hand-made models. Apollo's lossy-music task
is the closest to a music player's needs.

**Disqualifying for this chain** (f, each grounded in the cited evidence):
1. *Nothing to do below 20 kHz.* A 44.1 kHz lossless file is already complete there. Every flat filter gives the
   same output to −105 dB and better (topic 05 thing 7, topic 02 thing 6), so a network can only add error.
2. *What it adds above 22.05 kHz is invented, and detectably so.* Classifiers separate real from generated wideband
   audio almost perfectly [silaev2026]. For a fidelity player this is a defect by definition. Whether it is audible is
   a separate question; topic 05 found that content above 20 kHz reaches hearing only through intermodulation in the
   playback chain, so the best case is "inaudible and invented".
3. *Non-determinism.* Generative models give a different output per seed ("high-variance and quality-limited outputs" [jin2025-inference-scaling]); a bit-exact, reproducible chain (the engineering notes
   Part D) would have to fix seeds and freeze the network and its arithmetic. This is a nuisance, not a disqualification: single-step and GAN models can be deterministic.
4. *Phase.* Mel-spectrogram models discard phase and re-synthesise it with a vocoder (AudioSR, NVSR; FlashSR's vocoder is also given the
   low-rate waveform). Vocoder-free models (A2SB, UniverSR) avoid this. The survey lists phase modelling as an open challenge [yang2026-survey §8.2].
5. *Rates.* Nearly the whole literature stops at 48 kHz. The one exception reaches 192 kHz by cascading
   [li2025-audiolbm]; none reaches 705.6 kHz, and none has a reason to.

**A consistency constraint helps but does not change the result.** AudioSR overwrites the output's low
band with the input's, and Vocos-BWE merges it through a crossover. (The first version said FlashSR does the same; its paper says the opposite: its vocoder removes the need for that step.) That is a crude form of the consistency used in model-based restoration (§4) and guarantees
that the band below the input's cutoff is untouched. For a 44.1 kHz input it would leave 0-20 kHz exactly as a long
filter does and change only what lies above, which is invented.

## 4. Restoration that is honest: consistent estimators

A restoration step can be honest when the damage is known and the estimate is constrained to agree with the
observed samples: Unser's consistency, in a set-valued form.
- **Dequantisation** finds a signal whose samples each fall in the same quantisation interval as the observed ones,
  with a sparsity or phase-continuity prior inside that set. Both papers read here frame it for low word lengths:
  Záviška et al. note that at "at least 16 bits per sample ... the effect of quantization is imperceptible" and
  evaluate on coarse quantisation; PHADQ (2025) adds a phase-aware regulariser and reports SDR and PEMO-Q
  [zaviska2020-dequant; kovanda2025-phadq] (a/c). For this chain: CD audio is normally TPDF-dithered, so the
  interval constraint carries almost no information about the dithered signal. Only *undithered* old masters fit the
  model (topic 01 Idea 7), and there the gain at full bandwidth is small (redundancy R ≈ 1.1). **Known; niche.**
- **Declipping** treats clipped samples as unknown but beyond the threshold, and fills them from a sparse, low-rank
  or learned prior. The 2020 survey compares the methods systematically [zaviska2020-declipping], and CQT-Diff does
  it with a diffusion prior [moliner2022]. For this chain: hard-clipped loudness-war masters exist, but restoring them
  changes the master. That makes it an optional restoration feature, outside reconstruction. **Known; a product
  decision, not a fidelity improvement.**
- **Model-based alias separation and unfolding**: our own computed study is in `model-based-reconstruction.md`.

## 5. Learned filter design and learned modulators

- **DDSP** makes oscillators, filters and reverbs differentiable so a network can drive them [engel2020-ddsp]. For
  interpolation-filter design the objective (minimax or least squares against a target response, with time-domain
  constraints) is already convex and solved to the limit of arithmetic (topic 02: minimax within 2-8 % of the best
  windows; 40-digit Remez to 254 dB). Gradient descent through a differentiable filter can only approach that
  optimum. **Known; no gain.**
- **Resampling inside neural effects** [carson2025]: the guitar-amp-model literature resamples a network's input and
  output to run it at another rate. That is the reverse direction (classical filters serving a network) and
  confirms that the classical SRC stays the right tool.
- **Learned delta-sigma / noise shaping**: searches found neural networks used to *choose*
  modulator coefficients (high-level synthesis of circuit ΣΔMs) and ΣΔ used to *quantise* neural networks, but no
  learned audio modulator that beats a designed NTF. Two neighbours exist: RCNet describes a ΔΣ incremental ADC and its filter as a recurrent network and trains both under circuit
  constraints, for DC conversion at about 13 bits [verdant2025-rcnet]; and spiking networks have been studied as noise shapers [mayr2014-snn]. Stability and NTF design for 1-bit loops are set by H∞ and the
  NTF corner (topic 07 things 3 and 6); for multi-bit PCM the shaper design is a convex SDP (topic 06 D1). A
  network adds no degree of freedom these lack; look-ahead (topic 07) is where search-based gains live.
  **No gain found; not found in print for audio.**

## 6. Real-time feasibility at 705.6/768 kHz

A network can run at the input rate (44.1 kHz) and emit its output at any rate, so 705.6 kHz is not itself the
obstacle. The obstacle is cost against benefit:
- Many-step diffusion is slow: AudioSR takes 8.19 s for 5.12 s of audio on an A6000 GPU, about 0.6x real time; FlashSR needs 0.36 s, about 14x real time [im2025-flashsr] (c).
- One-pass models are fast: Vocos-BWE claims a real-time factor of 0.0001 on an A100 and 0.0053 (about 190x real time) on an 8-core CPU at 48 kHz [sharma2026-vocos] (c, not reproduced).
- Streaming exists: Apollo is causal, with a published RTF for CPU and GPU [li2024-apollo]; Stream.FM does generative speech restoration with 48 ms total latency
  [welker2025-streamfm] (c).
- So the first version's statement that cost "rules out" networks was wrong; it holds only for a network that runs *per output sample* at 705.6 kHz, which nobody proposes.
- A sinc-class million-tap filter costs about 0.08-0.15 GFLOP/s per channel by FFT (topic 03 thing 8), far
  below these networks (FastWave, a small one, states about 50 GFLOPs [kuznetsov2026-fastwave]), and is exact.

## 7. Results, and the one experiment worth running

| method | result for faithful 44.1k → 705.6k playback | why |
|---|---|---|
| neural SR / BWE of lossless 44.1 kHz | **no fidelity gain** | nothing missing below 20 kHz; invented content above 22.05 kHz, detectably synthetic |
| neural restoration of lossy sources (Apollo class) | **known; optional feature** | real use for MP3/AAC sources; it belongs in a separate "restore" option |
| consistent dequantisation | **known; niche** | only undithered masters; small gain at full band |
| declipping | **known; product decision** | changes the master; useful for damaged files only |
| learned filter design (DDSP) | **known; no gain** | the convex optimum is already reached |
| learned ΔΣ / noise shapers | **no gain found (none found for audio)** | design is solved by H∞/SDP methods; search gains come from look-ahead |

The one experiment that would add knowledge, cheaply and offline: run an open SR model (for example AudioSR or A2SB; check that
the checkpoint and its licence are available) on 44.1 kHz excerpts *decimated from true 176.4/192 kHz masters*, and
measure (a) the error against the master's real 22-48 kHz content (LSD and error power per band), (b) the 0-20 kHz
difference (should be nil if the low band is replaced), (c) run-to-run variance across seeds. That turns "invented"
from an argument into a number. Cost: a GPU-hour, licences permitting; it touches no device. The evaluation recipe
is in `evaluation-methodology.md`.
