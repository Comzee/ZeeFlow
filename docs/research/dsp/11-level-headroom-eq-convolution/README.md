# 11: Level, headroom, EQ and convolution around the resampler

An upsampling player rebuilds the waveform between a recording's samples, and that waveform can be higher than any of the
samples. More than half of the tracks in the library scanned here do that. If the player sends integers to a DAC, those
peaks must be given room or they are clipped. Everything else a player does to the level meets the same limit: volume,
loudness normalisation, equalisers, room correction, crossfeed, crossovers, DC blocking. This topic covers how large the
peaks can be (proved), how large they are in real music (measured on 1,267 tracks), what each safety policy costs, how to
build the EQ and correction stages so that they are accurate at 705.6/768 kHz, and in what order to run everything. It
extends the engineering notes Part C (volume laws, ramps, the exact limiter), which stays the reference for those.

Evidence classes in the docs: (a) established theory, (b) measured, (c) vendor or designer claim, (d) forum, (e) computed
or derived here, (f) our judgement. Sources are in [`sources.md`](sources.md), what could not be reached in [still to read](../still-to-read.md), scripts and
their outputs in `scripts/`. The topic has been examined: what was wrong, and what was changed, is in
[examination.md](examination.md).

## The ten things to know

1. **The largest possible intersample peak has a known value, far below the bound usually quoted.** For samples within ±1 and
   content up to 20 kHz it is +7.87 dB at 44.1k, +6.46 at 48k, +2.1 at 88.2k, +0.5 at 192k. The value is exact, in closed
   form, wherever 1/(1−β) is whole, and known to within 0.05 dB at the other audio rates. Published results are upper bounds: the usual 1/cos(πβ/2) gives +16.7 dB at 44.1k
   (sharp only when the rate is a whole multiple of twice the bandwidth), Wunder's 2003 dissertation +13.1, a 2016 paper by Wunder and Afrasiabi-Gorgani +7.92. (a, e) → [intersample-peaks-theory.md](intersample-peaks-theory.md) §2
2. **On music, a linear-phase filter needs the headroom of the ideal waveform and no more, whatever its length.** Two Kaiser designs of 4,125 and 12,207
   taps agree with it to 0.04 dB on real tracks, though their worst case for an adversarial input is +9.0 and +10.5 dB. (e) → theory §6
3. **Changing phase costs headroom, and in the bass it costs a lot.** Over 320 tracks a minimum-phase upsampling filter raises the
   peak by +0.3 dB in the median and +2.4 dB at the 99th percentile. A textbook 80 Hz crossover, which changes no
   magnitude, raises it by +2.6 dB in the median and up to +6.3 dB; sending the bands to separate DAC channels saves almost nothing (+2.25 dB). (e) → theory §6.3
4. **About half of the tracks go over full scale**: 54 % here, 14 % by more than 1 dB, 1 % by more than 3 dB, the worst +4.8 dB.
   The library is 79 albums, so the first two are 42-64 % and 4-24 % at 95 %. The scanner was checked against signals of exactly
   known peak (within 0.005 dB) and a second program (within 0.07 dB). A published survey of 107,000 tracks has the same shape and a maximum of
   +7.7 dB. (e, b) → [intersample-peaks-measured.md](intersample-peaks-measured.md) §1a, §2, §8
5. **A gain per track, set from a true-peak scan, is the only policy that removes every over and costs little**: 0.44 dB on
   average (1.37 dB with one gain per album), against 3 dB on every track for the usual fixed rule, which still leaves 1 %
   over. The scan runs at about 68 times real time. (e) → measured §6
6. **The peaks most tools store are not good enough for that.** ReplayGain 2 uses the sample peak: with a +6 dB pre-amp its clip
   prevention leaves 44 % of tracks over. The standard BS.1770 meter reads more than 0.1 dB low on 31 % of tracks and up to
   1.1 dB low. (e) → measured §4, §6; theory §7
7. **If something must be cut, cut at the output rate, and a rare small over is best simply clipped there.** Clipping at 44.1k
   leaves inharmonic products at −30 dB and does not even remove the overs. On 33 real masters a hard clip at the output rate made less in-band
   error than a look-ahead limiter every time (median −79 against −60 dB); a soft clip was worse than both (−54 dB). Which is
   less *audible* is not known. (e) → [limiting-and-clipping.md](limiting-and-clipping.md) §3-3a
8. **At 24 bits, digital volume loses nothing to word length.** The quantiser sits at −157 dBFS in the audio band at
   705.6k, 22-30 dB under the best DACs. What volume costs is distance to the DAC's analogue noise, so the gain after
   the DAC is what to set well. (e) → [volume-loudness-normalisation.md](volume-loudness-normalisation.md) §1-2
