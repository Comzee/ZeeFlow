# Ideas, experiments and open questions from the recording side

**Summary.** Eight concrete ideas for our chain follow from this topic, ranked by value per effort: a library-scan
source classifier (payload checks, band-edge class, hi-res sanity), de-emphasis at the high rate, HDCD amplitude
decoding, an early-rolloff default for lossy and MQA sources, provenance-gated "undo the converter" profiles, a
better blind fingerprint than the spectral trend, MQA buried-noise stripping, and a data-driven choice of the top-band
filter that asks how much folded energy a file can hold instead of which converter made it, with a test at Nyquist that can prove a file clean. Each has a test that can be run
on files alone, without touching a device. Open questions are listed with what would settle them.

## Contents
1. Ideas, ranked
2. Experiments (file-only, runnable on any PC)
3. Open questions
4. Objections, and the answers

---

## 1. Ideas, ranked

| # | Idea | What it gains | Evidence | Cost |
|---|---|---|---|---|
| F1 | **Source classifier at library scan**: MQA magic, HDCD code, DTS/IEC 61937 sync; edge and cliff depth; hi-res sanity (energy above 22.05/24 kHz vs floor); noise-shape slope. Labels only, user-visible. | Never upsamples a bitstream; flags fake hi-res; picks a sane default filter per class | `spectral-forensics.md` §2, §6 (fakes: cliff at 20.2-23 kHz, nothing above, −127 to −134 dB); `legacy-and-lossy-sources.md` §5 | one Welch PSD per track; the payload scans are bit tests |
| F2 | **De-emphasis at the first high-rate stage** for flagged discs | exact (< 0.0001 dB, 0.06°) instead of 0.15-2.7 dB, 13-15° errors at 44.1k | `legacy-and-lossy-sources.md` §2.1 (computed) | one biquad per channel at 705.6 kHz |
| F3 | **HDCD amplitude decode** (peak extension, LLE) before volume | correct dynamics on HDCD discs; FFmpeg's `hdcd` is an open reference | `legacy-and-lossy-sources.md` §4 | port or link FFmpeg's filter; 6 dB headroom |
| F4 | **Early-rolloff default for lossy and MQA sources** (corner just above the detected codec edge, or ≈ 18-19 kHz) | removes codec junk with no loss of music; for undecoded MQA removes the band where folded and wanted content pass within 1.3 dB of each other (above 18 kHz, measured); matches HQPlayer's poly-sinc-mqa/mp3 practice | `legacy-and-lossy-sources.md` §1; `mqa.md` §6.1, §9; dsp-09 | a second filter in the menu |
| F5 | **Provenance-gated profiles**: "1980s Sony PCM-1610 phase correction" and "known ADC inverse" only with a named filter model | up to 116 → 0.05 µs top-octave dispersion if the model is right | `round-trips-and-matched-inversion.md` §3-4 (computed; wrong model makes it worse) | per-profile FIR; needs B8 data |
| F6 | **Better blind fingerprint** of a 44.1k file's ADC filter: alias detection by missing harmonic relations, inter-channel coherence of 20-22 kHz, transient-local spectra | would make matched apodizing (dsp-04 Experiment B) possible on direct-ADC files | `spectral-forensics.md` §5, §5.2 (the trend method misses 13-33 %) | research; Experiment X2 |
| F7 | **MQA buried-noise stripping** (re-quantise to 16 bits with a good shaper) | removes visible LSB noise on undecoded MQA | `mqa.md` §9 item 5 | small; value unmeasured (Experiment M1) |
| F8 | **Three-way top-band class per album** (empty / full with a notch at Nyquist = clean / full without one = possibly folded) driving a *suggested* reconstruction corner: empty → any filter, no trade; notch → nothing folded, a long Nyquist filter is right; no notch → offer the ~21 kHz apodizing corner | replaces the unanswerable "which converter?" by the answerable "is there anything up there to lose?"; needed because the best-known mastering SRCs fold like ADCs | `downsampling-and-mastering-src.md` §3.1; `spectral-forensics.md` §5.1-5.3 (no error in simulation; no notch in 136 occupied files of one library, so in practice the class "clean" may be nearly empty) | the PSD of F1 at 65,536 points |

Not recommended (class (f)): an MQA renderer emulation as default (`mqa.md` §9); decoding MQA (licensed, closed);
any automatic phase "correction" without provenance (`round-trips-and-matched-inversion.md` §4); an exact inverse of
a half-band ADC (it raises the alias, §3 there).

## 2. Experiments (file-only)

These need only files and a PC, no device; they follow the topic's `scripts/` pattern.

- **X1. Library census** (the decisive one): run F1's classifier over a sample of
  any large real library of 44.1k and hi-res files and report the share of tracks with an empty top
  band (SRC-made), an occupied one (ADC-direct or steep SRC), lossy cliffs, fake hi-res, MQA, HDCD, pre-emphasis
  flags. Pass: a table of shares with 95 % intervals. This settles how often the 20-22.05 kHz question matters at all.
  **First part done by topic 04** for the band edge of 44.1k files in one library: empty top band 20 %, occupied to
  21.9 kHz or more 77 %, lossy-looking 0 %, other 3 % of 164 tracks (`spectral-forensics.md` §6.1) [calc-census]. **Second part done
  here** (`spectral-forensics.md` §5.3, §6.2): MQA 2 of 1,225, HDCD 0 of 154, cliff in 22 of 235 high-rate files, notch at Nyquist in 0 of 136
  occupied files. Still to run: other libraries, a split by release year, and pre-emphasis from the audio itself.
