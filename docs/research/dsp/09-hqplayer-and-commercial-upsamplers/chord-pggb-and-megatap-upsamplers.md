# Chord (Rob Watts, WTA), PGGB, AuraEngine and the other mega-tap upsamplers

**Summary.** The "long filter" school is Rob Watts's (Chord Electronics): windowed-sinc FIR interpolators whose window,
the WTA ("Watts Transient Aligned"), is secret but described by him as "a unique windowing function" that keeps more
coefficients equal to sinc than a Kaiser window does, at the price of a 4x wider transition band (his own 1M-tap
comparison: rectangular 6 kHz, WTA 12 Hz, Kaiser 3 Hz from corner to −100 dB) [watts-headfi-2020-11-11]. Fitted here to a
measured M Scaler, it is a flat-topped window with very smooth tapers, about 60 % of it equal to sinc (§2). Tap counts
grew from 1,024 (DAC64) to 1,015,808 (M Scaler, 2018) and 4 million (Quartet, 2026-05, £25,000) [chord-products;
chord-quartet-page]. PGGB (Remastero) went the same way with hundreds of millions of taps, then in 2026 reversed: its
"Precision Optimized" engine sizes the filter (≈50k–200k taps at 16x) to the arithmetic precision and **removes the
20–22 kHz band separately**, saying length and window then stop mattering by ear [remastero-2026-09-13]. That is
Laako's apodizing position reached from the other side. AuraEngine (2026, source published) adds a transient-triggered
linear/minimum-phase splice [archimago-auraengine-2026] and has since become a real-time player with its own DSD modulators.

Contents
1. Chord Electronics: products, taps, architecture
2. What the WTA is, from Watts and from measurement
3. PGGB / Remastero: from windowed sinc to "precision optimized"
4. AuraEngine and other offline mega-tap tools
5. HQPlayer's answer (sinc-M, sinc-L) and the debate
6. Reading across (own judgement)

---

## 1. Chord Electronics

All (c) vendor figures unless marked. Launch years are given only where a source states them.

| Product (year) | Filter taps | Architecture | Source |
| --- | --- | --- | --- |
| DAC64 | 1,024 | FPGA FIR | [stereophile-dave] |
| Hugo / Hugo TT | 26,368 | WTA, 4-element Pulse Array; "from a single-stage WTA filter to three stages": 8x, then 16x, "followed by a linear interpolation filter to go to 2048Fs", then two low-pass filters | [chord-products; stereophile-dave] |
| DAVE (reviewed 2016) | 164,000 | Spartan-6 FPGA, 166 DSP cores; WTA at 16Fs then a second **256Fs** WTA stage (8 cores), linear interpolation to 2048Fs; "17 order noise-shaping, with a total of 46 integrators"; 20-element Pulse Array; 2nd-order analogue noise shaper in the output stage; separate non-decimating DSD path | [chord-dave-tech; stereophile-dave] |
| Hugo 2, Qutest (Qutest from 2018) | 49,152 | Artix-7; "two-stage filter (16x followed by 256x, with 7th-order noise-shaping)"; 10-element Pulse Array; four user filters | [chord-products; hfn-hugo2] |
| Hugo TT 2 | 98,304 | Artix-7, 86 cores at 208 MHz, "16FS WTA 1"; 10 elements | [chord-products] |
| Hugo M Scaler (2018) | **1,015,808** | Xilinx XC7A200T (740 DSP cores, 528 used), "4096× sampling frequency", 56-bit, output to 705.6/768 kHz (16FS) over dual BNC; latency ≈0.6 s, video mode 0.1 s with "an asymmetric interpolation filter"; £3,495 | [hificritic-2018; chord-products] |
| Mojo 2 (award 2022) | n/a | "40 DSP cores", "UHD DSP" lossless EQ, "small signal accuracy … −301dB" | [chord-products; hifiplus-mojo2] |
| **Quartet** (launched 2026-05-21) | **4,000,000** ("Blackbird WTA") | 5 Xilinx FPGAs, two boxes, Pulse Array ADC, "108-bit ten-shelf lossless digital EQ of ±18dB"; "tenfold improvement in transient timing accuracy"; "46 years of specialised research"; £25,000 | [chord-quartet-page; monoandstereo-quartet; 6moons-quartet] |

- Rationale in Watts's words: "Every time you increase the number of taps, you improve the perception of pitch, timbre
  gets better … the starting and stopping of notes becomes easier to hear"; "I used extensive listening tests to
  create the WTA filter, to simulate as closely as possible the results of an infinite-tap filter" [stereophile-dave].
