# Crossfeed, matrixing, bass management and delay

**Summary.** Headphone crossfeed is a matrix with a frequency-dependent, delayed cross path, after Bauer (JAES 1961);
the common digital form is libbs2b (used by Roon, and HQPlayer offers "Bauer" crossfeed): a first-order low-pass on the
cross path (−8.6 dB in the bass, −34.5 dB at 20 kHz, ~250 µs group delay) and a matching high-boost on the direct path,
so a mono signal keeps its bass level. **libbs2b silently falls back to 44.1 kHz coefficients above 384 kHz** (computed
here: at 705.6k the cross path becomes a nearly flat −8.6 to −14.8 dB blend with 16 µs delay), so crossfeed must run at
the source rate or with recomputed coefficients. Matrixing (M/S, mono, balance, polarity) and bass management are sums
of channels, whose worst-case gain is the sum of absolute coefficients: the headroom item.

## Contents
1. Crossfeed: Bauer, Linkwitz, Meier, and the HRTF route
2. libbs2b in detail, and its rate limit (computed)
3. Matrixing: mono, M/S width, balance, polarity
4. Bass management and delay
5. Headroom of a matrix
6. Recommendations and open questions

---

## 1. Crossfeed (a, c)

Loudspeaker listening sends each speaker to both ears, the far ear later (up to ~0.3 ms for ±30° speakers) and
attenuated more at high frequency (head shadow); headphones send each channel to one ear only, so hard-panned sources
sit "inside the head". The size of the effect: a rigid sphere of radius a has an interaural delay of (a/c)(θ + sin θ) for a source at angle θ (Woodworth's formula
[aaronson-2014]), which is 261 µs at 30° for a = 87.5 mm (e). libbs2b's 254-267 µs (§2) is therefore a real loudspeaker angle, not a taste setting. Bauer (JAES 9(2), 1961, "Stereophonic Earphones and Binaural Loudspeakers"; primary paywalled,
title confirmed by the AES e-library listing) proposed a network that feeds a low-passed, delayed copy of each channel to
the other ear. Meier's "natural crossfeed" is the same idea as an RC network:
V_L,out(t) = V_L,in(t) + a·V_R,in(t − t_d), with a frequency-dependent and a < 1; "A mono signal will pass unaltered and
without any delay to both outputs"; the standard filter's cross signal "reaches −6 dB at 1.1 kHz at which frequency its
delay time has reduced from 320 to 160 microseconds"; an extended version keeps 300-250 µs up to −6 dB at 2.9 kHz
[meier-crossfeed] (c). Linkwitz's 1971 passive crossfeed is of the same class (his page now carries only figures; not
read further). Roon's crossfeed is libbs2b, "a digital emulation of such analog circuits called Bauer Stereo to Binaural",
with the library's default, Chu Moy and Meier presets [roon-kb-crossfeed]. HQPlayer's matrix offers "Bauer cross-feed"
(dsp-09 §9).

The full alternative is binaural rendering with head-related transfer functions (HRTF/BRIR convolution of each channel
for a virtual speaker pair, ideally personalised and head-tracked); in a player that is a 2×2 convolution matrix of
short FIRs (a few ms), handled by the convolution slot (`convolution-and-correction.md`). Its design, the listening tests, and crosstalk
cancellation for loudspeakers are in [binaural-and-crosstalk.md](binaural-and-crosstalk.md).

**Do listeners prefer it to plain stereo? (b, small tests that disagree)**
- Lorho, Isherwood, Zacharov and Huopaniemi (AES 22nd Conf., 2002): nine stereo-enhancement systems on six stereo programmes, compared with each other and with the
  original. "Unprocessed stereo music was preferred in the majority of cases", and the systems differed significantly from one another [lorho-2002, the conference's own abstract].
- Liitola's own test (Helsinki University of Technology thesis, 2006; 9 listeners, 9 clips, randomised and unlabelled;
  2 points for best, 1 for middle, 0 for worst) went the other way: cross-talk network plus early reflections 99 points,
  cross-talk network alone 71, original 48 [liitola-2006 Table 6.2; its printed total for the original, 58, does not match
  its own column, which sums to 48]. By track the result splits by mixing style: the hard-panned 1960s tracks gained
  most (original 1 and 3 points of 27), two modern mixes were preferred unprocessed (12 and 10 points). No significance
  test was made, and the author was the designer.
