# Intersample peaks in real music, in meters and in DACs: a 1,267-track library scan and the published surveys

**Summary.** Every FLAC file of a local library (1,267 tracks, 79 album folders, 95 h; CD-format, hi-res, vinyl rips and a group of
lossy-decoded downloads) was scanned for the ideal true peak (8× FFT interpolation + parabolic refinement), the BS.1770
4× meter's reading, loudness, clipping signatures and DC (computed here). **54 % of tracks have overs; 14 % exceed
+1 dB, 3.7 % +2 dB, the worst +4.8 dB** (house DJ mixes). Vinyl rips and 88.2k-192k masters almost never go over;
CD-format 2010s masters and lossy-decoded downloads go over most. The BS.1770 4× meter under-reads the ideal peak by >0.1
dB on 31 % of CD-rate tracks and by up to 1.1 dB, and called 19 over-full-scale tracks ≤ 0 dBTP. A fixed −3 dB leaves
1 % of tracks over; per-track gain from the scan leaves none and costs 0.44 dB on average (1.37 dB per album). With only 79 folders
the sampling error is large: 54 % is 42-64 % and 14 % is 4-24 % at 95 % (§1a). The published surveys
(Archimago 2025, 107k tracks; Mourgela 2024, 150k masters) agree in shape. DACs at 0 dBFS+ range from clipping at once
to +3.5 dB of designed headroom; chip datasheets are silent.

## Contents
1. Method and validation of the scan
2. Results by format, source, era and genre
3. What the overs look like: clipping signatures, loudness, PLR
4. The BS.1770 4× meter against the ideal peak
5. DACs at 0 dBFS+: measured and claimed
6. Level policies measured on the library
7. DC offsets
8. The published surveys, compared
9. Findings

---

## 1. Method and validation (e)

`scripts/library_truepeak_scan.py` streams each file through an ffmpeg pipe in 2^20-frame chunks (bounded memory), and
for each track computes: sample peak; the BS.1770-5 4× true-peak meter reading (its 48-tap polyphase filter, files
≤ 48 kHz only, where the standard defines it) [bs1770-5]; the **ideal true peak** by 8× periodic-sinc FFT interpolation on
65,536-sample blocks with 4,096-sample guards on both sides, restricted to blocks whose sample peak is within 6 dB of the track's (and
≥ −6 dBFS), with a parabolic refinement of the top point; counts of 8×-grid points and events above 0 dBFS; runs of ≥ 3
equal samples at the track's sample peak (the clip signature); BS.1770 integrated loudness (K-weighting designed at the
file's rate, 400 ms blocks, −70 and −10 LU gates); and DC. `scripts/library_scan_stats.py` aggregates it
(`library_scan_stats.out`; no path or title leaves the scratch TSV).

Validation:
- **Against a whole-signal reference:** on four synthetic clipped-noise signals of 2^20 to 1.5·2^20 samples the scanner
  agrees with a single 16× FFT interpolation of the whole signal to 0.001 dB, and gives the same result for chunks of
  2^20 and of 100,003 frames.
- **A fault found and corrected.** The first complete scan interpolated the last block of each 2^20-frame chunk without
  its right-hand guard, so the FFT's wrap-around made false peaks at chunk edges. It raised 33 of 1,243 tracks (median 0,
  worst 1.40 dB) and pushed 13 of them over 0 dBFS that are not. All figures here are from the corrected data: 625 tracks
  were scanned again in full, 587 rows were carried over after recomputing only the edge blocks
  (`scripts/library_scan_repair.py`, which on 64 tracks with both results caught all 23 wrong ones and kept none), and the 55
  whose peak could not be cleared that way were scanned again in full.