- Howard's arithmetic behind the million: the sinc envelope falls as 1/(Nπ), so −100 dB needs N = 31,831 samples per
  side, ≈1.44 s at 44.1 kHz, "pretty close to the filter length provided by Chord's M Scaler" [hificritic-2018] (a).
- **Blackbird is a structure, not a longer WTA (c)** [watts-soundnews-2026-10] (interview, 2026-10-17). After the M Scaler he found "two things
  degrading transient timing, and they're contrary to one another … a fixed problem with a single-stage filter". A single
  filter would need "four times 10 to the 28" taps, a delay of "900 trillion years" (e: that is half of 4·10²⁸ taps at 705.6 kHz, so
  his two numbers agree). Blackbird splits the two jobs between filters: the "sinc function aspect immediately gets ten times
  better" and the other problem "I can completely eliminate". "So the 4 million taps isn't the story." What the second problem
  is he does not say. It is a direct FIR; FFT convolution, he says, causes "other problems in other areas" (unsupported).
  (f) So §2's window describes the M Scaler, not the Quartet, and the claim is untested: no Quartet measurement was found.
- Watts advises against upstream upsamplers: "always feed my DACs with bit perfect data", while admitting "there are
  solutions that claim long tap lengths too, so the recommendation … is losing out on one benefit"
  [watts-headfi-2020-11-11].

## 2. What the WTA is

- **From Watts (c):** "The WTA algorithm is a unique windowing function designed to maximise the accuracy of
  recovering transient timing". Kaiser is "in my experience the best sounding of the conventional windows", but "the
  number of coefficient values that are close to sinc is now very small". With 1M taps on his M Scaler rig he measured
  (white noise at 0 dBFS, transition = corner to −100 dB): rectangular ≈6 kHz, **WTA ≈12 Hz, Kaiser ≈3 Hz**; listening:
  rectangular "not fit for purpose", Kaiser "flatter … loud instrument dominates" and lost to DAVE's 164k WTA. "The
  WTA filter uniquely has both very close to ideal sinc in the frequency domain and very close to ideal sinc in the
  time domain" [watts-headfi-2020-11-11].
- **From measurement (b):** GoldenSound (2022): M Scaler fed a single-sample impulse outputs a zero-order-hold copy
  ("test-detection measures built in … preventing anyone from being able to … reverse engineer the exact design");
  measured with white noise instead: ">100dB attenuation in less than 15hz"; output with "gaussian dithering at lower rates
  and noise shaping at 16X oversampled output" (the article's own update), level lowered 2.781 dB,
  latency 719 ms (139 ms in video mode), floor ≈130 dB below the noise signal, versus HQPlayer LNS15's ≈220 dB [goldensound-mscaler]. A SuperBestAudioFriends user
  reconstructed a window for the DAVE's own 164,000-tap filter from a plot Watts posted on Head-Fi, and checked it against GoldenSound's DAVE measurements, not the M Scaler's; the plotted taper
  is a smooth S-shape, about 90 % flat (d). "Cosine tapers" is GoldenSound's wording for it [goldensound-mscaler].
- **How it was tuned (c)** [watts-headfi-2020-11-11]: an equation with five variables, tap length first; two set independently by
  listening, one to "10 parts per million"; two for the taper's start and end. The aim is to avoid "a rapid change in coefficients going
  from zero … up to full sinc". He ended "more convinced that algorithm is vastly more important than tap length".
