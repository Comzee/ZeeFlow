# Downsampling in mastering: decimation filter design, the tools, failure modes, and what a 44.1k release carries

**Summary.** Most hi-res-recorded music reaches 44.1 kHz through a mastering SRC, not an ADC decimator. Its
filter is a design choice: where to put the transition (20-22.05 kHz), how deep the stopband, linear or minimum
phase. Measured here on 96 → 44.1 kHz: SoX's default (`-h`) and `-v` are −3 dB near 20.9 kHz and alias below
−145 dB; `-v -s` keeps 21.5 kHz flat with a 4 ms pre-ring; FFmpeg's default swresample aliases 22.3 → 21.8 kHz at
only −12 dB and droops −1.3 dB at 20 kHz; SoX `-q` (cubic interpolation) aliases at −1 to −4 dB. The commercial
mastering converters fold too: in a public 2023-26 test, Weiss Saracon, iZotope RX at its defaults and Pro Tools are
−6 to −7 dB at 22.05 kHz (an ADC-like half-band edge), and Pyramix's default is flat to 22.05 kHz and −2.8 dB at 23 kHz
(§3.1). Failure modes: aliasing, droop, ringing, overs after SRC, and missing dither at the final word length.

## Contents
1. The anti-alias requirement for decimation, stated exactly
2. Design recipe for a mastering decimator (96/192/DXD → 44.1)
3. The tools: what they expose (Saracon, iZotope RX, SoX, FFmpeg, DAWs); 3.1 their band edges, measured by others
4. Measured: open converters at 96 → 44.1 kHz
5. Reading infinitewave-style sweeps (pointer)
6. Failure modes: aliasing, images, droop, ringing, clipping after SRC, dither
7. DSD → PCM decimation (pointer)
8. What this means for an upsampler

Pointers: SRC structures and the code of SoX/libsoxr, r8brain etc. → `../03-multirate-structures-and-src-code/`
(it measured the upsampling direction; this file measures the downsampling one); how to read src.infinitewave.ca →
`../03-multirate-structures-and-src-code/comparison.md` §4-5; dither and shaping at the final word length →
the engineering notes Part B and `../06-dither-noise-shaping/`; inter-sample peaks → the engineering notes Part C §9.4-9.6; DSD→PCM →
`../07-delta-sigma-dsd/`.

---

## 1. The anti-alias requirement for decimation

Decimating by a rational ratio L/M (96 → 44.1 kHz is 147/320) is: upsample by L, low-pass, keep every M-th sample.
The low-pass `H` must satisfy, at the output rate `fs`: (i) passband `|H(f)| ≈ 1` for `f ≤ f_p` (the band to keep);
(ii) for every input frequency `u` that would land in the kept band after folding, i.e. `|u − k fs| ≤ f_p` for some
k ≠ 0, `|H(u)| ≤ δ_s` [standard; (a)]. The minimum condition is therefore **not** `H = 0` above fs/2 but `H = 0` above
`fs − f_p`: content between fs/2 and `fs − f_p` may alias, but only into `(f_p, fs/2]`, the band nobody promised to
keep. This is exactly the half-band design of ADCs (`adc-and-decimation-chains.md` §2), and it is also what SoX's
`-a` ("allow aliasing") option does [sox-man]. A mastering engineer who wants **no** alias anywhere in the output
needs `H = 0` from fs/2 upward: a stopband edge at ≤ 22.05 kHz, so a transition inside 20-22.05 kHz.

Transition width and depth fix the length (dsp-01's law: taps ≈ 2·D·F/Δf with `D` from the depth;
`../01-sampling-theory/time-frequency-limits.md` §2-4). At an intermediate rate of 88.2-176.4 kHz a 1 kHz transition
at 150 dB needs a few hundred to ~1000 taps: cheap, so a mastering SRC has no excuse for a poor stopband.

## 2. Design recipe for a mastering decimator

