# Examination of topic 12: the recording side

*A second pass over the topic, 2026-12-21/22. Section numbers refer to the corrected docs.*

**Result.** The topic is sound. Every script ran again and gave its saved numbers, the datasheet table was right in almost every cell (two filter models built on it were not, E13), and the
MQA account is well founded in the patents and the firmware. Three statements were too strong and are corrected: that a clean and a folded top band can never be told apart, that undecoded MQA leaks in
the way two files showed, and that the MQA marker is "certain". The mastering-converter table was read by eye and is now read by program. Four subjects were thin and have been extended.

## Contents
1. Claims that were wrong, unsupported or over-stated
2. The seven points pressed, and the answers
3. Missing or thin subjects
4. Literature that should have been cited
5. Numbers re-run
6. Agreement with other topics
7. What was changed, file by file
8. What is not settled
9. Limits of this examination

---

## 1. Claims that were wrong, unsupported or over-stated

| # | Where | It said | What is right | Evidence |
|---|---|---|---|---|
| E1 | README item 3, `spectral-forensics.md` §5-6, F8 | a clean and a folded top band cannot be told apart from the spectrum | A filter that folds nothing must be zero at 22.05 kHz and leaves a notch in the last hertz. The 200 Hz smoothing hid it. In simulation the test makes no error; clipping after conversion fills the notch, so only its presence proves something | `scripts/band_edge_notch.py` |
| E2 | README item 5, `mqa.md` §6.1 | undecoded MQA: folded content 14 dB down at 10 kHz ("one filter for both albums") | True of five encodes made in 2018. Two encodes from 2016 and 2017 fold like an ordinary gentle decimator (−10 to −12 dB at 20 kHz, below −23 dB at 12 kHz) | `scripts/mqa_pair_checks.py`, the decisive pair being one master encoded twice |
| E3 | `mqa.md` §6.1, §10 | the filter may follow the render index | It does not: indices 4, 6 and 8 go with the leaky response, 6 and 8 with the other. It goes with the encoder version | same, and `scripts/mqa_headers.py` |
| E4 | README item 7, `mqa.md` §4 | the 36-bit marker recognises MQA "with certainty", tested on one ordinary file | A lone 36-bit hit occurs by chance in about 0.3 % of ten-minute tracks. The rule is now two hits, or one 40-bit hit with a plausible header, tested on a library (§2.1) | `scripts/library_payload_scan.py` |
| E5 | `mqa.md` §4 and script | magic 0x11319207d in the text, 0xbe0498c88 in the script, unexplained | the same 36 bits in opposite order; the exact word, bit order and field list are now stated | `mqascan.c`, `mqa.rst` |
| E6 | `downsampling-and-mastering-src.md` §3.1 | Logic −9 dB at 21.5 kHz; readings ±1 dB, ±0.05 kHz | −11.9 dB; readings now ±0.1 dB (gentle slope) to ±0.3 dB (steep) | `scripts/digitise_src_plots.py` with three controls |
| E7 | `adc-and-decimation-chains.md` §3 | dashes for AK5397's two short filters and the CS5396 low-delay option; "≈ −6 dB" at fs/2 for both fast ES9822PRO filters | values filled in from the datasheets; the ES9822PRO low-ripple filter is −3 dB there | datasheets |
| E8 | same, §5 | at 176.4/192 kHz "most switch" to slow filters | many do; AK5394A and AK5397 keep a sharp half-band edge | datasheets |
| E9 | `round-trips-and-matched-inversion.md` §2 | matching "is worth 23 dB" | 23 dB against a long half-band before linear interpolation, 29 dB against the plain triangle pair, 0-20 kHz only, one model spectrum; mostly droop | saved output of `matched_pair.py` |
| E10 | `spectral-forensics.md` §4, README | prevalence of fake hi-res unknown, not counted | first count: 22 of 235 high-rate files of one library | `library_payload_scan.py` |
| E11 | `legacy-and-lossy-sources.md` §1 | codec corners taken from source code only | they are upper limits: MP3 at V2 and 192 kbit/s stopped at 16.0 and 17.75 kHz on the test music, not 18.5 and 18.6 | `scripts/codec_band_and_preecho.py` |
| E12 | README item 9, `legacy-and-lossy-sources.md` summary | pre-emphasis "up to +10.5 dB at 20 kHz" | +9.5 dB at 20 kHz; 10.5 dB is the asymptote | the doc's own table, §2.1 |
| E13 | `adc-and-decimation-chains.md` §4 | AK5578 slow filter −2.4 dB at 20 kHz and −6.0 at fs/2; sharp −2.8 at fs/2 | −5.8 and about −11 dB; sharp about −3.8. The models met two corners but not the −6 dB point the datasheet also prints. Missed in the first round of this examination, found when the AK5388A sheet was read | `scripts/adc_corner_fit.py`; RME's measured curve agrees |

