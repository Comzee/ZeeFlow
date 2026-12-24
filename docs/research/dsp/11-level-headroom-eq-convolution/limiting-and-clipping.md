# Safety stages after oversampling: fixed headroom, per-track gain, limiters, soft and hard clipping

**Summary.** Every policy that keeps a hot master inside full scale either changes level (a gain, fixed or per track),
modulates level (a limiter) or adds distortion (a clip). Computed here on tones and a clipped-noise master upsampled to
705.6k: clipping at the source rate aliases (a 7 kHz tone 1.25 dB over: inharmonic products −30 dB in band) and does
nothing for intersample overs; the same clip at 705.6k leaves −78 to −82 dB in band, a soft clip −109 to −121 dB; a
look-ahead limiter at 705.6k is a pure gain change on steady tones (−115 to −147 dB), but **on 33 real masters that go over it made more
in-band error than a hard clip at the output rate every time** (median −60 against −79 dB); a gain set from the track's measured
true peak adds no error at all. A limiter may run at the source rate if it detects at the output rate: the overs left are ≤ 0.0005 dB. Extends the engineering notes Part C §9.6-9.9 (limiter construction, clip vs limit, order of operations).

## Contents
1. The policies and what each costs
2. Aliasing of a memoryless nonlinearity, and why the output rate is cleaner
3. Computed comparison (tones, hot master), and on real masters (§3a)
4. Look-ahead limiter design notes beyond PAPER §9.7; the two-rate limiter; published designs
5. Soft clipping and antiderivative antialiasing
6. What players do (HQPlayer, Roon, CamillaDSP, ReplayGain players, JRiver)
7. Recommended policy for our chain
8. Open questions

---

## 1. The policies (f, with the arithmetic of PAPER §9.6-9.8)

| policy | in-band error | level cost | guarantee |
|---|---|---|---|
| fixed attenuation (−3 to −6 dB) | none | always, on every track | none against overs above the margin |
| per-track (or per-album) gain from a true-peak scan | none | only on tracks that need it | exact if the scan uses the playback filter |
| look-ahead limiter at the output rate | gain modulation while active | brief, local | exact (PAPER §9.7 proof) |
| soft clip at the output rate | distortion of the peaks only | none | exact if its ceiling ≤ 1 |
| hard clip at the output rate | distortion of the peaks only | none | exact |
| hard clip at the source rate | aliased distortion; leaves overs | none | none after upsampling |

## 2. Aliasing of a memoryless nonlinearity (a)

A memoryless nonlinearity y = f(x) applied to a band-limited x of bandwidth B produces, for a polynomial of degree k,
components up to k·B; a hard clip is not polynomial and its products decay slowly (the clipped waveform has
discontinuous slope, so its spectrum falls as 1/f² from the "corner" frequency). Sampled at fs, every product above
fs/2 folds back. At 44.1k the third harmonic of a 7 kHz tone (21 kHz) is still in the top octave, the fifth (35 kHz) folds
to 9.1 kHz, the seventh (49 kHz) to 4.9 kHz: inharmonic tones well inside the band. At 705.6k the fold-back starts above
352.8 kHz, so a clip there aliases only its 50th-and-higher harmonics of a 7 kHz tone into the band; what remains in band is
the harmonics that were in band anyway (for a 997 Hz tone, all of them). Nielsen and Lund measured the same thing in
hardware: CD players clipping +0.69/+1.25/+3.0 dBFS tones went from THD+N −59 to −83 dB at 0 dBFS to −30 to −36 dB at
+0.69 dBFS and −17 to −21 dB at +3 dBFS (six of seven players, 20 Hz-80 kHz; the portable Sony D50 held −65 / −59 / −29 dB)
[nl-2000 Table 1], and Benchmark notes the
products of an overloaded interpolator are "not harmonically related" to the tone and lie "between 5 kHz and 22 kHz"
[benchmark-isp] (c).

## 3. Computed comparison (e)