For 96/192/352.8 → 44.1 kHz, choose (judgement (f), with the measured consequences in §4):
- **Passband edge** `f_p`: 20 kHz (keeps the audio band, leaves 20-22.05 kHz as transition) or 21-21.8 kHz
  ("steep" designs keep more of the top band at the cost of a longer ring).
- **Stopband edge** `f_s`: ≤ 22.05 kHz for no alias at all; or ≤ 44.1 − f_p (≈ 24.1 kHz) if aliasing into
  `(f_p, 22.05]` is acceptable.
- **Depth**: ≥ 120 dB (24-bit TPDF dither has a total power of −141.5 dB re a full-scale sine, so a 140-150 dB stopband
  puts every alias under it; the extra taps cost nothing here).
- **Phase**: linear (symmetric ring around transients at ≈ f_s) or minimum (all ring after, with dispersion in the
  top octave; dsp-04 `phase-and-minimum-phase.md`); intermediate is a compromise.
- **Implementation**: polyphase or FFT, double precision, followed by dither (TPDF or shaped) to the release word
  length, after any limiter.

## 3. The tools and what they expose

| Tool | Knobs (as documented) | What is published about the filter | Key |
|---|---|---|---|
| **Weiss Saracon** (mastering standard since the 2000s) | PCM↔PCM at 44.1-384 kHz, 16-32 bit fixed and 32/64 float; dithers TPDF, POW-R 1/2/3; DSD↔PCM with CRFB modulators | Manual: "All filters have at least a post-ringing ... Linear phase filter have also a pre-ringing"; 96 → 44.1 kHz THD+N −204.7 dB (vendor test, 1 kHz, dithered 32-bit); Weiss says 96→44.1 and 88.2→44.1 can reach the same quality "(images and aliasing artifacts well below the quantization noise floor)"; filter shape not published | [saracon-manual] |
| **iZotope RX Resample** (also in Ozone) | Filter steepness; cutoff shift ("to balance the width of a passband vs. amount of aliasing"); pre-ringing 0 = minimum phase, 1 = linear, intermediate between; post-limiter to keep true peak < 0 dBTP | Shows the aliasing curve in red in the UI; points to infinitewave for comparisons | [izotope-rx6] |
| **SoX / libsoxr** | quality -q/-l/-m/-g/-h/-e/-v/-u (bandwidth 80-95 %, rejection 100-200 dB; `high` is the default when processing); -b bandwidth in % of the output Nyquist "based on the 3dB point" (74-99.7); -s steep (= 99 %); -a allow aliasing above the pass band; -M/-I/-L phase; -p 0-100 | Open source: measured in §4, code read by dsp-03; the manual warns that bandwidth > 99 % causes "excessive transient echo" | [sox-man], dsp-03 |
| **FFmpeg swresample** | filter_size, cutoff, phase_shift, linear_interp; resampler=soxr with precision | Default leaves the transition straddling Nyquist (dsp-03 measured −6 dB at 22.05 kHz upsampling) | dsp-03, §4 |
| **Merging Pyramix (Hepta SRC)** | Lin. Phase (default) / Min. Phase / "Apodising"; quality (default Very High); gain; TPDF or POW-r 2/3 dither | Manual: "Apodizing offers the steepest response around the Nyquist point" with "an almost linear phase", i.e. a *steep* filter: the word does not mean Craven's early, gentle roll-off here (dsp-04) | [pyramix15-manual] |
| **FinalCD** (free, used by mastering engineers) | two curves: "a gentle one for material with very little ultrasonic content, and a sharp one"; 16/44.1 output | double precision; measured in §3.1 | [finalcd-page] |
| **Sequoia/Samplitude, Pro Tools, WaveLab, Logic, Audition** | "quality" levels, sometimes a pre/post-filter switch | measured in §3.1, except Sequoia/Samplitude (no entry found) | [ha-src] |

Practitioners' choices are rarely published per release; Saracon and iZotope are the two named most often in
mastering discussions (class (d); [gearspace-izotope] asks exactly "tweak cutoff or steepness?").

### 3.1 The band edges of the mastering tools, measured by others