## 2. The seven points pressed

### 2.1 The MQA measurement
- **Alignment and level.** The delay is the same at three places in every pair; gains agree within 0.04 dB except 2L-125 (+1.6 dB, another master, flagged in the text).
- **What "folded" is measured against**: the gain of the wanted content at the same output frequency. This is now said, with the warning that the ratio must tend to 0 dB at 22.05 kHz
  for any converter, so that only the 10-18 kHz figures carry information.
- **Is the DXD file the encoder's source?** For 2L-056 it explains 99.99 % of the layer up to 14 kHz, and the CD-rate file equally well.
- **Noise separated from folding?** Yes. Regressors shifted in time give −38 to −58 dB where the true ones give −24 to 0; two halves agree within 0.2 dB from 7 kHz; the gain holds on data not used for the fit. Below 5 kHz nothing is resolved.
- **Marker, false positives:** none in 1,223 ordinary files of one library, two MQA files found there, 27 of 27 known MQA files found. The bare 36-bit magic should give about 3.5 false hits in a scan of that size, which is why the rule matters.
- **What the files support:** what one label's encodes contain, and that the encoder did not always do the same. Not the share of the catalogue, not other labels, not audibility.
- **Design statements** (triangle rendering, legacy flattener, 1-95 % measure, 32 dB rule) were checked against the patent text and Rullgård's files and stand.

### 2.2 Mastering converters
Versions and settings are as the site states them. Saracon is corroborated by two uploads and by Tape Op quoting the maker; RX by iZotope's own manual; the others rest on one upload each, and the doc says so.

### 2.3 "A full top band does not reveal its origin"
Half wrong (E1), half confirmed: *which* folding filter was used is missed in 13-33 % of cases in a leave-one-out test, mastering converters included. In the library, none of 136 occupied files has the notch.

### 2.4 ADC doc
All rows compared with the datasheets; corrections in E7 and E8. An unconfirmed forum list (pages 1-11 of 23) names the chips of many professional converters (class (d)); five more datasheets were fetched to give those chips' filters. Weiss and Mytek manuals give no filter data. RME
prints curves; Ayre's moving-average filter is confirmed by an independent impulse capture. Nothing was found on Pacific Microsonics' filters beyond the patent.

### 2.5 Matched inversion
Conditions stated (E9). Joint design of the two filters dates from at least 1988 (Malvar and Staelin); MQA's pair has another goal. No method or measurement of "de-blurring" is public.

### 2.6 Thin subjects
See §3.

### 2.7 Topic 04's census
It shows how often the top-band question arises in one collection (about three tracks in four). It does not show who folded what, nor anything about other collections or years. The payload and hi-res parts of the same
experiment were run here (`spectral-forensics.md` §6.2). Pre-emphasis could not be counted: tags do not carry it.

## 3. Missing or thin subjects

| Subject | State found | Now |
|---|---|---|
| Controlled aliasing, undersampling | 63 lines, no computation, no primary source | rewritten: savings in taps and multiplications, CIC orders, bandpass sampling's price, alias cancellation, effects |
| Lossy codecs | corners from code; pre-echo in one sentence | 15 encodes measured for edge, error and pre-echo |
| Pre-emphasis | computation good, prevalence and detection absent | the two places of the flag, with a count of how often the usual one is empty |
| Mastering SRCs | plots by eye | digitised, with control |
| Fingerprinting | no error rates | leave-one-out rates, notch test |
| HDCD | good; not counted | 0 of 154 CDs in one library |
| Early digital, tape | short, mostly class (d) | **still thin**; a route to primary material was found and not followed to the end |

## 4. Literature that should have been cited