`scripts/limiting_clipping.py`, `limiting_clipping.out`. Source 44.1k, upsampled ×16 by a 4,125-tap linear-phase Kaiser
(20.0 → 22.05 kHz, 180 dB). Error = 20 Hz-20 kHz content of (output − g·reference), g the least-squares gain, so a pure
level change counts as no error; "inharmonic" excludes the tone's harmonics. Tone amplitudes put the true peak 1.25 or
3 dB above full scale (as after an EQ boost or a ReplayGain pre-amp). Limiter: PAPER §9.7's moving-minimum + two box
filters, threshold −0.01 dBFS, window 1 or 5 ms; "duty" = share of output samples with gain below 0.9999.

| signal | 1 clip @44.1k | 2 ADAA clip @44.1k | 3 clip @705.6k | 4 soft clip @705.6k | 5 limiter 1 ms | 5b limiter 5 ms | 6 −3.5 dB fixed |
|---|---|---|---|---|---|---|---|
| 7,001 Hz, TP +1.25 dB | **−29.9** (inharmonic), peak still +0.97 dBFS | −45.0, peak +0.03 | −81.6 | −120.7 | −114.9 | −135.9 | none |
| 7,001 Hz, TP +3.0 dB | −29.2, peak +0.86 | −39.9, peak +0.54 | −77.6 | −108.8 | −114.9 | −135.9 | none |
| 997 Hz, TP +3.0 dB | −17.5 (harmonics; inharm. −51) | −17.6 | −17.5 (inharm. −101) | −17.6 | −114.3 | −147.2 | none |
| hot master (RMS −10, clipped, TP +2.18) | no change: overs stay at **+2.18 dBFS** | −8.6 (see §5) | −43.3 | −42.6 | −31.1 (duty 24 %) | −26.3 (duty 75 %) | none (−3.5 dB) |

Findings:
1. **A clip at the source rate is the worst choice**: on high-frequency content it aliases (−30 dB inharmonic at +1.25 dB),
   and because the upsampler rebuilds peaks between the clipped samples it leaves overs (+0.86 to +0.97 dBFS for the tones;
   on an already-clipped master it changes nothing and the +2.18 dB overs pass through). It is what a player gets by
   applying ReplayGain or EQ boost in integer or saturating arithmetic before the upsampler.
2. **The same clip at 705.6k is 50 dB cleaner on high-frequency content** (−78 to −82 dB) because its products land
   above 20 kHz or fold from above 352.8 kHz; on low-frequency content (997 Hz) any clip makes the same in-band harmonics
   (−17.5 dB), wherever it runs.
3. **A soft clip at 705.6k is 30-40 dB cleaner than a hard clip on tones** (−109 to −121 dB), at the cost of acting from
   −1 dB; on the noise-like master it equals the hard clip (−42.6 against −43.3 dB).
4. **The look-ahead limiter is a pure gain change on steady signals** (−115 dB at 1 ms, −136 to −147 dB at 5 ms: the
   residual is the one transition), **but on a densely clipped master its gain modulation is more in-band error than a
   705.6k clip** (−31 dB at 24 % duty, −26 dB at 75 % duty with the longer window), because the over events are many and
   brief and each one dips the gain for the whole window. Error energy is not perception: modulation of level is
   usually judged more benign than clipping products (f), but no controlled comparison was found (open question 8.1).
   The two blind tests of *clipped* intersample peaks that exist are small and split: one listener 61/100 (p = 0.018),
   21 students null (dsp-05 `artefact-audibility.md` §6).