- **Computed here (e), `examination.md` §3:** fitted to GoldenSound's measured edge at 1,015,808 taps, a window
  with a flat centre and a taper much smoother than a cosine (the running integral of a Kaiser or cos^n bump) meets every published
  figure at once: misfit 0.74 Hz rms, −100 dB about 12 Hz from the corner (Watts: 12 Hz), about 60 % of coefficients equal to sinc within
  0.1 % (Watts: half, said of the TT's filter), some 50 times a Kaiser's share (Watts: "around 50 times"). The flat top is at most about 70 %. A
  cosine-tapered (Tukey) window at half flat needs 25 Hz; the forum's 91 %-flat
  reconstruction, made for the DAVE and stretched here to 1,015,808 taps, misses the measured edge by 11 Hz and cannot be the M Scaler's. The exact formula stays unknown. Remastero
  measured the same ranking at 260k taps: Tukey more accurate than Kaiser through 20 kHz, Kaiser better in 20–22 kHz
  [remastero-2026-09-13].
- Stopband: Laako says WTA1 is "120 dB" by his and others' measurements [laako-roon-2021-10-09] (d); the 4096Fs
  linear-interpolation back end limits image rejection far from Nyquist (a: linear interpolation = sinc² response).
- Patents: Watts holds PWM/class-D patents (US7046080, expired 2014; US7286008) but none on the WTA window or the
  Pulse Array filter (`patents.md`).

## 3. PGGB / Remastero

- 2021 launch (AudioWise / Remastero, author "Zaphod Beeblebrox"): "extremely long windowed Sinc filters (hundreds of
  millions of taps)", "an optimized proprietary window function"; a 6-minute track at 16Fs "uses 250 million taps";
  offline only, whole track in memory [audiobacon-2021; archimago-pggb-2021]. GoldenSound: "upto 8 BILLION" taps
  [goldensound-mscaler].
- 2025-01-18 blog ("Legacy engine"): PGGB described as "non-apodizing, with a near ideal transition band"; arbitrary
  precision 64–256-bit (ADVANPIX); test signal a band-limited 44 Hz sawtooth generated at 44.1k and at 705.6k, error
  spectrum compared; reference filters: a "4k Gaussian Windowed Sinc" short apodizing filter (4065 taps, 20.5 kHz,
  confined-Gaussian window α = 0.065) and a "2M Flat-top Windowed Sinc" (HFT248D, corner at 22.05 kHz)
  [remastero-2025-01-18]. Earlier engines: windowed sinc "V3 and older", then an FFT-based "Nyquist–Shannon engine"
  "through V8" [prior-art-web; remastero-2026-09-13].
- **2026-09-13, V9 "Precision Optimized Upsampling Engine"** [remastero-2026-09-13] (c, with their own numerical
  measurements (b)):
  - At ≈260k taps, accuracy through 20 kHz: Tukey > Kaiser > rectangular; their own window "about 207 bits … compared
    with about 28 bits for Tukey", same length and same number of unchanged sinc coefficients; worse than Tukey in
    20–22 kHz.
  - With the taper fixed, doubling length gives "approximately one extra bit" (1M→4M taps: ≈13 dB through 20 kHz).
  - Listening: once a low-pass removed most of the 20–22 kHz region, "the sound no longer changed with filter length or
    window parameters" provided in-band error stayed below the arithmetic error, and "a significant improvement in sound
    quality compared with listening without the low-pass filter". Hypothesis offered: residual differences come from
    the 20–22 kHz band "potentially becoming audible through signal-correlated distortion".
  - Design rule: pick the shortest filter whose in-band reconstruction error is below the working precision; filter
    sizes at 16x: 107-bit target ≈50k taps, 128-bit ≈60k, 256-bit ≈200k.
  - V9 separates "non-apodizing upsampling and source HF filtering" into stages [remastero-2025-01-18 header];
    "Dynamic Filtering": "If you turn it on and PGGB detects aliasing, ADC noise or whines in the music, it adjusts the corner frequency to
    remove these errors in the source" (off by default) [remastero-v9]; "Dynamic Range Expander: Restore clipped peaks" [remastero-home].
- Specifications (c): PCM to 3.072 MHz, DSD64–DSD2048, DSD modulators 5th–25th order in "Low/Very Low/Ultra Low Noise"
  groups, numerical in-band quantisation noise "DSD256 −225 to −665 dB", PCM floors "64-bit −360 dB … 256-bit −740 dB";
  "Adaptive noise shaper and DSD modulators"; real-time "PGGB-Live" since V9; from USD 350, 30-day trial then free
  "Lite" [remastero-specs; remastero-home].

## 4. AuraEngine and other tools

- **AuraEngine** (Toxa Dev, GitHub, source published, free for non-commercial use; v1.2.2 reviewed 2026-08-29):
  offline 44.1/48k → up to 16x, float64, "Starter 1M / Standard 10M / Reference 30M" taps, "better than −220dB
  stopband", "transition width can be down to 0.05Hz (−6 to −120dB)", Vulkan GPU, intersample-peak ceiling −0.5 dBTP,
  optional 20 kHz apodizing and "adaptive apodizing" for sources with pre-ringing; **hybrid phase**: a transient
  detector with adaptive gate runs linear- and minimum-phase conversions in parallel and splices to minimum phase around
  strong transients ("30ms switch-opening prior to the impulse"), aligned at zero crossings with micro-fades
  [archimago-auraengine-2026] (c, demonstrated on synthetic signals by Archimago (b)). Archimago notes the precedent:
  the 1993 Meitner IDAT switched between minimum-phase IIR and linear-phase FIR on detected transients.