- **Against a published figure:** on the album Benchmark analysed, the track it names reads +0.800 dBFS ideal, matching
  the +0.8 dBFS Benchmark gives as its highest over [benchmark-isp]. (Counts are not comparable: Benchmark reports "1129
  intersample overs", 559 + 570 per channel, by a method it does not define.)
- **Refinement:** the refined peak exceeds the 8× grid maximum by median 0.001 dB, max 0.096 dB, so the 8× grid itself is
  within 0.1 dB; the ideal TP agrees with the linear-phase filters' actual output peaks to 0.04 dB on the excerpts of
  `intersample-peaks-theory.md` §6.2.
- **Coverage:** 1,267 files, all scanned (at least one has a damaged FLAC frame, which the decoder skips); 24 quiet tracks (sample peak below about −6 dBFS) have no ideal TP by design and
  are left out of the percentages (they cannot approach full scale on music; including them as "not over" lowers every
  share by ~2 %). Hi-res files' 8× scan runs at their own rate (β small: §2 shows their gap is tiny anyway).
- **Speed:** 45.8 h of audio in 2,415 s on 2 threads: **~68× real time**, i.e. a library of 1,000 one-hour albums in
  about 15 hours of background time on two cores.

### 1a. Independent validation, and how sure the headline numbers are (e)

**What the scanner is.** 8× oversampling by periodic-sinc (FFT zero-padding) interpolation of 65,536-sample cores with 4,096-sample
guards, then a parabola through the top three points. The interpolator has no pass-band error, so the only under-read is the grid's:
at most −20·log₁₀cos(πβ/16) = 0.139 dB for content to 20 kHz at 44.1k and 0.169 dB for content to Nyquist, before the parabola.

**Against signals whose true peak is known exactly** (`scripts/exam_truepeak_validation.py`):

| signal | exact | scanner error | BS.1770 4× meter error |
|---|---|---|---|
| 240 sums of aligned cosines, peak at a random position or exactly on a block or chunk edge, content to 5-21.9 kHz | any | −0.004 … +0.005 dB (grid alone: to −0.056) | −1.07 … +0.22 dB |
| tones at fs/4, fs/6, fs/8 sampled at their worst phase | +3.010, +1.249, +0.688 dB | 0.000 | — |
| worst-case ±1 sequences of the theory doc §2.2, 2 million samples | +6.58, +10.77, +13.59, +15.71 dB | 0.000 … −0.001 | −0.95 … −9.6 dB |
| the LP extremal for 20 kHz at 44.1k | +7.866 dB | 0.000 | −1.75 dB (reads +6.12) |

**Against two other programs on real tracks** (`scripts/exam_library_sample.py`): 48 tracks (40 random, the 8 highest; 3.7 hours, half of
them rows the repair had carried over) were scanned again. The stored values came back exactly. SoX at 16×, which shares no code with the scanner,
differs by −0.07 to +0.02 dB (median 0.000); the highest track reads +4.823 by SoX and +4.832 here. ffmpeg's `ebur128` true peak
differs by −0.59 to +0.07 dB (median −0.007), as expected of a 4×-class meter. **The repaired data are right.**

A faster scan with a proof is possible: `barstoolbluz/true-peak` (GPL-2.0, commit be13b1bd, specification read; https://github.com/barstoolbluz/true-peak) bounds the peak of its 1024× interpolator in a region by the largest sample plus 1.01 times
the largest second difference, and skips regions that cannot win. The bound is for that filter, not the ideal sinc.

**How far the percentages carry.** Tracks of one album are alike, so the 1,243 tracks are really 79 samples. Resampling folders gives
these 95 % intervals:

| figure | value | 95 % interval | without the 122 lossy-decoded tracks |
|---|---|---|---|
| tracks over 0 dBFS | 53.7 % | 42-64 % | 48.8 % |
| over +1 dB | 14.0 % | 4-24 % | 8.7 % |
| over +3 dB (what a fixed −3 dB leaves) | 1.0 % | 0-2.5 % | 0.9 % |
| mean cost of per-track gain | 0.44 dB | 0.23-0.65 dB | 0.34 dB |
| 99th percentile | +2.90 dB | +1.7 … +4.0 dB | |

The random 40 gave 52.5 % over 0 and 5 % over +1 dB, inside the intervals. So "about half the tracks go over, a few to a quarter of them by
more than 1 dB" is what this library supports; the decimals describe this library, not music at large. MP3 (392) and WAV (37)
files in it were not scanned.

## 2. Results by format, source, era and genre (e)

Ideal true peak per track (dBFS); shares of tracks over each level; n = 1,243.

| group | n | > 0 | > +0.5 | > +1 | > +2 | median | p99 | max |
|---|---|---|---|---|---|---|---|---|
| **all** | 1,243 | **53.7 %** | 26.0 % | **14.0 %** | 3.7 % | +0.03 | **+2.90** | **+4.83** |
| CD format 44.1k/16 | 851 | 58.8 % | 24.2 % | 11.2 % | 3.5 % | +0.08 | +3.21 | +4.83 |
| 44.1k/24 | 21 | 52.4 % | 23.8 % | 14.3 % | 0 | +0.01 | +1.42 | +1.43 |
| 48k/24 (mostly the lossy-decoded group) | 146 | 89.0 % | 76.0 % | 52.1 % | 11.0 % | +1.04 | +2.90 | +3.04 |
| 88.2k/24 | 22 | 4.5 % | 0 | 0 | 0 | −0.98 | +0.00 | +0.00 |
| 96k/24 | 154 | 8.4 % | 0.6 % | 0 | 0 | −1.08 | +0.40 | +0.86 |
| 176.4k/24 | 5 | 1 track | 0 | 0 | 0 | −0.49 | — | +0.23 |
| 192k/24 | 43 | 23.3 % | 0 | 0 | 0 | −0.55 | +0.05 | +0.05 |
| vinyl rips (folder name) | 53 | 1.9 % | 0 | 0 | 0 | −1.76 | −0.01 | +0.07 |
| hi-res (24-bit, any rate), not vinyl, not lossy-decoded | 217 | 21.2 % | 2.8 % | 1.4 % | 0 | −0.45 | +0.99 | +1.43 |
| **lossy-decoded group** (lossy audio decoded to 48k/24 FLAC) | 122 | **98.4 %** | 91.0 % | 62.3 % | 13.1 % | +1.17 | +2.96 | +3.04 |
| decade 1960s (date tag) | 29 | 0 | 0 | 0 | 0 | −1.79 | −0.09 | −0.09 |
| 1970s | 126 | 19.8 % | 2.4 % | 0 | 0 | −0.98 | +0.54 | +0.86 |
| 1980s | 25 | 36.0 % | 0 | 0 | 0 | −0.24 | +0.06 | +0.06 |
| 1990s | 144 | 36.8 % | 7.6 % | 0.7 % | 0 | −0.28 | +0.74 | +1.88 |
| 2000s | 104 | 48.1 % | 16.3 % | 1.9 % | 0 | −0.04 | +1.42 | +1.84 |
| **2010s** | 431 | **67.5 %** | 33.6 % | 20.0 % | 6.5 % | +0.21 | **+3.94** | +4.83 |
| 2020s | 240 | 45.4 % | 13.3 % | 2.9 % | 0.4 % | −0.08 | +1.54 | +2.25 |
| genre classical | 15 | 26.7 % | 6.7 % | 0 | 0 | −0.10 | +0.48 | +0.51 |
| jazz/blues | 146 | 41.1 % | 8.2 % | 0 | 0 | −0.18 | +0.73 | +0.86 |
| folk/country/bluegrass | 52 | 44.2 % | 17.3 % | 1.9 % | 0 | −0.17 | +1.35 | +1.84 |
| rock/metal | 240 | 20.0 % | 3.8 % | 0.8 % | 0 | −1.10 | +0.77 | +1.88 |
| pop | 113 | 66.4 % | 37.2 % | 8.0 % | 0 | +0.25 | +1.59 | +1.71 |
| hip-hop/R&B/soul | 59 | 52.5 % | 18.6 % | 5.1 % | 0 | +0.02 | +1.40 | +1.43 |
| **electronic/disco/dance** | 179 | **75.4 %** | 39.7 % | 31.8 % | **15.6 %** | +0.32 | **+4.41** | +4.83 |

Notes: the library is a small personal one (79 albums), so per-genre and per-decade cells with n < 30 are anecdotes; the
2010s cell is dominated by house and disco compilations (DJ mixes, two of them over an hour long), which carry all
tracks above +3.3 dB. The lossy-decoded group's overs are a decoder property: a lossy codec's reconstruction of a
limited master overshoots full scale (RG2's spec says the same of MP3 [rg2-spec]), and here the decoded 24-bit FLAC kept
those overshoots below the clip point in the *sample* values only, leaving the intersample ones (sample-to-ideal gap
median 1.04 dB at 48k/24 against 0.26 dB at 44.1k/16).

**Sample peak vs ideal:** the ideal exceeds the sample peak by median 0.20 dB, p99 2.99, max 4.84 dB (CD format: median
0.26, p99 3.52). At 88.2k-192k the median gap is ≤ 0.006 dB; the largest is 0.86 dB, at 96k (p99 0.55), and at 192k 0.05 dB. 43 % of tracks have a sample at
full scale (≥ −0.01 dBFS).

## 3. Clipping signatures, loudness and PLR (e)

- 20.5 % of tracks have ≥ 10 flat-topped runs (≥ 3 equal samples at the track peak), 15.5 % ≥ 100. Of the tracks with
  ≥ 10 runs, 92 % have ideal TP > 0; of those with none, 41 % still do (limiting without flat tops, or clipping
  below the final peak).
- Integrated loudness: median −11.7 LUFS (p10 −18.5, p90 −7.6, range −26.5 to −4.4); 65.5 % louder than −14 LUFS,
  28.4 % louder than −10.
- PLR (ideal TP − LUFS): median 11.8 dB (p10 8.4, p90 17.2).
- By decade (median LUFS / median PLR / share with ≥ 10 runs): 1960s −15.8 / 14.1 / 0 %; 1970s −17.8 / 16.5 / 11 %;
  1990s −16.0 / 15.1 / 9 %; 2000s −13.9 / 14.5 / 11 %; **2010s −10.8 / 11.1 / 19 %; 2020s −10.7 / 10.6 / 7.5 %** (the
  date tag is often the reissue date, so these cells mix original and remaster eras).
- The ideal-over-sample gap correlates with loudness (r = +0.54): louder masters lose more peak to the sample grid.

## 4. The BS.1770 4× meter against the ideal peak (e)

Files ≤ 48 kHz (n = 1,019); meter − ideal (negative = under-read):

| statistic | value |
|---|---|
| median | −0.043 dB |
| p5 / p1 / worst | −0.25 / −0.53 / **−1.12 dB** |
| p95 / worst over-read | +0.049 / +0.21 dB |
| under-read by > 0.1 / > 0.2 / > 0.3 dB | **31.2 % / 8.8 % / 3.4 %** of tracks |
| over-read by > 0.1 dB | 1.1 % |
| tracks over 0 dBFS (ideal) that the meter reads ≤ 0 dBTP | **19 of 642** |
| tracks the meter passes at ≤ −1.0 dBTP (the R128 / streaming ceiling) that are ideally above −1.0 | 3 of 140 (worst −0.905) |

The 4× grid cannot see a peak between its points (at most 0.69 dB for any signal), and its 48-tap filter's ripple and
band-edge droop add the rest and the small over-reads (`intersample-peaks-theory.md` §7); BS.1770 itself gives the grid
under-read, up to 0.688 dB, and recommends higher oversampling where more accuracy is needed (PAPER Part C §9.4 has the
standard's text and the filter's analysis; not repeated). **For a player's headroom decision the meter is not good
enough**; for loudness compliance at −1 dBTP its errors are covered by the 1 dB margin in all but 3 of 140 cases here.
Surveys measured with BS.1770 meters (Archimago's foobar2000 "True Peak Scanner" [archimago-2025], Mourgela's BS.1770
true peak [mourgela-2024]) therefore read their high percentiles ~0.05-0.3 dB low.

## 5. DACs at 0 dBFS+ (b, c)

| device or chip | behaviour on Nielsen-Lund test tones (+0.69 / +1.25 / +3.01 dBFS) | source |
|---|---|---|
| 7 CD players (1990s-2000) | THD+N from −59…−83 dB at 0 dBFS to −30…−37 (+0.69), −25…−31 (+1.25), −17…−21 dB (+3.0); one portable (Sony D50) −65 / −59 / −29 | [nl-2000 Table 1] (b) |
| Benchmark DAC1 | clips the +3.01 dBFS fs/4 tone ("Like most products on the market") | [benchmark-isp] (c) |
| Benchmark DAC2/DAC3 | "external interpolator that has 3.5 dB of headroom"; chips driven at −3.5 dB | [benchmark-isp] (c) |
| "every D/A chip and SRC chip that we have tested" | "has an intersample clipping problem" | [benchmark-isp] (c) |
| RME ADI-2 Pro FS | clean at +0.69 and +1.25; "about +2.1 dB extension" with the sharp filter, clips at +3.01 | [archimago-2018] (b) |
| Oppo UDP-205 | "no trouble reproducing a +3.01 dBFS" tone | [archimago-2018] (b) |
| TEAC UD-501 | clips all three test tones (odd harmonics) | [archimago-2018] (b) |
| MOTU UltraLite AVB, E-MU Tracker Pre (pro interfaces) | "no oversample clipping at all" on +3 dBFS fs/4 | [naganov-2017] (b, amateur) |
| ODAC (old revision), Benchmark DAC1 | clip; reducing analogue volume does not help ("the chip" clips first) | [naganov-2017] (b) |
| AK4499 datasheet | no statement on interpolator headroom or on inputs above 0 dBFS in PCM mode; the only warning is for DSD ("click noise may occur if the input signal exceeds 0dB") | [ak4499-ds, Note 21] (c) |
| ES9038PRO datasheet | no statement on interpolator headroom; volume and +18 dB gain path documented; "+18dB … output will be clipped if … larger than full scale" | [es9038pro-ds] (c) |

So headroom in the DAC is unknown unless measured (dsp-14 can test it with the same three tones through our chain at
1× rate), and **a player that upsamples to 705.6k/768k bypasses the chip's own 1× interpolator**: only the chip's
residual filters (×8/16 stages, dsp-08) see the signal, at β ≤ 0.06, where the remaining overshoot is ≤ 0.04 dB
(theory doc §4). With our upsampling, DAC headroom stops mattering as long as our output stays ≤ 0 dBFS (f).

## 6. Level policies, measured on the library (e)

Share of tracks whose output would exceed 0 dBFS through a linear-phase upsampler (ideal TP + gain > 0):

| policy | over | worst | cost |
|---|---|---|---|
| none (0 dB) | 53.7 % | +4.83 dB | — |
| fixed −1 dB | 14.0 % | +3.83 | 1 dB on every track |
| fixed −2 dB | 3.7 % | +2.83 | 2 dB |
| **fixed −3 dB** (HQPlayer's advice, Roon's starting point) | **1.0 %** | +1.83 | 3 dB |
| fixed −3.5 dB (Benchmark) | 0.6 % | +1.33 | 3.5 dB |
| fixed −4 dB | 0.2 % | +0.83 | 4 dB |
| fixed −6 dB | 0 | −1.17 | 6 dB |
| **per-track gain min(0, −0.1 − TP)** | **0** | −0.1 | 58 % of tracks attenuated; **mean 0.44 dB**, p99 3.0, max 4.9 dB |
| per-album gain (album's max TP) | 0 | −0.1 | 89 % attenuated; mean 1.37 dB |
| ReplayGain 2 track gain, pre-amp 0, clip prevention by **sample** peak (as specified) | 5.9 % | +0.54 | — |
| RG2, pre-amp 0, clip prevention by **ideal TP** | 0 | — | 7.5 % of tracks held below their RG gain |
| RG2, pre-amp +6 dB, by sample peak | **44.0 %** | +2.98 | — |
| RG2, pre-amp +6 dB, by ideal TP | 0 | — | 49.2 % held below their RG gain |
| Spotify-style (−14 LUFS; positive gain capped at TP −1 dB, negative gain uncapped) | 1.3 % | — | 67 % reach −14 LUFS |

The Spotify-style residual 1.3 % are tracks louder than −14 LUFS whose turn-down is smaller than their overs. Per-track
gain is the only policy here with no overs and a small average cost; it needs a scan, which §1 shows is cheap.

## 7. DC offsets (e)

Median −84.7 dBFS; p90 −58.7, p99 −42.0, max −33.4 dBFS (2.1 % of full scale, 0.19 dB of headroom); 11 % of tracks above
−60 dBFS, 0.6 % above −40. Vinyl rips: median −99.8, max −87.8 dBFS. Used in `chain-order.md` §2.

## 8. The published surveys, compared (b)

- **Archimago 2025** [archimago-2025]: ~107k stereo tracks from CD-resolution and some 16/48 downloads, scanned with a
  BS.1770-5 meter (foobar2000 True Peak Scanner 0.6.14). 99th percentiles by genre: classical +0.79, soundtracks +1.70,
  vocals +1.83, country +1.89, metal +2.03, rock +2.35, jazz/blues +2.42, pop +2.87, rap/hip-hop +3.08, electronica
  **+4.22 dBTP**; "only 39 % of these electronic tracks have true peaks at or below 0dB"; maximum +7.72 dBTP (a hardcore
  techno track); in rock 44 % above +0.1 dBTP; **7,000+ multichannel tracks: none above 0 dBTP, 99th percentile
  −0.44 dBTP** (Atmos/multichannel loudness targets). His recommendation: "+3dB … for DAC intersample overhead …
  remains fair", +4.25 dB for electronica.
- **Mourgela et al. 2024** [mourgela-2024]: 150,217 masters and 67,838 mixes uploaded to a mastering service; "79 % of
  mastered tracks exceed −14 LUFS"; true peaks of masters cluster "at or just below 0 dBTP"; 42.53 % of masters (68.58 %
  of mixes) have no clipping (counted as samples at 0 dBFS; > 10,000 such samples = major clipping); electronic stands out
  for clipping.
- **This library** agrees in shape: electronic highest (p99 +4.41 here vs +4.22), classical and jazz lowest (+0.48 /
  +0.73 here vs +0.79 / +2.42), rock lower here (+0.77 vs +2.35: this library's rock is mostly 1960s-70s and vinyl rips),
  and an overall p99 near +3 dB, which is where the +3 dB rule of thumb (Archimago, HQPlayer, Roon) comes from. Our values
  are ideal peaks; Archimago's 4× meter would read ~0.05-0.3 dB lower at the same percentile (§4).
- **Hydrogenaudio's survey thread** (topic 98753): one user's scan of 6,486 tracks (lossy and FLAC, an eclectic private collection) gives 52.6 % over 0 dBFS, 17.8 % over +1 dB, 0.9 % over +3 dB and a maximum of +5.75 dB
  [ha-98753] (d; sums ours), close to this library's 54, 14, 1 % and +4.8 dB. These are the corrected figures of December 2015; the poster withdrew his 2013 scan and the first rescan (6,528 tracks, maximum +9.54 dB) for a leftover gain setting.

## 9. Findings

1. **Overs are the normal case for modern CD-format and lossy-decoded material** (54 % of all tracks, 68 % of 2010s
   tracks, 98 % of the lossy-decoded group) and small for vinyl rips and hi-res masters (≤ 3 % above +0.5 dB).
2. **The tail is long**: p99 +2.9 dB, max +4.8 dB here; +7.7 dB in Archimago's 107k tracks. No fixed headroom both costs
   little and covers it: −3 dB leaves 1 %, −6 dB covers this library but not Archimago's.
3. **Per-track gain from an ideal-TP scan is exact and costs on average 0.44 dB** (1.37 dB if one gain is kept per album), against 3 dB for the fixed rule; the
   scan runs at ~68× real time on two cores. This holds for a linear-phase chain; stages that change phase need the scan
   run through them (theory doc §6.3).
4. **The BS.1770 4× meter is not a headroom tool**: 31 % of CD-rate tracks under-read by > 0.1 dB, worst 1.1 dB.
5. **ReplayGain's sample-peak clip prevention fails** on 6 % of tracks at pre-amp 0 and 44 % at +6 dB; using the ideal TP
   instead fixes it at no cost to the other tracks.
6. With upsampling to 705.6k the DAC chip's own interpolator headroom no longer matters; our output limit does.