Hydrogenaudio's *Sample Rate Conversion Comparison* (src.hydrogenaudio.org, successor in kind to infinitewave; 2023-26,
about 630 published entries, scripts open) runs each converter at 96 → 44.1 kHz [ha-src]. Files are uploaded by users,
so an entry shows one version at one setting, not all uses of the product (class (b), third party). The site drives each converter
with 320 impulses on a 14.112 MHz grid and plots the transition; "alias" below is its test of a 23 kHz tone, which lands on 21.1 kHz.

**How the numbers were read** [calc-digitise, `scripts/digitise_src_plots.py` + `.out`] (class (e)). The curves were traced by program and
calibrated on the plots' own grid lines. As a control, three converters that can be run here were read from the plots and also
measured directly with tones: FFmpeg's default agrees within 0.06 dB at eight frequencies, libsoxr HQ within 0.07 dB (0.24 dB at −75 dB), VHQ
within 0.09 dB. So a reading is good to about ±0.1 dB where the curve is gentle and ±0.3 dB where it is steep. (The first
version of this table was read by eye to ±1 dB; Logic's −9 dB at 21.5 kHz was wrong, it is −11.9.)

| Converter (version, setting) | 21.0 | 21.5 | 21.9 | **22.05** | 22.5 | 23.0 kHz | falls to | 23 kHz alias visible? |
|---|---|---|---|---|---|---|---|---|
| **Weiss Saracon** 01.61-27 and 1.61.35 (same curve) | −0.1 | −1.3 | −4.9 | **−7.2** | −18.6 | −41.5 | −96 dB at 23.64 kHz | yes |
| **iZotope RX** 12, default (32 / 1.00 / 1.00) | −0.1 | −1.2 | −4.1 | **−6.0** | −15.3 | −34.0 | −96 at 23.79 | yes |
| iZotope RX 11, CD preset | −3.5 | −11.6 | −23.4 | −29.4 | −54.4 | < −98 | −96 at 22.94 | yes (just) |
| iZotope RX 12, steepest (2000 / 1.001) | 0 | 0 | 0 | −0.1 | < −98 | | −60 at 22.09 | no |
| **Avid Pro Tools** 2025.10 Ultimate | 0 | −0.5 | −3.5 | **−6.0** | −20.4 | −62.5 | −96 at 23.35 | yes |
| **Merging Pyramix** 15.0.7, linear / very high (the defaults) | 0 | 0 | 0 | **0.0** | −0.6 | −2.8 | −7.4 at 23.5 | yes, nearly full level |
| **FinalCD** 0.29, curve /f1 (gentle) | −2.5 | −2.9 | −3.2 | −3.3 | −3.7 | −4.2 | far beyond 24.2 | yes, nearly full level |
| FinalCD 0.29, curve /f0 (sharp) | 0 | 0 | 0 | −78 | | | | no |
| Steinberg WaveLab Pro 13 "Best" | 0 | 0 | −9.7 | < −98 | | | | no |
| Voxengo r8brain Pro 99 % | 0 | 0 | −17.0 | < −98 | | | | no |
| Apple Logic Pro 11.2 | −0.1 | −11.9 | −68.6 | < −98 | | | | no |
| Adobe Audition 24, 100 %, filter on | 0 | −0.1 | −0.4 | −20.4 | < −98 | | | no |
| Ableton Live 12 "High Quality" | 0 | 0 | −0.1 | −3.1 | −50 | −50 | floor at −50 | yes |

**Corroboration, product by product:**
- **Saracon** is the best supported. Two versions uploaded separately give one curve, and Tape Op's review says that Weiss "will confirm that Saracon permits
  a small amount of aliasing in the 18-22 kHz range in conjunction with a shallower roll-off in order to reduce perceptible
  ringing" [tapeop-saracon] (class (d), reporting the maker). The folding is a design decision. By the curve it reaches down to
  20.5 kHz (−96 dB at 23.64 kHz), not 18.
- **iZotope RX**: its manual makes the cutoff a "scaling multiplier" to "balance the width of a passband vs. amount of aliasing", and its
  display draws the aliased part in red [izotope-rx6]. A multiplier of 1.00 puts the −6 dB point at Nyquist, as the plot shows.
- **Pro Tools, Pyramix, WaveLab, Logic, Audition, Live, FinalCD**: one upload each, no second source found. FinalCD's own page describes
  its gentle curve as measured. Treat the others as single measurements.

What follows (class (e)/(f) on the site's data):
- **The two converters mastering engineers name most, Saracon and RX at its defaults, put the −6 dB point at Nyquist**,
  exactly the ADC half-band compromise of `adc-and-decimation-chains.md` §2 with a somewhat narrower transition: input
  at 22.05-23.6 kHz folds onto 20.5-22.05 kHz. Saracon's manual says its aliasing products are "well below the
  quantization noise floor" (§3): true of 20 kHz and below, not of the top kilohertz.
- **Pyramix's default and FinalCD's gentle curve fold 22.05-24 kHz almost unattenuated.** FinalCD says so and offers it
  only for material without ultrasonic content; Pyramix's manual does not mention it. One entry each: worth a second
  measurement before it is quoted as the products' general behaviour.
- **So "made by a good mastering SRC" does not imply an empty or a clean top kilohertz.** A 44.1k release is one of
  three kinds: *empty* (SoX/soxr default, Logic, RX CD preset), *full and clean* (WaveLab, r8brain, RX steep, `-v -s`)
  or *full and folded* (Saracon, RX default, Pro Tools, Pyramix, and every direct half-band ADC recording).
  The last two differ in one narrow place: a filter that folds nothing must be zero at 22.05 kHz, so it leaves a notch there, unless
  later processing fills it (`spectral-forensics.md` §5.1).

## 4. Measured: open converters at 96 → 44.1 kHz

Method [calc-downsrc, `scripts/measure_downsampling.py` + `.out`]: a 4 s multitone at 96 kHz, every tone −20 dBFS:
"passband" tones at 18, 20, 21, 21.5, 21.9 kHz (level read at the same frequency) and "alias" tones at 22.3, 23, 25,
30, 40 kHz (level read at 44.1 − f: 21.8, 21.1, 19.1, 14.1, 4.1 kHz); 32-bit float throughout; Blackman-Harris FFT
of 3 s. Plus a single-sample impulse, whose output gives the ring before/after the peak above −60 and −100 dB.
SoX build: SoX_ng 14.7.0.9; FFmpeg system build. Levels in dB relative to the input tone.

| Converter | 18k | 20k | 21k | 21.5k | 21.9k | alias 22.3→21.8 | 23→21.1 | 25→19.1 | 30→14.1 | 40→4.1 | ring before/after > −60 dB (ms) | > −100 dB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| sox -q (quick) | −0.23 | −0.34 | −0.40 | −0.44 | −1.34 | −0.5 | −0.6 | −0.8 | −1.7 | −3.9 | 0/0 | 0/0 |
| sox -l (low) | −3.44 | −23.0 | −46.1 | −65.6 | −94.6 | −122 | −111 | −138 | −125 | −139 | 0.34/0.34 | 0.48/0.48 |
| sox -m | −0.03 | −0.07 | −3.75 | −22.1 | −63.3 | −113 | −118 | −127 | −142 | −143 | 0.95/0.95 | 1.56/1.56 |
| sox -h (default) | 0.00 | 0.00 | −3.76 | −25.3 | −75.2 | −151 | −145 | −157 | −164 | −153 | 0.95/0.95 | 1.93/1.93 |
| sox -v | 0.00 | 0.00 | −4.01 | −31.9 | −98.2 | −161 | −148 | −160 | −174 | −164 | 1.32/1.32 | 2.27/2.27 |
| sox -v -s (steep) | 0.00 | 0.00 | 0.00 | 0.00 | −16.2 | −152 | −154 | −162 | −156 | −156 | 3.95/3.95 | 9.61/9.61 |
| sox -v -I (intermediate) | 0.00 | 0.00 | −4.01 | −31.9 | −98.2 | −153 | −152 | −157 | −160 | −153 | 0.27/2.04 | 1.52/3.22 |
| sox -v -M (minimum) | 0.00 | 0.00 | −4.01 | −31.9 | −98.2 | −154 | −151 | −151 | −162 | −162 | 0.09/2.95 | 0.09/4.22 |
| sox -v -a (allow alias) | 0.00 | 0.00 | −0.30 | −3.88 | −13.4 | **−32.5** | −116 | −167 | −165 | −162 | 0.86/0.86 | 1.45/1.45 |
| sox -v -b 90 | 0.00 | −4.61 | −35.0 | −71.3 | −130 | −150 | −167 | −155 | −155 | −152 | 0.70/0.70 | 1.18/1.18 |
| ffmpeg swr default | −0.01 | −1.28 | −4.18 | −6.64 | −9.22 | **−12.4** | **−19.9** | −70.0 | −99.0 | −119 | 0.27/0.27 | 0.36/0.36 |
| ffmpeg swr cutoff .97, fl 64 | 0.00 | −0.08 | −2.77 | −7.30 | −13.5 | −22.8 | −52.9 | −107 | −142 | −117 | 0.52/0.52 | 0.70/0.70 |
| ffmpeg soxr precision 28 | 0.00 | 0.00 | −4.06 | −32.1 | −98.8 | −176 | −176 | −166 | −162 | −184 | 1.32/1.32 | 2.27/2.27 |

What this shows (class (b), measured here):
- **SoX's default is not "transparent to 22 kHz"**: −3 dB falls at ≈ 21.0 kHz (`-h` and `-v`, 95 % bandwidth by
  default), −25 to −32 dB at 21.5 kHz. A 44.1k release made with default SoX has an empty top kHz; its 21-22 kHz
  band holds no alias (< −145 dB) and no music.
- **`-v -s` (steep, 99 %)** keeps 21.5 kHz flat and is −16 dB at 21.9 kHz: the price is a ring 4 ms long above
  −60 dB on each side (9.6 ms above −100 dB). This is the "Nyquist-filling" mastering choice.
- **Phase options change only the time distribution**: `-v -I` and `-v -M` have the same magnitude as `-v`;
  minimum phase moves all ring after the peak (0.09 ms before, 2.95 ms after above −60 dB).
- **FFmpeg's default is a defect for mastering**: 22.3 kHz aliases onto 21.8 kHz at −12 dB and 23 kHz onto 21.1 kHz
  at −20 dB, with −1.3 dB droop at 20 kHz; raising the filter length and cutoff helps (−23/−53 dB); the soxr back-end
  at precision 28 is as good as SoX `-v`.
- **SoX `-q` is cubic interpolation** (the manual: "The `quick' algorithm uses cubic interpolation", rejection
  "≈30@Fs/4" [sox-man]); at this ratio it has essentially no anti-alias filter: aliases arrive at −0.5 to −4 dB. It
  should never touch music; it is the kind of converter behind the worst "hi-res to CD" accidents.
- **`-a` (allow aliasing)** reproduces the ADC half-band trade in software: flat to 21 kHz, −32 dB alias at 21.8 kHz,
  nothing below 21 kHz.

## 5. Reading infinitewave sweeps

src.infinitewave.ca shows, for 96 → 44.1 kHz, a log sweep 0-48 kHz as a spectrogram (aliases appear as descending
lines), a 1 kHz tone spectrum (noise and spurs), the passband, the phase and the impulse. dsp-03 explains how to read
them and maps them to measured numbers (`../03-multirate-structures-and-src-code/comparison.md` §4-5); the site is
geo-blocked to Canada. In terms of §4: a converter like FFmpeg's default shows a descending line
starting near 22 kHz at about −12 to −20 dB; SoX `-q` shows a bright full-height reflection; SoX `-v` shows nothing
above the floor; `-v -s` shows a passband flat into the last half kHz and a long symmetric impulse.

## 6. Failure modes

1. **Aliasing** (§4): ultrasonic content reflected into 18-22 kHz (half-band-style designs) or anywhere (no
   filter). Audible as inharmonic tones when the folded content is tonal and loud; in typical music the content above
   22 kHz is 60-70 dB below the 0-20 kHz power (the audience recording measured in `spectral-forensics.md` §4), so a
   −12 dB alias of it sits around −75 to −85 dB re the music.
2. **Passband droop**: a filter that is −1 dB at 20 kHz (FFmpeg default) or −4.6 dB (SoX `-b 90`) dulls the top
   octave measurably; mastering chooses the edge deliberately, players should not add a second droop.
3. **Ringing**: inevitable at the transition frequency; long for steep filters (4 ms each side above −60 dB for
   SoX `-v -s`), all post for minimum phase. It is carried into every later playback; a 44.1k file made this way
   already contains the ring (dsp-04 `ringing-and-gibbs.md` §5-6).
4. **Clipping after SRC**: low-passing a mastered (limited, sample-peak-normalised) signal changes its peaks: removing
   ultrasonic content and adding the ring can push sample peaks above full scale in the 44.1k file, and inter-sample
   peaks above them. Measured here on 60 s of the 24/96 recording at 0 dBFS [calc-clip, `scripts/clip_after_src.sh`]:
   merely normalised (RMS −16.4 dBFS) or limited by 12 dB (−8.9 dBFS), the converted file never exceeds full scale;
   **hard-clipped by 12 dB (−5.5 dBFS), 4.7-4.9 % of its samples do**, by up to +0.4 to +0.6 dB with SoX's linear-phase
   filters and +1.1 dB with the minimum-phase one. The overs come from flattened tops, whose ripple sits at full scale,
   so the size of the risk follows the clipping, not the loudness (one recording; the worst case is far higher); iZotope offers a "post-limiter" for exactly this [izotope-rx6]. Quantitative treatment of
   reconstruction overshoot is in the engineering notes Part C §9.4-9.6; the practical rule: convert in float with headroom, limit
   or attenuate after SRC, not before.
5. **No or wrong dither at the release word length**: truncating to 16 bits after SRC gives correlated distortion;
   TPDF or noise-shaped dither (Saracon's POW-R, SoX's `dither -s`) after the last gain change is required (the engineering notes
   Part B). A 16-bit file whose top band shows a steep rise of shaped noise above 15-18 kHz was shaped-dithered
   (`spectral-forensics.md` §3).
6. **Wrong order of operations**: SRC after the final limiter (overs), dither before SRC (the dither is filtered and
   the final quantisation is undithered), repeated SRC (`round-trips-and-matched-inversion.md`).

## 7. DSD → PCM decimation

A DSD master is decimated to PCM with a decimator that must remove the modulator's shaped noise, which rises from
~20-25 kHz at DSD64; the cut-off is a trade between keeping ultrasonic content and keeping the noise out (Saracon's
D2P mode, QRONO dsd (2024) as a commercial claim [saracon-manual, archimago-2025]). The theory and filters belong to
`../07-delta-sigma-dsd/`.

## 8. What this means for an upsampler

- A 44.1k file from a mastering SRC has an empty top kilohertz (SoX default, Logic), a full clean one with a long ring
  (steep presets, WaveLab, r8brain), or the same folded mixture as a direct half-band ADC recording (Saracon, RX
  default, Pro Tools; §3.1). In the one library surveyed, 20 % of 164 tracks
  have the empty kind and 77 % are occupied to 21.9 kHz (`spectral-forensics.md` §6.1); how the occupied ones divide between
  clean and folded is unknown. The cases need different reconstruction choices only near the band edge (dsp-04 `apodizing.md`).
- A reconstruction filter that is −3 dB at 21 kHz is harmless for SoX-default masters (they hold nothing above it)
  and lossy for steep masters; one at 22.05 kHz reproduces whatever is there, including FFmpeg-default aliases.
- Whether a file's edge can be recognised automatically is measured in `spectral-forensics.md` §5.