5. **The only error-free policy is a gain**: fixed (−3.5 dB here; Benchmark's choice [benchmark-isp]) or per track.
   Fixed attenuation costs level on every track; per-track gain from a scan costs it only on the tracks that need it
   (`intersample-peaks-measured.md` §6 for how many).

### 3a. Limiter against clip on real masters (e)

The table's "hot master" is clipped noise. `scripts/exam_limiter.py` repeats the comparison on the loudest 10 s of 33 random 44.1k tracks whose
peaks go over full scale (threshold −0.01 dBFS, exact limiter linked across channels, error in 20 Hz-20 kHz after the best constant gain):

| stage at the output rate | median | p10 | p90 | worst | gain below 1 for (median) |
|---|---|---|---|---|---|
| **hard clip** | **−78.6 dB** | −94.7 | −57.0 | −46.1 | 0.015 % of samples over |
| soft clip (knee −1 dB) | −53.8 | −59.2 | −48.1 | −41.7 | acts below 0 dB too |
| limiter, 1 ms window | −59.6 | −71.7 | −41.3 | −30.5 | 1.2 % |
| limiter, 5 ms window | −55.6 | −67.9 | −37.3 | −26.5 | 4.9 % |
| limiter, 1 ms + 50 ms release | −49.5 | −61.6 | −34.4 | −23.0 | 47 % |

- The hard clip had the smaller error on all 33 excerpts; the medians are 19 dB apart. It touches a few samples; a limiter turns down everything within its
  window. A slower release, which sounds smoother, costs 10 dB more.
- **The soft clip's advantage on tones does not carry over to music.** It bends every peak above −1 dB, over or not, and ends 25 dB worse than the hard
  clip in the median.
- Error energy is not audibility. A clip's error is a click of a few output samples, a limiter's a brief dip in level; which is heard first is open (§8).
  For a **backstop that acts on 0.015 % of samples**, though, "a limiter because a clip is dirty" has no support in the numbers.

## 4. Look-ahead limiter design notes (beyond PAPER §9.7)

- **Exactness** comes from the moving minimum over the same window as the FIR smoother (PAPER's proof); any IIR
  release must sit before the smoother and only raise the gain more slowly, never above the minimum. Sanfilippo (IFC 2022) uses
  eight cascaded peak-holders and four cascaded one-pole smoothers, because a one-pole attack has a corner that adds distortion. An exponential never quite arrives:
  his overshoot is 0.003 dB in attack, up to 0.12 dB when release is only twice the attack, and he takes it off the level or clips it [sanfilippo-2022].
- **Window length** sets both latency and the modulation bandwidth: the gain dip of one event has a spectrum of width
  ~1/T (1 kHz for 1 ms); a longer window narrows the sidebands (−136 vs −115 dB on the tones) but stretches every dip
  (duty 24 % → 75 % on the hot master). For sparse overs, short windows plus a hold-and-release (x42-dpl-style auto hold on
  low frequencies, PAPER §9.7) are the usual compromise.
- **Detection must see the reconstructed signal**: at the output rate it does by construction (0.04 dB slack, theory
  doc §4); at the source rate a 4× BS.1770 detector misses 0.1-0.2 dB (PAPER §9.7 table).
- **A two-rate limiter** (detect at 705.6k, apply the gain at 44.1k before the upsampler) is **almost exact, not exact** (e,
  `scripts/exam_limiter.py`; 352.8k detection). The upsampler turns g·x into g·up(x) only while g·x stays inside its flat pass band; what the gain's
  sidebands push over the band edge is lost, and the peak comes back by that much:

  | window | peak over the threshold, master with content to 22.05 kHz | the same, low-passed below 20 kHz | after a second detect-and-correct pass |
  |---|---|---|---|
  | 0.25 ms | +0.024 dB | +0.007 dB | +0.0005 |
  | 0.5 ms | +0.003 | +0.001 | 0 |
  | **1 ms** | **+0.0005** | +0.0002 | 0 |
  | 5 ms | 0.0000 | 0.0000 | 0 |

  The in-band error equals the one-rate limiter's to 0.1 dB, so it buys no quality, and it needs the upsampler to run twice. It is worth having only where the last
  stage cannot be ours (a device that upsamples by itself, whose filter we know). *Correction:* this bullet used to say the design "is exact",
  while §8 listed the same question as open.
- **Channel linking**: one gain for all channels keeps the image; per-channel limiting shifts the image during
  action (PAPER §9.7, x42-dpl).
- **Interaction with the noise shaper**: the limiter and clip must precede the quantiser; a clip inside a high-order
  loop locks it up (dsp-06 `stability-overload-limit-cycles.md` §1-3). The limiter's threshold must leave
  ‖h_NTF‖₁·1.5 LSB of room (PAPER §9.9).

### 4a. Published limiter designs, and what is old (a, b, c)

- **The gain computer.** Giannoulis, Massberg and Reiss (JAES 2012) compare the ways to build a compressor: a feedback design cannot look ahead and
  "as a perfect limiter" would need infinite gain in its loop, so a limiter is feed-forward; the smoothing filter belongs after the gain computer, in the log
  domain; a *smooth, decoupled* attack and release gives the least distortion, a branching one an abrupt switch [giannoulis-2012]. That is about programme
  compression. For a safety stage the moving minimum plus FIR (PAPER §9.7) is better, because it meets the ceiling exactly.
- **Look-ahead with a peak-holding smoother** goes back to Mapes-Riordan and Leach (JAES 1988, cited only) and Hämäläinen (DAFx 2002), who filters the control
  signal with an order-statistics (moving-maximum) filter "to obtain smooth gain control without clipping" (abstract) [hamalainen-2002]. PAPER's construction is of this family.
- **Oversampled detection is old.** US patent 5,579,404 (filed 1993, Dolby) already says that "the samples themselves do not accurately represent
  the signal peak amplitude", up-samples the control path 4× with 17- and 9-tap filters, and applies the gain at the base rate [us5579404]: a two-rate limiter.
  Pro-L 2 detects true peaks in the input, then removes the overshoot its own fast limiting makes in a second stage; its makers say 4× oversampling with at least
  0.1 ms of look-ahead keeps intersample peaks "within a range of 0.1 dB" [fabfilter-tp] (c). So neither oversampled detection nor the second pass
  is a new idea; the figures above, and the exactness condition, are what is added here.
- **What a true-peak limiter cannot do:** know the filter that comes after it. It meets its ceiling for its own interpolator; a minimum-phase
  reconstruction filter or a crossover downstream raises the peaks again (theory doc §6.3). Only a stage at the output rate, or a scan through the chain, covers that.

## 5. Soft clipping and antiderivative antialiasing (a, e)

- **Soft clipping** replaces the corner of the clip by a smooth curve (here: linear to −1 dB, then a tanh knee to 1.0).
  Smoother corners make the products fall faster with frequency (this knee is continuous to its second derivative, so they decay as
  1/f⁴ against a hard clip's 1/f²), hence the 30-40 dB gain over a hard clip on the 7 kHz tones. On music it is worse (§3a). The price: it acts on every peak above the knee, including ones
  that were not over; with the knee at −1 dB it touched the 7 kHz tone's samples between −1 and 0 dB.
- **ADAA** (antiderivative antialiasing; Parker, Zavalishin & Le Bivic DAFx 2016; Bilbao, Esqueda, Parker & Välimäki,
  IEEE SPL 2017 [bilbao-2017]) replaces f(x[n]) by the mean of f over the straight line between x[n−1] and x[n]:
  y[n] = (F₁(x[n]) − F₁(x[n−1]))/(x[n] − x[n−1]), F₁ the antiderivative, which suppresses aliasing roughly like 2×
  oversampling at a cost of a half-sample delay and an ill-conditioned division when x[n] ≈ x[n−1] [bilbao-2017 §II-III].
  Computed here at 44.1k it improved the aliased error of the 7 kHz tones by 11-15 dB (−45/−40 against −30/−29 dB), but
  where no clipping happens it reduces to the two-point average y = (x[n] + x[n−1])/2, a low-pass with response
  cos(πf/fs): −1.25 dB at 7 kHz, −16.7 dB at 20 kHz. That linear loss is the −8.6 dB "error" on the broadband master. It
  is a tool for guitar distortion and synthesis, not for a transparent safety stage at the source rate; at 705.6k the
  half-sample average is −0.035 dB at 20 kHz and unnecessary anyway.

## 6. What players do (c, b)

- **HQPlayer:** no internal clipping in floating point; "the output has a soft-knee limiter to ensure output from
  HQPlayer doesn't exceed 0 dB"; a counter shows when the limiter acts; the author's advice is a volume low enough not to
  hit it, "usually −3 dB is enough" (dsp-09 `hqplayer-modulators-shapers-and-pipeline.md` §7). 5.8.0 added library
  analysis of true peak, RMS and loudness (same doc §11).
- **Roon:** manual "Headroom Management" (suggests −3 dB to start), a clipping indicator that fires on a single sample,
  and a list of causes that includes intersample overs and minimum-phase EQ/SRC [roon-kb-headroom]. No limiter is
  documented there. Its volume levelling does use a true peak: a positive gain that "would cause some part of a track to clip … is modified to avoid
  clipping. This reasoning uses the 'true peak' value captured during audio analysis" [roon-guide].
- **CamillaDSP:** a `Limiter` filter that is a hard or soft clip at a set level; volume with a 400 ms default ramp;
  processing in 64-bit float [camilladsp-readme].
- **ReplayGain 2 players:** clipping prevention either by a limiter or, for "the audiophile user [who] will not want any
  compression or limiting", by reducing the gain so that gain × stored peak ≤ 1; the stored peak is the maximum
  *sample* (or decoded-lossy sample), not a true peak [rg2-spec]. A player using RG2's peak for clip prevention before
  an upsampler therefore still clips intersample overs (`volume-loudness-normalisation.md` §4).
- **JRiver:** when a peak exceeds full scale, "Clip Protection will engage and turn the volume of all channels down"; its wiki recommends the 64-bit internal
  volume so that the attenuation serves as headroom for convolution and EQ [jriver-volume] (c). The release behaviour is not stated.

## 7. Recommended policy for our chain (f, from §3 and the theory doc)

1. **Per-track gain from a true-peak scan as the normal path**: scan once (the 8× FFT scan runs ~68× real time,
   `intersample-peaks-measured.md`), store ideal TP per track and album, and set the playback gain to
   min(user gain, −margin − TP) with margin 0.1 dB for linear-phase filters (they reproduce the ideal TP to ≤ 0.04 dB,
   theory doc §6.2) and ~2.5 dB extra for minimum-phase filters. EQ, crossovers and room correction belong inside the scan:
   a crossover's phase alone can add over 6 dB (theory doc §6.3).
   Album mode uses the album TP so tracks keep their relative levels.
2. **A counted safety net at the output rate**, threshold −0.01 dBFS. For the rare small over that item 1 lets through, a plain hard clip there is the smallest
   error (§3a). The exact look-ahead limiter (channel-linked, 1 ms window, no long release) is for material that is *often* over: unscanned tracks, user boosts. With item 1 it should act only on unscanned material, on
   EQ/convolution boosts not included in the scan, and on DSD-to-PCM content.
3. **No soft clip** (it touches peaks that were fine, §3a), and never a clip at the source rate.
4. All of it in double, before the dither and noise shaper (PAPER §9.9; dsp-06 for the shaper's own margin).

## 8. Open questions

1. Perceptual comparison of limiter gain modulation against 705.6k clipping on real hot masters at matched in-band error
   (dsp-05 owns the method; a short ABX on 3-4 tracks would settle it).
2. *Closed:* the two-rate limiter (§4): ≤ 0.0005 dB over with a 1 ms window, no quality gain.
3. Whether HQPlayer's limiter is a gain change or a static soft clip, and whether its gain recovers during a play: a capture of its output
   on a +3 dB TP tone followed by a quiet one through a linear filter would show it (a gain step that stays, against
   harmonics that stop).
