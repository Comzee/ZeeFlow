# Convolution for correction: room correction, headphone EQ, engines, and which rate to convolve at

**Summary.** Exact inversion of a room response is impossible (non-minimum phase, position-dependent, noise-filled notches)
and was audibly wrong when it was tried (Neely and Allen's "bell chime"; Fielder's narrow resonances before and after the sound, §1c); every working tool since then limits
the correction in frequency, in time and in space: regularised inversion (Kirkeby), frequency-dependent windowing,
correction of only the minimum-phase part plus a little excess phase, multipoint averaging, and peak/dip limits. All
of them produce long FIRs whose gain at some frequencies exceeds 0 dB, so the correction filter is itself a headroom
item: its L1 norm bounds the output, its magnitude peak usually suffices. Headphone EQ is the same problem without the
room, with a well-researched target (Harman). In the one published blind test of commercial products (Olive 2009), three of five beat no correction, one
made no difference and one was much worse; the good ones had smooth, extended bass, not a flat curve. Convolve at the source rate where the filter was designed, then upsample;
convolution at 705.6k costs ~20× and needs an IR made for that rate.

## Contents
1. Why room correction is hard: the problems found since 1979; does it help listeners (§1a); what to correct and what to leave (§1b); full inversion measured, and how far it holds (§1c)
2. The methods: minimum-phase, regularised (Kirkeby), mixed-phase, multipoint, frequency-dependent windowing
3. The tools: DRC-FIR in detail, Acourate, Dirac, Trinnov, Audiolense, REW
4. Headphone correction (pointer)
5. Headroom of a correction filter (the L1, L2, max and peak normalisations)
6. Convolution at the source rate or at the output rate
7. Engines: HQPlayer, Roon, CamillaDSP, BruteFIR, JRiver, Equalizer APO
8. What it means for our chain; open questions

---

## 1. Why exact room inversion fails (a, b)

Neely and Allen (JASA 1979) inverted the minimum-phase part of a measured room response: "The room effect had been
removed, but a tone, much like a bell chime, sounded in the background" [cecchi-2018 §2, quoting them]. The review by
Cecchi, Carini and Spors lists the problems found since, in order [cecchi-2018 §2]:

1. a room response is non-minimum phase, so its exact inverse is unstable or acausal with one source;
2. exact inversion needs very long filters;
3. the inverse amplifies every measurement error;
4. the response depends strongly on loudspeaker and microphone position; exact equalisation holds in a zone that is a
   fraction of a wavelength, smaller than the distance between the ears above a few kHz;
5. notches, filled with noise, are boosted into audible tone-like noise (the bell chime);
6. above the Schroeder frequency the response is very irregular and position-dependent, yet "these large variations …
   have little influence on the subjective impression of the listener"; the ear follows the onset (direct sound and
   early part) more than the steady-state response.

### 1a. Does it help? The blind evidence (b)

Olive and others (AES 127th, 2009; slides and the author's own account) compared three commercial products and two versions of a Harman prototype with no correction, double-blind: eight trained
listeners, three programmes three times each, one good loudspeaker and subwoofer in mono, loudness matched within 0.1 dB [olive-2009]. Mean preference: 6.95, 6.63, 5.97, **3.66 (no
correction)**, 3.52, 1.03. So the best corrections nearly doubled the score, one did nothing and one was far worse than leaving the room alone. The ranking followed spectral balance: the
preferred systems measured smooth and extended in the bass, and "flat in-room response is not the preferred target". The products are coded, two of the five were the
authors' own, and mixed against minimum phase was not the question.

Two more points from the same literature: Toole notes that for home-theatre room-curve targets "no double-blind listening tests appear to have been done" [toole-2015], and Norcross's formal tests of inverse filtering (10 subjects; read in his
2009 thesis, in part, the 2004 JAES paper being paywalled) found that strong regularisation (10⁻²) helped greatly on axis but hurt off axis, and that complex smoothing helped. Ordinary (zero-phase) regularisation
adds an audible pre-response; his minimum-phase version removes it, by informal listening only [norcross-2009] (b).

### 1b. What to correct, and what to leave alone (a, b)

- **Below the transition frequency (about 200-300 Hz in a home) measure and correct in the room.** Single modes dominate, they are nearly minimum phase one by one, and cutting a
  modal peak shortens its decay as well as its level. "Remedial measures will almost certainly be necessary" there [toole-2015].