9. **Run parametric EQ after the upsampler, in double precision.** At 44.1k a standard biquad is up to 4.2 dB wrong at 20 kHz; at
   705.6k ≤ 0.012 dB (≤ 0.022 for a 12 dB boost), so the special designs that fix it are not needed. A 32-bit direct form there is a lottery: a +6 dB bell at 25-35 Hz comes out anywhere from −5 to +12 dB, or unstable. Even the
   state-variable filter, as usually published, drops to −67 dBFS of error on loud bass in 32 bits; two rearranged forms hold −117. In 64 bits every form is safe. (e) →
   [iir-eq-design-and-numerics.md](iir-eq-design-and-numerics.md) §2-4
10. **Room correction can help, and can hurt.** In the one published blind test of products, three of five beat no correction, one made no difference, one was
    much worse. Correct below about 200-300 Hz; above that a room curve mixes sounds the ear separates. Full inversion of a room
    rings audibly even at the microphone, and cancels little above 100 Hz one seat away. Convolve at the source rate: 705.6k
    costs about 20 times more. One trap: libbs2b, the crossfeed library Roon uses, silently falls back to 44.1k coefficients above 384 kHz. (b, e) →
    [convolution-and-correction.md](convolution-and-correction.md) §1-2, §6; [crossfeed-matrix-bass-management.md](crossfeed-matrix-bass-management.md) §2

## Settled / contested / open

**Settled**
- Clipped, limited and lossy-decoded masters exceed full scale between samples; many DACs distort on them, a few have
  2 to 3.5 dB of room (Nielsen and Lund 2000; later bench tests).
- At 705.6/768k a sample is a true peak to 0.04 dB, so a limiter or clip there sees everything.
- Linear stages in double precision can run in any order; limiter, clip and quantiser come last, and dither once.
- The largest possible peak for a given band limit, and the filter that attains it.
- Bilinear cramping, its published fixes, and why direct forms fail at very low f₀/fs.
- A room response is not minimum phase and changes with position, so it cannot be inverted exactly.
- A graphic EQ whose sliders are copied into bells is 4-9 dB off; solving for the gains brings it under 1 dB.
- Above about 8 kHz a headphone's response differs between ears by 3-5 dB SD, so narrow corrections there do not transfer.

**Contested**
- Whether clipped intersample peaks are audible: two small blind tests, one positive (one listener, a vendor), one null.
- Whether listeners prefer crossfeed or virtual loudspeakers to plain stereo: for music most tests say no, even for one individually measured, head-tracked system; one small test
  says yes for crossfeed ([binaural-and-crosstalk.md](binaural-and-crosstalk.md) §3).
- Which headphone target is best: in-room-like curves beat diffuse field in every test read, but the leading ones tie, and about a third of listeners want another bass level.
- Album or track gain for shuffled playlists: standards say track, the one blind test (38 listeners) says album, 71 %.
- How much absolute polarity matters: audible in every blind test read, but only just (58-61 % correct) on music.
- Digital against analogue volume: the vendor argument against digital volume is about 16-bit words, not 24-bit ones.

**Open**
- What our own filters, EQ and any correction do to each track's peak: needs the scan run through the real chain.
- Which is less audible on a hot master at equal error, a limiter's gain movement or a clip at 705.6k.
- Whether mixed-phase room correction beats minimum phase to listeners: no controlled test was found that we could read.
- What our DACs do at 1x with inputs above full scale; chip datasheets do not say.
- Whether the pre-ringing of linear-phase EQ below 300 Hz is audible on music, and whether anyone prefers dynamic EQ or crosstalk cancellation with finished stereo: no controlled test found.

## What this means for our chain (ranked)

1. **Scan the library once and set the gain per track, or per album in album mode**: gain = min(user gain, −0.1 dB − true
   peak). Use the ideal 8x scan for linear-phase filters. For a minimum-phase filter allow 2.5 dB more or scan through it.
2. **Put every stage that changes phase in the bass inside the scan**: crossovers, room correction, DC blocking. No small
   fixed margin covers them. For boosts, subtracting the EQ's maximum gain was always enough here but took 3.6 dB too much
   on the median track.
3. **Keep a counted safety stage at the output rate.** With item 1 it should almost never act; for such rare overs a plain clip there makes the smallest error. Use
   the exact look-ahead limiter for material that is often over (unscanned tracks, user boosts).