Now cited: Dunn, AES preprint 4734 (1998), which made the half-band criticism of ADC chips with a table 28 years ago; Crochiere and Rabiner (1981); Hogenauer (1981); Vaughan, Scott and White (1991); Malvar and Staelin (1988);
Painter and Spanias (2000); Stereophile's MQA measurements and interview (2016-2018) and its impulse captures of converters (2018).
Added 2026-12-22, when we obtained them: Stuart and Craven, AES 9178 (2014), and Story, JAES 52(3) (2004), both read in full. The first contradicts nothing measured here, but its alias
argument covers 192 → 96 kHz only, and the undecoded 44.1 kHz layers of 2018 do not all meet its rule (`mqa.md` §6.1). The second explains the chips' corners as a
specification (`adc-and-decimation-chains.md` §2) and says nothing on the units of B7.
Named from general knowledge and not read: Smith and Barnwell; Princen and Bradley (1986).

## 5. Numbers re-run

Identical to the saved output: `adc_filter_aliasing`, `analog_aaf_phase`, `bspline_hierarchy`, `clip_after_src`, `deemphasis`, `leaky_decimators`, `matched_pair`, `measure_downsampling`, `mqa_kernel_factors`,
`mqa_pair_measure` (both albums), `mqa_patent_filters`, `mqa_render_filters`, `real_music_band_edge`, `round_trips`. `forensics_demo` differs by 0.1 dB in the row with random dither. **No number failed to reproduce** (reproducing is not the same as being right: see E13).
`library_census.py` belongs to topic 04 and was not re-run; an independent count with other rules gave 83 % occupied against its 77 %.

## 6. Agreement with other topics

- **Topic 03** (examined) reports no contradiction in the decimation direction; none was found from this side.
- **Topic 04**: its proposal to match an apodizer to a blind fingerprint (Experiment B) stays unsupported for the choice between folding filters. The notch test gives it one usable class.
- **Topic 04's "20 % empty"** and the 10 % here are different definitions, not a contradiction (`spectral-forensics.md` §5.3).
- **Topic 01** owns the bandpass theorem and generalised sampling; the rewritten doc points there and does not repeat the proofs.
- Limit: of the examinations of topics 01, 03, 09 and 13, only headings and the lines naming this topic were read.

## 7. What was changed

| File | Change |
|---|---|
| `README.md` | items 1, 2, 3, 5, 7, 8, 9; open list; chain advice 1; table of docs |
| `mqa.md` | §1 and §3 the 2014 paper; §4 marker, false alarms, header table; §6.1 checks, five more encodes, the inventors' alias rule, 1× case, limits; §7 timing; §9-10 |
| `spectral-forensics.md` | §5.1-5.3 and §6.2 new; summary, §4, §6 corrected |
| `downsampling-and-mastering-src.md` | §3.1 table and reading method replaced; corroboration per product |
| `adc-and-decimation-chains.md` | §2 origin of the corners; §3 table cells, chip list, maker statements, Dunn; §5 |
| `controlled-aliasing-and-undersampling.md` | rewritten |
| `legacy-and-lossy-sources.md` | §1.1 new; §2 the flag |
| `round-trips-and-matched-inversion.md` | §2 conditions and literature |
| `ideas-and-open-questions.md`, `sources.md` | brought into line; X3 new |
| `scripts/` | eight new scripts with outputs |

## 8. What is not settled

1. Why MQA's undecoded layer differs between encodes: encoder version, or an operator's setting. Seven encodes, one label.
2. What dispersive filter separates a 1× MQA encode from the CD-rate file of the same recording.
3. How many occupied 44.1 kHz files are folded, and how many clean but processed afterwards (X3).
4. The ADC chips and filters of the Apogee AD-500, AD-1000 and PSX-100, Prism AD-1 and AD-2, and the Lavry, Weiss and Pacific Microsonics units; the analog filters of the PCM-1610 era.
5. Whether an HDCD decoder switches its filter.
6. Pyramix's default, from a single upload.
7. Whether any of this can be heard: topic 05.

## 9. Limits of this examination

The notch test was proved on computed spectra and one real decimation, not on files whose converter is known. The library is one person's; only totals were kept. The chip list is
users' work. The codec test used one piece of music and one generated attack. Papers marked "read in part" in `sources.md` were read for the passages used.