- **Above it, a room curve mixes direct sound with reflections that ears separate and a microphone does not.** The peaks and dips of interference are "non-minimum-phase phenomena that are not
  correctable by minimum-phase equalization"; loudspeaker resonances can be corrected, but only from anechoic data [toole-2015]. The target is a flat direct sound, whose room curve
  then slopes down by itself; forcing the room curve flat makes the direct sound bright.
- **Cut, do not fill.** A deep notch moves with the listener and swallows power. Boost costs headroom one for one.
- **Low-order alternatives to a long FIR:** modal equalisation (Mäkivirta and others, JAES 2003, abstract) replaces a mode's pole by a faster-decaying one; Bank's fixed-pole parallel second-order sections reach
  a chosen fractional-octave resolution directly: order 32 for 1/3 octave and 122 for 1/12 octave over 20 Hz-20 kHz, with the accuracy of a Kautz filter [bank-2021, ch. 5-7]. At 705.6k
  the 1/12-octave one costs about 0.17 billion multiplications a second per channel, and its poles need §3 of the EQ doc.

### 1c. Full inversion, and how far from the microphone it holds (b, a)

Fielder (Dolby, JAES 2003) inverted one good loudspeaker in one dry listening room (reverberation time 230 ms) at one microphone, with 10.9 s filters in 64-bit arithmetic, and measured three
cinemas for comparison [fielder-2003]. He judged audibility by published masking data (a sound more than 15 ms before the direct sound counts as audible, one after it is masked less by 35 dB per
decade of time from 4 ms) and reports what he heard only in passing: this is not a listening test.
His 15 ms is generous (strong masking before a sound lasts about 2 ms, topic 05 `temporal-resolution-and-masking.md`), so pre-ringing is, if anything, worse than he says.

- **It fails even at the microphone.** Weak regularisation gives resonances so long that cutting the filter at 10.9 s leaves echoes 35 dB down, 5 s before and after the sound. Strong regularisation
  (−20 dB) shortens them, but leaves energy at −42 to −55 dB outside the masked interval, before the sound as well as after, heard on speech "as cymbal-like sounds". Regularisation itself turns a
  minimum-phase inverse into one that rings before the pulse.
- **A flat curve does not show it.** In the strong case the one-third-octave response was flat within 0.5 dB, better than the audibility limit for response peaks. Judge a correction by its impulse response too.
- **The notches are the cause.** One at 3.53 kHz had a Q of about 70,000. Six measurements within six minutes disagreed on the notches' depth, and in places on whether they were minimum phase, so no filter can match them. The cinemas were worse.
- **Minimum-phase inversion at full resolution is not the cure**: it leaves the all-pass part, which with such notches rings longer than the room did (a prediction, not tried). It is safe when the response is smoothed first:
  the one-third-octave minimum-phase filter for the same room was under 1 ms long, with ringing that starts at −40 dB and reaches −90 dB in 70 ms.

**Distance.** After the listener moves by x, the residual of an exactly cancelled reflection is 2·|sin(πf·x/c)| (his eq. 15, for a path that changes by x; real ones change by 0 to 2x). Recomputed
(`scripts/exam_orfanidis_fielder.py`); the 1.3 cm row agrees with his printed values:

| moved by | 50 Hz | 100 Hz | 200 Hz | 500 Hz | 1 kHz | residual below −10 dB up to |
|---|---|---|---|---|---|---|
| 1.3 cm (a small head movement) | −38 dB | −32 | −26 | −18 | −12 | 1.3 kHz |
| 10 cm | −21 | −15 | −9 | −1 | none left | 170 Hz |
| 26 cm (ear to ear, or shifting in the seat) | −12 | −6 | −1 | none left | none left | 67 Hz |
| 50 cm (the next seat) | −7 | −1 | none left | none left | none left | 35 Hz |

His measurement 1.3 cm away agrees: the response broke into narrow peaks and notches above about 1 kHz, and energy outside the masked interval rose to 20-25 dB under the direct sound. So a correction
of the waveform (reflections, excess phase) belongs in the bass and to one seat. What carries over to other seats is the smoothed level and the cut of a resonance (f). The paper does not test the
partial mixed-phase corrections of §2 and §3, whose short windows avoid what it describes; it neither supports nor refutes them, and says nothing of linear-phase equalisers.

