# Open questions and ideas: level, headroom, EQ and convolution

**Summary.** The ideas ranked by what they buy our chain, each with what it would take to test it. The first three
are cheap and change behaviour: a per-track true-peak guard computed through the configured chain (no limiter action
and no fixed −3 dB on most tracks), EQ at the output rate in a structure that survives 705.6 kHz, and crossfeed that does
not silently break above 384 kHz. The rest are research questions with a computation or a listening test attached.
Every item points to the doc where the evidence is.

## Contents
1. Ideas, ranked
2. Open questions that a computation can settle
3. Open questions that need a listening test or a capture
4. Things checked and set aside

---

## 1. Ideas, ranked (f)

| # | idea | what it buys | how to test | evidence |
|---|---|---|---|---|
| 1 | **Per-track (and per-album) true-peak guard**: scan once, store ideal TP and loudness per track, album and filter configuration; gain = min(user gain, RG gain if on, −0.1 dB − TP) | removes overs with no limiter action; average cost 0.44 dB instead of a fixed 3 dB | done on this library (`intersample-peaks-measured.md` §6); remaining: run the scan through the actual polyphase filter (idea 2) | measured §6, theory §8 |
| 2 | **Scan through the real chain**: compute TP with our own upsampler (and EQ/convolution) instead of the ideal interpolator | exact guard where the ideal peak is wrong: minimum-phase filters (median +0.3, p99 +2.1 to +2.4 dB), crossovers and room correction (an 80 Hz crossover's phase alone: median +2.3 to +2.6, max +6.3 dB); and it returns ~3.6 dB on the median track with a +6 dB bass EQ | the scanner's interp8 swapped for the engine's filter at 16×; ~16× the interpolation cost of the FFT scan, still faster than real time on 2 cores (estimate) | theory §6.3, `convolution-and-correction.md` §5 |
| 3 | **EQ, de-emphasis, RIAA and DC blocking at 705.6k in double** | no cramping (≤ 0.012 dB) and exact first-order de-emphasis, at negligible cost | already computed; needs implementing with a unit test against the analogue prototype | `iir-eq-design-and-numerics.md` §2-4, §6 |
| 4 | **Crossfeed with the rate cap lifted** (or at the source rate) | correct crossfeed at 705.6k/768k | bs2b formulas at any rate: table row 2 of the crossfeed doc; a unit test on group delay at 100 Hz (≈ 260 µs) | `crossfeed-matrix-bass-management.md` §2 |
| 5 | **A counted safety stage at the output rate**: a plain clip for rare small overs, the exact look-ahead limiter for material that is often over | catches unscanned content and anything idea 2 does not cover | PAPER §9.7 design; count actions per track and show them | `limiting-and-clipping.md` §3a, §4, §7 |
| 6 | *(withdrawn, see §4: minimum-L1 interpolator)* | | | theory §3 |
| 7 | **Pre-emphasis handling**: read CUE `FLAGS PRE` and the ripper's tags; apply matched-z de-emphasis at the output rate | correct playback of pre-emphasised CDs at high output rates, where the DAC chip's de-emphasis does not apply | scan the library's CUE files for the flag (cheap) | `iir-eq-design-and-numerics.md` §6 |
| 8 | **Report each stage's worst-case gain** (Σ\|m\| for matrices, max\|H\| for EQ and FIR) in the UI | the user sees where the headroom goes | arithmetic | crossfeed doc §5, convolution doc §5 |

**What is already out there** (searched). *Idea 1* is not new in kind: Roon caps positive gain by an analysed true peak [roon-guide], Spotify does the same
[spotify-loudness], foobar2000's True Peak Scanner stores one [foo-truepeak], and HQPlayer 5.8 analyses the library (dsp-09 §11). All of those use a meter-type
peak of the *file*. *Idea 2*, the peak of the file after the user's own filter, EQ and crossover, is done by one public player: `androxylo/audiophile_player` (GPL-3.0, commit 839aaa87, in the tree by 2026-11-28, code read) runs each track through the user's exact chain at unity gain, stores the peak per track and chain, and sets a fixed gain from it (https://github.com/androxylo/audiophile_player). So the idea is good but not new; it needs nothing but compute, and it goes stale with every setting change.
*Idea 5*: oversampled detection is in a 1993 patent, a corrective second pass in a current plug-in (`limiting-and-clipping.md` §4a).

## 2. Open questions a computation can settle

1. **How much does a mixed-phase room correction raise the peaks of limited masters?** Same excerpts and method as theory
   §6.2, with a published room-correction IR (a DRC-FIR sample, for example). The bass all-pass result (median +2.3, up to +6.3 dB) is the better guide than the
   minimum-phase low-pass.
2. **The per-phase gap** between the ideal peak and a specific filter's output on music: ≤ 0.04 dB on three tracks (theory §6.2); a library-wide check is idea 2.
3. **Declipping** (HQPlayer's "clipped/limited peak recovery", dsp-09 §11): 20 % of tracks here have ≥ 10 flat-topped
   runs (measured §3). A declipper raises the true peak further; how much headroom does it need, and what does it do to
   the scan? Computable on the clipped tracks with a published declipping algorithm.

## 3. Open questions needing a listening test or a capture

1. **Limiter gain modulation vs output-rate clipping** at matched in-band error on hot masters (dsp-05's method).
2. **Audibility of minimum-phase EQ pre-/post-ringing vs linear-phase pre-ringing** for typical headphone EQ (dsp-05).
3. **HQPlayer's limiter**: a capture of PCM output on a +3 dBTP tone followed by a quiet one shows whether its gain recovers during a play (dsp-14).
4. **Where Roon and HQPlayer place crossfeed relative to their upsampler** (a hard-panned tone captured at 705.6k shows
   whether the bs2b fallback applies).
5. **DAC headroom at 1×**: the Nielsen-Lund tones through a DAC at its native rate (dsp-14), to
   know what happens when a user turns the upsampling off.

## 4. Checked and set aside

- **A minimum-L1 interpolator** (former idea 6): solved. The filter with a straight-line transition attains the lowest possible worst case and rejects every image (theory §3). Finite-length versions by linear
  programming beat a Kaiser window by ≤ 1 dB, against an adversarial signal only. Neighbouring work: METEOR (Steiglitz, Parks and Kaiser 1992) designs FIR filters by linear programming under limits on the frequency response [meteor-1992],
  and step or L1 limits are linear constraints of the same kind. Non-negative kernels, the only ones that never overshoot, are at least 6 dB down from 11 kHz up if they remove the images (topic 04 `ringing-and-gibbs.md`).
- **A two-rate limiter**: works (≤ 0.0005 dB over with a 1 ms window) but is no cleaner than one at the output rate and runs the upsampler twice (`limiting-and-clipping.md` §4).
- **K(β) in closed form**: known at β = 1 − 1/T and 1/r, bracketed to 0.043 dB elsewhere (theory §2.2).
- **A larger fixed headroom** (−6 dB): covers this library but costs 6 dB on every track and still fails Archimago's
  +7.7 dB outlier; per-track gain dominates it (measured §6).
- **Soft clipping or ADAA at the source rate as a safety stage**: aliasing (clip) or a 16.7 dB loss at 20 kHz (ADAA's
  two-point average) (`limiting-and-clipping.md` §3, §5).
- **Nyquist-matched EQ designs (Orfanidis, Vicanek, Massberg) for our chain**: they fix a problem that disappears when EQ
  runs at the output rate (`iir-eq-design-and-numerics.md` §2).
- **A BS.1770 4× meter for the headroom decision**: under-reads too often (measured §4).