- **AuraEngine 2.4.4** (README of 2026-12-21, changed a great deal since that review) [aura-readme; aura-auto] (c): now also a
  **real-time player** on the CPU. Stored filters 5k–30M taps are **Kaiser windows** ("β = 14 from 1M up"), "measured stopband
  down to −221 dB". Above them, *Auto* is "an unwindowed sinc made for each track", `2 · frames · L` taps: "the length beyond
  which more taps change no output sample" (5 minutes at 16x: 423M). That bound is right (a): a track of K samples meets
  only lags within ±K. (f) It also ends the tap race by argument: past that length nothing can change. Hybrid-Phase
  renders the track twice and switches at attacks; the **apodizer** "measures the exact frequency of the ADC/SRC pre-ring baked
  into a master and places a minimum-phase corrective lowpass just below it", whole-track only, off for live input. DSD: 5th, 7th
  and 9th order, the best with look-ahead; its own 20 kHz noise-plus-distortion figures are −170.5 dB (SDM9 LA, DSD64),
  −190.2 (DSD128), −201.3 (DSD256). Licence PolyForm Noncommercial: readable, not reusable in a product.
- **The rest of the 2026 field** (open modulators, free million-tap players): `software-players-and-resamplers.md` §4.
- **DIY "M Scaler emulation":** public guides simply use HQPlayer sinc-M with LNS15 at 16x [prior-art-web]; Keith
  Howard's own full-sinc offline program (2018, 295 s for 0.98 s of mono audio at 4x) [hificritic-2018].

## 5. HQPlayer's answer and the debate

- sinc-M (2018) "was because people were asking for such number. I don't use it myself though. But M-Scaler does such
  only up to 16x output rate. While sinc-L does 16M taps to 256x output rate" [pinkfish-2021, quoting Laako];
  "sinc-M is not trying to be replacement or "sound like" Chord's M-Scaler filter, it is just my take on a million tap
  filter" [laako-roon-2020-05-17b]. Sizing: "sinc-Ls = Chord Mojo/Hugo sinc-Lm = Chord Dave sinc-Ll = Chord MScaler", sinc-L "MScaler x2"
  [laako-as-2022-02-18]. Atlas: sinc-M −3 dB 21.02 kHz (apodizing), sinc-L/Lh Nyquist-centred, 13 dB at
  Nyquist (`hqplayer-filters-catalogue.md`).
- GoldenSound (2022): M Scaler's filter "fantastic … though it is beaten in performance by tools such as HQPlayer and
  PGGB" (higher tap counts, better noise shaping) [goldensound-mscaler] (b)(d).
- The two authors argued it out on Audiophile Style (2024-05-04): Zaphod Beeblebrox held that apodizing cannot fix
  aliasing in the audible band without cutting into it; Laako answered that recording ADCs alias down to 18.5 kHz and
  that his filters do not cut below 20 kHz [laako-as-2024-05-04]. PGGB's 2026 engine adopted a separate HF stage
  anyway (§3).
- The disagreement is about one band. Watts and early PGGB keep 20–22.05 kHz intact (non-apodizing, Nyquist corner)
  to maximise "sinc-ness"; Laako removes it to erase ADC aliasing; PGGB 2026 now removes it too, on listening grounds.
  A blind test that settles audibility has not been published yet (`../05-psychoacoustics-audibility/`).

## 6. Reading across (f)

- Tap count stopped being the frontier: PGGB's own data say one bit per doubling of length; the 4M-tap Quartet and a
  50k-tap PGGB V9 filter both exceed any DAC's analogue floor numerically.
- What still differs between products: (1) where the corner sits relative to 20 kHz and Nyquist; (2) whether the
  20–22 kHz band is filtered according to the recording (PGGB Dynamic Filtering 2026, AuraEngine adaptive apodizing;
  HQPlayer's aclean filters are said to adapt to "the source content", `hqplayer-filters-catalogue.md` §4.12); (3) the modulator/noise shaper after the filter; (4) transient-adaptive phase (AuraEngine, Meitner).
- Point (2) appeared in two products in 2026, and HQPlayer released filters for the same purpose in the same year.