## 2. Methods (a)

- **Minimum-phase inversion** of a smoothed response: causal, no pre-ringing, corrects magnitude and the minimum-phase
  part of phase only. Most automatic EQ (REW's parametric fits, AVR systems) is in this class.
- **Regularised inversion (Kirkeby, Nelson and others, 1996-1999):** H(k) = C*(k)·A(k)/(|C(k)|² + β·|B(k)|²), C the measured response, A the target, β the gain
  factor and B the *shape* factor, "a digital filter that amplifies the frequencies that we do not want to see boosted" [kirkeby-fastdeconv]. What it does, from the authors: it pushes the
  poles of the ideal inverse away from the unit circle and so shortens it; it needs long filters and a modelling delay (a cyclic shift of half the FFT), or the response wraps round;
  and the two factors are "most reliably determined by trial-and-error". The price is that the pushed-out poles ring on both sides, so narrow regularised peaks give pre-ringing [fielder-2003 §2, §4.2.4, measured; raczynski-kirkeby] (§1c).
- **Mixed-phase correction:** split C = C_min · C_ap by homomorphic (cepstral) deconvolution; invert C_min fully and
  the all-pass (excess-phase) part only within a short, frequency-dependent window. Inverting excess phase is a
  time-reversal of the windowed all-pass part, so whatever is corrected there moves energy before the main pulse:
  pre-echo. All mixed-phase tools spend effort limiting it: DRC's "pre-echo truncation" (§3.1), Acourate's "PRC
  preringing compensation", which removes the bell-shaped group-delay peaks that cause it [acourate-prc] (c), and Dirac's
  constrained design. Acourate's own advice: "Sometimes less is more … not to define a very high parameter for the
  excessphase window" [acourate-prc].
- **Multipoint (spatially robust) design:** minimise the mean-square error over a set of measured positions rather
  than one. Brännmark and Ahlén (IEEE TSP 2009), whose first author is Dirac's chief scientist, show that the
  unconstrained multipoint optimum still leaves "residual pre-ringings" and overfits to the measured points, and propose a
  constrained MSE design plus clustering of the room-transfer-function zeros: "a mixed phase compensator with a
  time-domain performance preferable to that of the original unconstrained design" [brannmark-ahlen-2009, abstract].
  Dirac Live's product sheet describes the same: "mixed-phase", measurements in 9 positions, a "proprietary filter
  structure with low computational requirements" [dirac-wp] (c).
- **Frequency-dependent windowing (FDW):** a window whose length is a fixed number of cycles (Acourate's example: 15
  cycles [acourate-intro]) or a sliding low-pass in time (DRC), so the correction acts on long times only at low
  frequencies, where the room dominates and the response is less position-dependent, and on the direct sound only at
  high frequencies. DRC compares its windows against the Gabor limit Δt·Δf ≥ 1/(4π) and notes that a window exponent
  below ~0.5 violates it [drc-fir §4.2].
- **Warped and Kautz filters** (frequency-warped IIR on a Bark-like axis) give the same perceptual resolution with far
  fewer coefficients; Cecchi reviews them [cecchi-2018 §4]; they matter for low-power devices, not for a PC engine.

## 3. Tools

### 3.1 DRC-FIR (Sbragion, GPL, v3.2.3, 2019) (c, the documented algorithm)

The steps, in order [drc-fir §4]: dip limiting (to keep the homomorphic deconvolution stable); split into minimum and
excess phase; FDW on each; dip limiting of the minimum-phase part; normalisation and convolution of the two; inversion,
by default the "pre-echo truncation fast deconvolution" (loosely after Kirkeby, truncating pre-echo of the excess-phase
part); optional "psychoacoustic target" from the spectral envelope of the corrected response; peak limiting ("to prevent
speaker and amplification overload"); ringing truncation by FDW (the "psychoacoustic jail"); optional minimum-phase
version. The documentation's rules for avoiding pre-echo [drc-fir §4.6.1]: reduce excess-phase correction (shorter
window); use FFTs long enough that circular artifacts do not wrap into pre-echo; use the minimum-phase versions of peak and
dip limiting; and the reasoning "ringing after the main spike … is usually masked both by our ear temporal masking and
by the reverberant nature of common listening rooms". Sample configurations exist for 44.1, 48, 88.2 and 96 kHz; for a
different playback rate the author prefers to resample the *measured impulse response* before design, "which leads to
exact filter lengths in the DRC final windowing stage" [drc-fir §4.5].

### 3.2 The commercial tools (c)

| tool | phase | what is published |
|---|---|---|
| Acourate (AudioVero) | mixed, user sets FDW cycles and an excess-phase window (start 1.5/3), optional PRC | macro steps, per-rate filter files (Cor1L44.dbl, Cor1L48.dbl …) [acourate-intro, acourate-prc] |
| Dirac Live | mixed, multipoint (9 positions) | product sheet [dirac-wp]; academic basis [brannmark-ahlen-2009]; and Johansson's own note [dirac-eqf]: correct only zeros outside the unit circle that stay put as the microphone moves (one at 100-150 Hz could be, one at 150-200 Hz could not); minimum phase is "earliest", not "shortest"; pre-ringing in the example 60 dB below the peak; the best structure is an FIR for the non-causal part plus an IIR |
| Trinnov Optimizer | "High-resolution FIR + IIR", time/phase and group-delay correction, 3D (4-capsule) microphone for speaker localisation, 64-bit float [trinnov-explained] | marketing only |
| Audiolense | magnitude-only correction in all versions; "True Time Domain" (mixed phase) in the XO version, which "fully synchronizes the first arrival for all frequencies" [audiolense-home] | product page only; no algorithm |
| REW | parametric (minimum-phase) EQ fitted to a target; exports filter text read by HQPlayer, CamillaDSP and Equalizer APO | its automatic fit limits individual and overall boost, reports the headroom a net boost needs, caps the Q of boost filters so their 60 dB decay stays under ~500 ms, and does not boost beyond the speaker's natural roll-offs [rew-eq] |

## 4. Headphone correction

Moved to [headphone-correction.md](headphone-correction.md): targets, measurement limits, how much to correct, AutoEq's method.

## 5. Headroom of a correction filter (a, c)

A correction FIR h with gain above 0 dB somewhere raises peaks. The bound of the theory doc applies directly: the output
is at most ‖h‖₁ times the input peak (theory doc §3), and DRC exposes four normalisations [drc-fir §4.6.2]:

| normalisation | meaning | guarantee |
|---|---|---|
| S (sum, L1) | ‖h‖₁ = 1 | no overflow ever; "might lead to filters with a global gain substantially lower than 1" |
| E (L2) | ‖h‖₂ = 1 | white-noise power preserved |
| M (max, L∞) | max\|h[n]\| = 1 | none |
| P (peak of magnitude response) | max\|H(f)\| = 1 | "doesn't completely ensure that there would never be clipping … but for most common musical signals … a safe estimation" |

The same split as for upsampling filters: L1 (worst case, too pessimistic) against max|H| (the right figure for music
plus a small allowance). Phase matters too: a correction that changes phase (mixed or minimum) rotates the phases of a
peak-limited master and raises its peaks. How much depends on where in the band the phase turns (theory doc §6.3,
computed on 105 tracks): a minimum-phase low-pass at 20 kHz adds +0.3 dB in the median, a phase rotation at 80 Hz with no
magnitude change at all adds +2.3 to +2.6 dB in the median and up to +6.3 dB (two samples, 105 and 320 tracks). Room correction acts mostly in the bass, so it is the
second kind. So max|H| (the boost) is not enough on its own and no small fixed allowance is safe, unless the true-peak scan runs
through the actual correction filter (open question 8.1).

## 6. Source rate or output rate (a, f)

- **Design resolution:** frequency resolution ~fs/N. A 65,536-tap correction at 44.1k (1.49 s) has the same resolution
  as a 1,048,576-tap filter at 705.6k.
- **Cost:** FFT convolution costs ~c·log₂(2N) operations per sample per channel; at 16× the rate there are 16× the samples
  and log₂ grows from 17 to 21: ~20× the cost (derivation, e). Uniformly partitioned convolution (BruteFIR's choice
  [brutefir]) or non-uniform partitions keep latency low at the same order of cost.
- **IR availability:** measurement tools emit filters at 44.1-96k (DRC's configs to 96k, AutoEQ 44.1/48k, Acourate per
  rate). An IR used at another rate must be resampled (Roon does so automatically if no file matches, and advises a file
  per rate "to improve … CPU performance and sonic performance" [roon-kb-convolution]), or "HF-expanded" (HQPlayer:
  extend a lower-rate IR's response; it recommends "extended frequency response convolution filters with 352.8 kHz
  sampling rate", dsp-09 §9).
- **Spectral content:** a correction designed at 44.1k has no defined response above 22.05k. Convolving after the
  upsampler means the IR's response between 22.05k and 352.8k must be specified (flat, or rolled off); the upsampler's
  stopband already guarantees there is no music there, so a flat extension is harmless.
- **Recommendation (f):** convolve at the source rate (or at the source family's 1× rate, 44.1/48k, after a first
  rational step, for hi-res), with an IR designed for that rate; run IIR EQ and delay at the output rate where they are
  cheap and exact (`iir-eq-design-and-numerics.md` §4). Delays for multichannel alignment at the output rate give
  1.4 µs (0.5 mm) steps without fractional-delay filters; HQPlayer does "multichannel delay processing … in target
  sampling rate" (dsp-09 §9) (c). The upsampler then sees the corrected signal, and the true-peak scan should include the
  correction (§5).

## 7. Engines (c)

| engine | convolution | precision | per-rate IR | notes |
|---|---|---|---|---|
| HQPlayer | overlap-add (recommended) or overlap-save; mono WAV IRs per pipeline in the matrix; GPU offload of convolution | not published | "Expand HF" from lower-rate IRs; 352.8k IRs recommended | matrix with negative gains (M/S), REW/AutoEQ text, Bauer crossfeed, IIR→FIR with pre-ringing limit (6.3.0) (dsp-09 §9-10) |
| Roon | FFT overlap-add, ".wav, .flac, .aiff, .dbl (float64)…" | 64-bit float "throughout" | closest file by rate and channel layout, else the IR is resampled | convolver-style `.cfg` support [roon-kb-convolution]; crossfeed is libbs2b ("Bauer Stereo to Binaural") with its three presets [roon-kb-crossfeed] |
| CamillaDSP | FFT convolution, `$samplerate$` in the IR path picks a file per rate | f64 (f32 option) | yes, by file name | also biquads (DF2T f64), mixer, delay, "Limiter" (hard/soft clip), dither [camilladsp-readme] |
| BruteFIR | uniform partitioned FFT convolution (FFTW) | 32 or 64-bit float ("64 bit float will gain you some extra confidence") | per config | "Re-dithering of outputs (HP TPDF)", cross-fade on coefficient changes, crossovers, crosstalk cancellation [brutefir] |
| JRiver | convolution with `.cfg` support (secondary) | 64-bit engine | — | Clip Protection turns all channels down on an over; internal volume is the advised headroom [jriver-volume] |
| Equalizer APO | system-wide on Windows: `Convolution:` with any libsndfile format, plus REW-format biquads and a graphic EQ | not stated | **no**: "The sample rate of the file must match the sample rate of the device, otherwise the convolver can not be created" | headroom is manual (`Preamp: -6 dB`); config can branch on the sample rate, delays in ms or samples [equalizerapo-config] |

## 8. What it means for us, and open questions (f)

For us: a convolution slot at the source rate (per-rate IR files by name, like CamillaDSP and Roon), a biquad/delay
slot at the output rate in double, a matrix with negative gains for M/S and crossfeed, and per-filter headroom
from max|H| (shown to the user) plus the true-peak scan through the whole chain. HQPlayer already has all of this
except the per-track true-peak-aware gain.

Open:
1. **True peak through the chain:** scanning each track through the user's actual correction and upsampling filters
   gives exact per-track headroom; at ~68× real time per filter (`intersample-peaks-measured.md`), a re-scan on every
   filter change is feasible for a library of ~1,000 albums in a few hours.
2. How much a mixed-phase room correction raises the peaks of limited masters (the minimum-phase figure of +1-2 dB
   is a lower guess and the +2.3 dB of an 80 Hz all-pass a better one, theory doc §6.3; computable with a published IR and
   the same excerpts).
3. Whether "HF expansion" (HQPlayer) differs audibly or measurably from a flat extension of the IR above 20 kHz;
   computable once the algorithm is known.
