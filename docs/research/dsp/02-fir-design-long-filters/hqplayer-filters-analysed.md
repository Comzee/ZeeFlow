# HQPlayer's long filters as designs: what the manual and outside measurements show, and what the length buys

**Summary.** From the manual, the maker's posts and third-party measurements: sinc-Mx has about a million taps at 16×, is down 3 dB at
21.024 kHz, removes everything above by a wide margin and rings for ±160.2 ms above −100 dB. sinc-Ll has the same length, is down 3 dB at 22.049 kHz
and 13.0 dB at 22,050 Hz, and rings for ±409.8 ms. A minimax design of a million taps with a relaxed passband would be about 28 % narrower
than the best window. Measured against the theoretical optimum, Kaiser windows reach 94–98 % efficiency, flat-top windows 75–82 % at their own depth,
Hann and Lanczos windows 59–70 % at a shallow one (§5).

## Contents
1. sinc-Mx: the response, what the length buys
2. sinc-Ll
3. Original samples: which filter passes them through
4. What the best filter of the same length would do
5. Fixed windows against the optimum
6. Limits

The public side (manual, Laako's posts, third-party measurements) is in [prior art](../../prior-art/README.md). Topic 09
(`../09-hqplayer-and-commercial-upsamplers/`) owns HQPlayer as a product; this file is the filter-design analysis.

---

## 1. sinc-Mx

**Measured from outside** at 44.1k → 705.6k [[prior art](../../prior-art/README.md)]: −3 dB at 21.024 kHz, ringing ±160.2 ms above −100 dB. Laako gives "about −240 dB stop-band
attenuation" [laako-roon, quoted in [prior art](../../prior-art/README.md)]. The manual gives 65,536 taps per input sample, "constant time": 1.486 s of input at 44.1k, so one bin is
0.673 Hz at 44.1k whatever the output rate.

**What the cutoff does.** The measured corner is within 1 Hz of the midpoint of 20,000 and 22,050 Hz, the textbook placement for a
windowed sinc [[prior art](../../prior-art/README.md)]. A million taps allow a transition some 10 to 15 Hz wide (computed, §4; HQPlayer's own is not published). For such a filter four things follow:

1. **No image reaches the audio band.** Content below about 21,015 Hz is passed; its images start at
   about 23,085 Hz, deep in the stopband. Content of the source between about 21,035 and 22,050 Hz is
   *removed*; its images, which would land at 22,050–23,065 Hz, cannot appear.
2. **The top 1,025 Hz of a 44.1k source is discarded.** That band is where a recording's own ADC or SRC filter has its
   transition and, for the common half-band decimators whose stopband begins at 0.5465·f_s ≈ 24.1 kHz, where aliased
   energy folds in (ADC side: topic 12, `../12-decimation-adc-src-quality-mqa/`). This is the sense in which
   Signalyst marks sinc-M/Mx "apodizing" [[prior art](../../prior-art/README.md)]: whatever the earlier filter left near 22.05 kHz, including its
   ringing at 22.05 kHz, is cut out.
   Topic 04 calls it apodizing "by attenuation, and the longest-ringing kind by time".
3. **It is not apodizing in Craven's sense.** Craven's apodizing filters replace a long, steep earlier response by a
   short, gentle one whose impulse response is compact [[engineering page on windowed sincs](../../engineering/windowed-sinc.md) via Melchior]. sinc-Mx replaces a ringing
   at ~22 kHz by its own ringing at 21.02 kHz that lasts ±160 ms above −100 dB (measured). That ringing is excited only by
   source content within a few Hz of that (topic 04, `../04-phase-time-domain-apodizing/`, treats the time
   domain).
4. **At 48k the same corner would scale to about 22.88 kHz** (an inference from the 44.1k measurement), so a 48k source would lose about 1.1 kHz.

**What the million taps buy here.** With this cutoff the transition only needs to fit inside 20,000–22,050 Hz. A
Kaiser filter does that at 200 dB with ≈ 4.7k taps [[engineering page on very long filters](../../engineering/very-long-filters.md)]. A million taps can make the transition some 15 Hz
wide, so the passband reaches about 21,015 Hz instead of 20,000. **The length buys about 1 kHz of extra flat bandwidth
above 20 kHz**, and nothing below 20 kHz: content below 20 kHz is reconstructed to the double-precision floor by a
4.8k-tap 200 dB filter as well [[engineering page on very long filters](../../engineering/very-long-filters.md), reconstruction table].

## 2. sinc-Ll

**Measured from outside** [[prior art](../../prior-art/README.md)]: "−3 dB at 22.049 kHz", "Attenuation at the source Nyquist 13.0 dB" and "impulse ±409.8 ms at
−100 dB". Laako: "sinc-L at about 120 dB, as property of the filter". The manual lists it with "extremely sharp roll-off and average attenuation".

With an 88.2k or faster source
the audio band is ≥ 24 kHz below the cutoff, tens of thousands of bins away; its weak
stopband affects only ultrasonic content near the source's Nyquist. **For hi-res sources the
choice between sinc-Ll and a deeper filter has no consequence in the audio band** (inference).

## 3. Original samples: which filter passes them through

The k = 0 polyphase branch of an R-fold interpolator produces the output samples that coincide with input instants.
A Nyquist (L-th band) filter returns the input samples unchanged there, and such a filter is 6 dB down at the input Nyquist.

sinc-Mx, 3 dB down at 21.024 kHz, is not one: an input sample comes back unchanged only if the signal has no
content above ~21 kHz; otherwise the output differs by exactly the removed band. sinc-Ll is *almost* one: its measured 13.0 dB at
Nyquist instead of 6 puts its corner a fraction of a hertz low (inference). Whether an interpolator should
preserve the input samples is discussed in `optimal-design-methods.md` §6.

**The sinc family in the manual.** HQPlayer Desktop's manual (v5.7.3, 2024) lists, per conversion ratio R:
  sinc-S 4096·R taps, sinc-Mx 65,536·R ("constant time version of sinc-M … million taps at 16x"), sinc-M a fixed
  million, all three "very sharp roll-off and high attenuation … variant of poly-sinc-ext3"; sinc-MG and sinc-MGa
  65,536·R Gaussian variants with "extremely high attenuation"; and the "average attenuation" family sinc-Ls 4096·R,
  sinc-Lm 16,384·R, sinc-Ll 65,536·R, plus sinc-L at 131,070·R with "extremely sharp roll-off and average attenuation"
  [hqp-manual-5.7.3 §4.5, read in part; category c]. A user reports 24.2 GB of memory for sinc-L at 44.1k → DSD512 (R = 512,
  ≈ 67 million taps) against 3.9 GB from 705.6k [as-bestcpu-p110; category d].

## 4. What the best filter of the same length would do

Fix N = 1,048,559 (Type I, sinc-Mx's length to within rounding), f_s = 705.6k, cutoff region at 21,025 Hz. Bin = 0.6729 Hz. Using the laws of
`window-method.md` and `optimal-design-methods.md` §3 (computed here):

| Design at a million taps | Transition at 260 dB | flat to | Note |
|---|---|---|---|
| flat-top window (HFT248D) | 14.6 Hz (D = 21.71) | ≈ 21,018 Hz | law; see below for why this window |
| Kaiser β = 28 | 12.03 Hz (D = 17.87) | 21,019.0 Hz | computed on the full kernel (`scripts/out/long_kaiser28_16.out`) |
| DPSS / ultraspherical | ≈ 11.9 Hz (D ≈ 17.6–17.7) | ≈ 21,019 Hz | law |
| minimax, δp = δs | 11.7 Hz (D = 17.42) | ≈ 21,019 Hz | theorem (`tap-count-laws.md` §2), checked to 282 dB in quad precision |
| minimax, δp = 10^−7 (≈ 10^−6 dB), δs = 10^−13 | ≈ 8.6 Hz (D ≈ 12.8) | ≈ 21,021 Hz | Kaiser's equiripple estimate, checked to ±3 % by weighted Remez |

**Why HFT248D.** It is a published window, and with nothing fitted it reproduces the ringing values the Sautium atlas published for sinc-S, sinc-M and sinc-Mx. That is no proof that HQPlayer uses it: a formula with two fitted constants
does as well ([which window](../../../dsp/long-sinc-notes.md#which-window)).

Equivalently, at a 14.6-Hz transition and 260-dB stopband, a flat-top needs a million taps, a Kaiser 862k (−18 %) and a minimax
filter with 10^−7 passband ripple about 620k (−41 %). The whole difference is
2–6 Hz of bandwidth at 21.02 kHz. The rest is cost (taps, FFT size, latency), and there a far larger saving is
available by not making the transition 14 Hz wide at all (`million-tap-class.md` §4).

## 5. Fixed windows against the optimum

**How the efficiency is defined.** For a given depth A no linear-phase filter can have a smaller transition factor than the
minimax D_min(A) of `tap-count-laws.md` §2. A window's *tap efficiency* is η(A) = D_min(A)/D(A): the fraction of its taps
that an optimal filter with the same edges, depth and passband error would need. Every fixed-shape window has one depth A*
at which η peaks; above it the window hits its wall. Computed here
(`scripts/window_efficiency.py`, `scripts/out/window_efficiency.out`); best Kaiser for comparison:

| Window | η at 100 dB | 160 dB | 200 dB | 240 dB | best η, at depth |
|---|---|---|---|---|---|
| Kaiser, β tuned to A | 94 % | 96 % | 97 % | 97 % | (98 % at 260 dB) |
| Nuttall4b | 80 % | 8 % | – | – | 87.9 % at 111 dB |
| HFT144D | 50 % | 74 % | 8 % | – | 74.7 % at 161 dB |
| HFT196D / 223D / 248D | 42 / 39 / 37 % | 61 / 57 / 53 % | 75 / 68 / 63 % | 10 / 76 / 74 % | 79.8 % at 214 / 80.7 % at 239 / 82.5 % at 267 dB |
| Hann | 18 % | 3 % | – | – | 70.1 % at 43 dB |
| Lanczos | 5 % | – | – | – | 59.3 % at 46 dB |

**What the table says.** A tuned Kaiser reaches 94 to 98 % of the optimum. A flat-top costs 16 % of the taps
at its own depth, and 60 % at 100 dB. Hann and Lanczos windows are shallow designs whose best depth is 43–46 dB.

The gap between a real window and the optimum has a floor: a Kaiser is never closer than 6 dB to the theorem
(`tap-count-laws.md` §2). So "efficiency" above 97–98 % is not available to any window at 200–270 dB.

## 6. Limits

- HQPlayer's maker has not published the window of the long filters; nothing here depends on it.
- §4 uses the large-N law except for the Kaiser row.