- **X2. Blind ADC-filter fingerprint, second method**: on the two public recordings (and more from the Live Music
  Archive), make 44.1k versions with the four ADC models; test (a) inter-channel coherence in 21-22 kHz (aliases of
  uncorrelated ambience should be less coherent than true content of a centred source), (b) harmonic-partner test
  for strong tones in 20.5-22 kHz. Pass: a classifier separating half-band from "no filter" at > 90 % on held-out
  recordings. The trend method's failure (§5 of `spectral-forensics.md`) is the baseline.
- **M1. MQA stripping value**: with the 2L pairs of `mqa.md` §6.1, re-quantise the undecoded file to 16 bits with a good
  shaper and repeat `scripts/mqa_pair_measure.py`. The noise floor is known (16-bit TPDF level at 5 kHz, +25 dB at 20 kHz);
  the folded part cannot improve. Expected gain is small: do it only if F7 is wanted.
- **M2. Which filter makes MQA's undecoded layer? Done** (`mqa.md` §6.1): seven encodes show two filters, a leaky one (all five by the 2018 encoder) and an ordinary
  gentle one (2016 and 2017). It does not follow the render index. What is left: files from another label, and more from 2016-2017.
- **X3. Notch against loudness processing**: take a clean 44.1 kHz conversion, apply common limiters at falling gain reduction, and find how
  little processing fills the notch. Hard clipping by 6 dB does. Tells how to read "no notch".
- **D1. De-emphasis in the FIR**: verify F2 end to end with our own ×16 upsampler once built: a pre-emphasised
  sweep through upsampler + de-emphasis at 705.6 kHz versus the analog curve. Pass: < 0.01 dB, < 0.1° 20 Hz-20 kHz.

## 3. Open questions

| Question | What would settle it |
|---|---|
| How common are half-band-ADC-direct 44.1k masters in a real library (vs mastering-SRC-made)? | Not a census alone: 77 % of 164 tracks are occupied to 21.9 kHz [calc-census], but their spectra do not say whether an ADC or an SRC made them. X2, or credits |
| Does the 20-22.05 kHz alias of a half-band ADC (−7 dB relative at 21.5-22.05 kHz on real music) matter audibly after a long Nyquist filter? | dsp-05's audibility thresholds at 20+ kHz; most adults hear nothing there, so likely not, except through IMD in downstream analog |
| Does an HDCD decoder switch its interpolation filter? (The patent names three encoder types and the switching rule; the PMD-100 datasheet shows one response) | A PMD-100 measured on coded material, or the PMD-200's program |
| Do other libraries show the same shares (77 % occupied, 20 % empty top band in the one surveyed), and how do they change with release year? | X1 on more libraries, split by year |
| Which analog filters were in the PCM-1610/1630 and their era's replacement modules? | a service manual |
| Why does MQA's undecoded layer fold strongly in some encodes and not in others: encoder version or operator's setting? | More 2016-2017 encodes with public masters |
| What dispersive filter separates a 1× MQA encode from the CD-rate file of the same recording? | A 44.1 kHz master known to be the encoder's own input |
| What do the 2026 adaptive upsamplers (PGGB, HQPlayer, AuraEngine) detect per track? | dsp-09: unpublished; X1 + X2 would let us build our own |
| What lowpass does Apple's AAC encoder apply by bitrate? (FDK: read, 17 kHz cap, `legacy-and-lossy-sources.md` §1) | Apple publishes no table; measure encodes of a white-noise file at each bitrate |

## 4. Objections, and the answers

- "Two live rock recordings are not a library." Agreed; the 164-track survey of topic 04 is a first
  answer for the band edge at 44.1k and 235 high-rate files a first one for hi-res (one library). The fake-hi-res tells are robust
  (a 60 dB cliff is not subtle), while the fingerprint negative is stated as a single-family result.
- "The ADC models are Remez fits, not the chips' real filters." True (`adc-and-decimation-chains.md` §10); the
  datasheet corners and attenuations are matched, the ripple and exact transition shape are not. Alias figures can
  move by a few dB.
- "Seven MQA encodes from one label are not MQA." True: three encoder generations, three render indices, but one label and 352.8 kHz sources. They
  do show what a normal production encode of real music does, which test-tone uploads could not; the patent and the
  firmware coefficients, agreeing to 3·10⁻⁷ (`mqa.md` §5), cover the design family.
- "The mastering-SRC table is other people's uploads." True, one entry per version and setting; the libsoxr entry
  agrees with the measurement made here, and two independent Saracon versions agree with each other. Saracon's folding is also confirmed in print by
  Tape Op, quoting the maker. A second Pyramix measurement is wanted.
- "Is any of this audible?" Not shown here for anything above 20 kHz; dsp-05 holds the evidence. The case for F4 and
  F8 is that they cost nothing, not that they are heard.