4. **Never clip, or apply gain in saturating arithmetic, before the upsampler.**
5. **Run EQ, de-emphasis and delay at the output rate; convolution, matrix and crossfeed at the source rate.** Use double
   precision in any structure; if a 32-bit path is ever needed, the increment state-variable form. Recompute crossfeed coefficients for the real rate if it ever moves.
6. **De-emphasise flagged CDs in the player.** Above 48 kHz the DAC chips read have no de-emphasis filter, so a flagged disc
   plays 9.5 dB bright at 20 kHz. None of the 35 CUE sheets in the library carries the flag.
7. **Leave the DAC's own volume at 0 dB** and set the analogue gain so that normal listening is at −5 to −25 dB digital.

The full order of stages, with a reason for each position, is in [chain-order.md](chain-order.md) §1.

## Corrections made while finishing this topic

- The first library scan had a fault that made false peaks at chunk edges in 33 of 1,243 tracks (up to 1.4 dB). All library
  figures were recomputed. One earlier statement, that a 96k album had 1.1-1.5 dB overs, was only the fault and is gone.
- "Minimum phase adds 1 to 2.2 dB" came from three tracks of one album. The figure over 320 random tracks is in item 3 above.
- The engineering notes Part C §9.4 expects peaks "up to about +2.5 dB TP routinely". Measured here, 3.7 % of tracks exceed +2 dB.

- The examination proved the peak bound, withdrew the "minimum-L1 interpolator" idea (it is solved, and gains nothing), corrected the 32-bit
  state-variable claim, and turned the limiter-or-clip advice round for rare overs. Full list: [examination.md](examination.md).

## The deep docs

| doc | what is in it | who should read it |
|---|---|---|
| [intersample-peaks-theory.md](intersample-peaks-theory.md) | the peak bound with its proof, the filter that attains it, headroom per filter, the effect of phase, meter errors | anyone setting headroom or designing a filter |
| [intersample-peaks-measured.md](intersample-peaks-measured.md) | the library scan by format, era and genre; meters; DACs above full scale; what each policy leaves over | anyone choosing a level policy |
| [limiting-and-clipping.md](limiting-and-clipping.md) | limiter, soft clip, hard clip and gain compared on tones and real masters; published limiter designs; what players do | engine work on the safety stage |
| [volume-loudness-normalisation.md](volume-loudness-normalisation.md) | digital, analogue and reference volume; how loudness is measured; ReplayGain, R128, Spotify; album or track; clip prevention; loudness compensation | volume and library features |
| [iir-eq-design-and-numerics.md](iir-eq-design-and-numerics.md) | biquad design errors and fixes; eleven structures in 32 and 64 bits; de-emphasis; RIAA | anyone implementing EQ |
| [dynamic-eq.md](dynamic-eq.md) | EQ bands that follow the level: structures, clicks and stability, distortion and aliasing of the detector, a real implementation, evidence | anyone tempted to build one |
| [graphic-and-linear-phase-eq.md](graphic-and-linear-phase-eq.md) | graphic EQ that hits its sliders, recomputed at 705.6k; FIR length in the bass; how long linear-phase EQ rings beforehand, and what is audible | EQ features, choice of phase |
| [headphone-correction.md](headphone-correction.md) | targets and the blind tests behind them; what ear simulators cannot show; how much to correct by frequency; AutoEq from its code | headphone EQ features |
| [binaural-and-crosstalk.md](binaural-and-crosstalk.md) | virtual loudspeakers over headphones and crosstalk cancellation from speakers: design, cost in level, robustness, listening tests | matrix and headphone features |
| [convolution-and-correction.md](convolution-and-correction.md) | whether room correction helps, what to correct, methods and tools; filter headroom; which rate to convolve at; engines compared | convolution features |
| [crossfeed-matrix-bass-management.md](crossfeed-matrix-bass-management.md) | crossfeed designs, the libbs2b rate limit, listening tests, matrixing, crossovers, delay | headphone and multichannel features |
| [chain-order.md](chain-order.md) | the recommended order of stages; DC, measured; polarity and its audibility; where dither goes | everyone, first |
| [examination.md](examination.md) | findings, corrections and what stays unsettled | anyone who relies on a number here |
| [open-questions-and-ideas.md](open-questions-and-ideas.md) | ideas ranked by value with a test for each; what was checked and set aside | planning |

Neighbouring topics: dither and shapers `../06-dither-noise-shaping/`, filter design `../02-fir-design-long-filters/`, numerics
and partitioned convolution `../10-numerics-realtime-implementation/`, audibility `../05-psychoacoustics-audibility/`, DSD
volume `../07-delta-sigma-dsd/`.