- What follows for a player (f): crossfeed is a per-listener and per-recording option, off by default; its best case is
  hard-panned stereo. Nothing read here supports calling it an improvement in general.

## 2. libbs2b and its rate limit (e)

The library [bs2b-src] builds, for a cut frequency f_c and feed level (defaults 700 Hz / 4.5 dB; Chu Moy 700 / 6.0;
Meier 650 / 9.5), a first-order impulse-invariant low-pass for the cross path and a first-order high-boost shelf for the
direct path (its corner Fc_hi is derived from f_c and the level, e.g. 995 Hz for the default), with gains chosen so that
direct + cross ≈ 1 at low frequency. Computed from the code's formulas (`scripts/eq_design_checks.py` part D), levels at
50 / 200 / 700 / 2k / 5k / 10k / 20k Hz:

| preset, rate | direct path (dB) | cross path (dB) | cross group delay at 100 Hz |
|---|---|---|---|
| default, 44.1k | −4.1 −4.0 −3.2 −2.3 −2.0 −2.0 −2.0 | −8.6 −8.9 −11.6 −18.1 −25.5 −30.9 −34.5 | 254 µs |
| default, coefficients computed for 705.6k | −4.1 −3.9 −3.2 −2.2 −1.9 −1.8 −1.8 | −8.6 −8.9 −11.6 −18.2 −25.7 −31.7 −37.7 | 267 µs |
| **default, 44.1k coefficients run at 705.6k** (the library's fallback) | −4.1 −4.1 −4.1 −4.0 −3.8 −3.3 −2.6 | **−8.6 −8.6 −8.6 −8.7 −9.3 −11.1 −14.8** | **16 µs** |
| Chu Moy, 44.1k | −3.5 … −1.7 | −9.6 −9.9 −12.5 −19.1 −26.5 −31.9 −35.5 | 250 µs |
| Meier, 44.1k | −2.5 … −1.2 | −12.0 −12.4 −15.3 −22.2 −29.6 −35.0 −38.6 | 256 µs |

`bs2b.h` defines `BS2B_MAXSRATE 384000`, and the coefficient routine `init()` (called by `bs2b_set_srate()`) replaces
any rate above it, or below `BS2B_MINSRATE`, by `BS2B_DEFAULT_SRATE` (44.1k) without an error [bs2b-src, bs2b.c l. 142-143]. Run at 705.6k with those coefficients, every corner frequency is 16× too high (11 kHz
instead of 700 Hz), so the "crossfeed" becomes a nearly flat −8.6 dB blend with almost no delay: a width control, not a
crossfeed. The design is well-defined at any rate (the table's second row), so the fix is to lift the cap or run
crossfeed at the source rate (f). Mono tonal balance: direct + cross at 20 kHz is −2.0 dB (+ −34.5 dB) ≈ −1.8 dB, so the
default preset darkens a centred source by ~1.8 dB above 2 kHz relative to the bass; Meier's "tonal control" compensates
the same effect [meier-crossfeed].

## 3. Matrixing (a)

All of these are a 2×2 (or N×M) real matrix per sample, exact in double, with no rate dependence:
- **Mono:** L' = R' = (L + R)/2. The 1/2 keeps a mono-compatible master's level; a fully out-of-phase component cancels.
- **Width (M/S):** M = (L + R)/2, S = (L − R)/2; L' = M + w·S, R' = M − w·S. HQPlayer's matrix allows negative gains for this
  (dsp-09 §9).
- **Balance:** a gain per channel; with a constant-power law (sin/cos) or "attenuate one side only" (no boost: no
  headroom needed). Volume law and representation: PAPER Part C §9.1-9.3.
- **Polarity:** multiply by −1, exact; per channel or both. Whether it is audible: `chain-order.md` §3.
- **Channel swap, routing, downmix:** permutation or weighted sums.

## 4. Bass management and delay (a, f)

- **Bass management** sends the low band of several channels to a subwoofer through a crossover (commonly 80 Hz,
  Linkwitz-Riley 4th order sums flat in magnitude: −6 dB per side at the crossover, in phase) and high-passes the mains.
  The sub feed is a sum of channels: in-phase low-frequency content in N channels sums to N times the level
  (+6 dB for two, +14 dB for five). The LFE channel comes on top at +10 dB, because it is recorded 10 dB low and the playback system must restore it [bs775-4]. Worst case
  for 5.1 into one subwoofer: 5 + 3.16 = 8.16, +18.2 dB (e), so a bass-managed path needs pre-attenuation or a
  limiter on the sub path. Better done at the source rate (or at least with double precision and an SVF at 705.6k, since
  an 80 Hz section at 705.6k has |1−p| ≈ 7·10⁻⁴: `iir-eq-design-and-numerics.md` §3).
- **The crossover's phase costs headroom even where its magnitude is flat.** The summed Linkwitz-Riley 4th-order pair is a
  second-order all-pass, and at 80 Hz it raised the true peak by +2.3 and +2.6 dB in the median, +4.4 and +4.6 dB at the 90th
  percentile and +6.3 dB at most (two samples, 105 and 320 tracks, `intersample-peaks-theory.md` §6.3) (e). **Separate DAC channels do not
  avoid it:** the larger of the two bands alone peaks 2.25 dB above the full-range signal in the median and 4.6 dB at most (90 tracks, same section). A linear-phase crossover
  (an FIR pair that sums to a pure delay) avoids it, at the price of latency and of pre-ringing in each band (a).
- **Delay** for time alignment of speakers: integer samples at 705.6k are 1.42 µs (0.49 mm of air at 343 m/s); at
  44.1k a sample is 22.7 µs (7.8 mm), which needs a fractional-delay filter for sub-sample alignment. HQPlayer does its
  multichannel delay at the target rate (dsp-09 §9). At the output rate a delay is a ring buffer: exact and free.

## 5. Headroom of a matrix (a)

For y_i = Σ_j m_ij·x_j with every |x_j| ≤ 1, the worst case is max_i Σ_j |m_ij|, independent of frequency for real
matrices; with filters in the paths it is the L1 norm of the summed impulse responses (theory doc §3). Examples:
mono 1.0 (no headroom needed); a 5.1 downmix to stereo with the usual ITU coefficients, L + 0.7071·C + 0.7071·Ls: 2.41 (+7.7 dB); M/S with w = 1.5: L' = 1.25·L − 0.25·R → 1.5 (+3.5 dB); bs2b at low frequency: 0.62 + 0.37
≈ 1.0 (computed from §2: no headroom needed); a two-channel sub sum: 2 (+6 dB). The same per-track true-peak scan
(`limiting-and-clipping.md` §7) can be run through the matrix to replace these bounds with actual peaks.

## 6. Recommendations and open questions (f)

1. Crossfeed at the source rate, or libbs2b with its rate cap lifted (the formulas are valid at any rate; table row 2);
   never the stock library above 384k.
2. Matrix, polarity, balance and delay in double at whichever rate is convenient; delay at the output rate is the
   cheapest exact option.
3. Report each matrix's worst-case gain (Σ|m|) to the user and subtract it from the headroom unless the true-peak scan
   includes it.
4. Open: whether Roon or HQPlayer run their bs2b crossfeed before or after upsampling (if after, at 705.6k or 768k,
   the fallback above would apply unless they patched the cap; a capture of a hard-panned tone would show it).
5. Open: whether a 2×2 HRTF convolution (generic, non-tracked) is preferred over bs2b by listeners in a blind test (the two
   tests in §1 disagree and neither included bs2b; dsp-05's method; against plain stereo the evidence is mostly negative, `binaural-and-crosstalk.md` §3); whether the 1.8 dB high-frequency loss of bs2b's mono sum should be compensated (Meier's tonal control does).
