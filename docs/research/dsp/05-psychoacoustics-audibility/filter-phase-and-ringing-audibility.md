# Reconstruction filters: is pre-ringing, phase, steepness or length audible?

**Summary.** Below their transition band, two linear-phase filters with flat passbands are the same filter: a
32,767-tap and a 601-tap 8x interpolator differ by -105 to -112 dB below 20 kHz (computed here). Everything that
distinguishes a long sharp filter from a short one lives in 20-24 kHz (for 44.1k input), and the ringing under discussion is a 20-22 kHz tone whose level, a few ms before a full-scale click, is 50-80 dB below the click and below any
measured threshold at that frequency. Real 44.1k files already carry the mastering filter's ringing, which a
playback filter can only pass on (non-apodizing), replace (apodizing) or move later in time (minimum phase). Phase
distortion is audible only at group-delay deviations of roughly 0.5-2 ms with impulsive test signals, a figure measured
from 0.5 to 12 kHz and, by one laboratory (NHK, 1983-86), near low-pass cutoffs of 10-20 kHz (about 2 ms). A minimum-phase 44.1k filter stays
under 0.2 ms to 15 kHz; near its cutoff an ordinary one peaks at 0.4-0.9 ms, but a very steep one passes 2 ms, above 20.6-21.1 kHz only (§4). No controlled, independent listening test
of long against short reconstruction filters was found; the only controlled positives concern a steep filter
*inserted into a wide-band stream* against no filter (Jackson et al.; no comparison of lengths, no apodizing or minimum phase), and the one designer who reports a blind self-test (Putzeys)
found the *sharpest* filter most audible in a decimate-and-upsample round trip. The one in-band time-domain
artefact of a linear-phase filter is the pair of broadband echoes its passband ripple creates: -65 to -75 dB in common
equiripple DAC-chip filters, -116 dB in a 601-tap and -186 dB in a 32,767-tap Kaiser-windowed one. No test at such levels
exists, but the nearest measured thresholds (comb filtering, a click before a click) put the chip echoes some 45 dB below
detection (§6). A shorter filter does not move transients in the audio band: no fixed filter can, whatever its length (§6).

## Contents
1. Where the differences between filters physically are
2. Pre-ringing: computed levels, and what hearing would need (computed here)
3. Apodizing and minimum phase on real 44.1k files (computed here)
4. Phase and group-delay audibility: the literature
5. Listening tests that bear on reconstruction filters
6. Long against short filters: what is known
7. Designer and vendor claims, with the evidence for and against
8. Graded conclusions and how to test the rest

Topic `04-phase-time-domain-apodizing/` owns the filter design and time-domain mathematics, `02-fir-design-long-filters/`
the long-filter design; the [engineering page on windowed sincs](../../engineering/windowed-sinc.md) has a first pass at the pre-ringing literature (Lavry, Story, Dunn,
Melchior) that this file does not repeat.

---

## 1. Where the differences are (a, e)

A reconstruction (anti-image) filter for L-times oversampling of a 44.1 kHz stream has three regions: the passband
(0 to about 20 kHz), the transition band (about 20-24 kHz), and the stopband (images around multiples of 44.1 kHz).
If the input signal has no energy in the transition band, the filter's response there does nothing to it; a
linear-phase filter then acts on the music only through its passband ripple (amplitude) and its pure delay. Orban
made the same argument in 1999 and checked it by simulation (error signal more than 125 dB below full scale)
[orban1999]. Computed here (`scripts/preringing_audibility.py`, output `.out`): an impulse and a band-limited click
through a 32,767-tap Kaiser sinc (cutoff 21.025 kHz, transition about 0.1 kHz wide: a stand-in for the "very long"
class, not the exact sinc-Mx) and through a 601-tap one (transition 20-24 kHz, -6 dB at 22.05 kHz: the DAC-chip
class), aligned for their delays and low-passed ideally:

| band compared | LONG minus SHORT, energy re the in-band signal |
|---|---|
| below 16 kHz | -112.2 dB (impulse), -112.4 dB (click) |
| below 18 kHz | -109.6 / -109.9 dB |
| below 20 kHz | -105.3 / -105.7 dB |

So the audible-band output of a long and a short linear-phase filter is identical to 105-112 dB. The difference
between them is (i) how much of the 20-22.05 kHz band each passes and (ii) how much image energy above 22.05 kHz each
lets through (the short filter is only -6 dB at 22.05 kHz and -91 dB at 24.1 kHz). Both are inaudible directly for
nearly all adults (`hearing-limits-and-ultrasound.md` §2-3); (ii) matters indirectly through intermodulation
(`artefact-audibility.md` §2).

## 2. Pre-ringing: levels and audibility (computed here)

Peak |output| within ±0.11 ms of the stated time *before* the event (dB re the output peak):

| input / filter | -0.5 ms | -1 ms | -5 ms | -20 ms | pre-ring frequency |
|---|---|---|---|---|---|
| single full-scale sample / LONG (32,767 taps) | -34.4 | -41.5 | -57.0 | -79.7 | 21.0 kHz |
| single full-scale sample / SHORT (601 taps) | -43.3 | (none: the filter is 1.7 ms long) | - | - | 22.05 kHz |
| single sample / MIN (minimum-phase LONG) | none | none | none | none | - |

A single full-scale sample is the worst possible input: flat spectrum to 22.05 kHz, so the whole transition band is
excited. Audibility arithmetic (e): calibrate so a full-scale sine reaches 110 dB SPL (loud). The reconstructed
impulse peaks near full scale, so its pre-ring 1 ms early is a 21 kHz tone of about 110 + 3 - 41.5 ≈ 71 dB SPL peak
(about 68 dB SPL rms), lasting a few ms and rising toward the click; 5 ms early it is about 53 dB SPL. Ashihara's
free-field thresholds above 20 kHz were all above 75 dB SPL for 18-33-year-olds, and most adults over 35 cannot hear
21 kHz at any level (`hearing-limits-and-ultrasound.md` §2-3). Short tone bursts have *higher* thresholds than steady
tones (temporal integration). The pre-ring of the most extreme input through the longest filter is therefore below
threshold before it is masked by anything, for any listener in the published data, at a playback level of 110 dB SPL.
(f) Only the last 0.3-0.5 ms before the event reaches the 75-80 dB SPL region, and that part is common to *every*
band-limited reconstruction (see §3) and lies inside even the shortest backward-masking estimates (1-2 ms).

The pre-ring's content below 18 kHz is 70-85 dB below its total (column "part < 18 kHz" in the output), i.e. the
ringing really is a tone at the cutoff, not broadband pre-echo; codec pre-echo, by contrast, is broadband noise in
the most sensitive region, which is why the codec experience does not transfer (`temporal-resolution-and-masking.md`
§5).

## 3. Apodizing and minimum phase on real 44.1k files (computed here)

Real 44.1 kHz files do not contain single-sample impulses. The "CLICK" input is a 20 µs raised-cosine transient made
at 352.8 kHz and decimated to 44.1 kHz through a linear-phase mastering-style filter (cutoff 20.9 kHz): the ringing of
that filter is now *in the file*.

| playback filter on CLICK | magnitude at 18 / 19 / 20 / 20.9 kHz (dB) | -0.5 ms | -1 ms | -5 ms | -20 ms | pre-ring at |
|---|---|---|---|---|---|---|
| LONG (non-apodizing, cutoff 21.025 k) | 0 / 0 / 0 / ~0 | -35.0 | -42.3 | -59.1 | -116.5 | 20.9 kHz (the file's own) |
| SHORT (non-apodizing) | 0 / 0 / 0 / ~0 | -35.0 | -42.4 | -59.2 | -116.5 | 20.9 kHz (the file's own) |
| APOD-sharp (Kaiser, cutoff 20.4 k, 32,767 taps) | 0 / 0 / 0 / -160 | -35.0 | -41.9 | -57.2 | -80.0 | 20.4 kHz (its own) |
| APOD-medium (cutoff 20.0 k, 4,095 taps) | 0 / 0 / -6 / -130 | -34.6 | -42.7 | -102 | -212 | 20.0 kHz |
| APOD-gentle (cutoff 19.5 k, 1,301 taps) | 0 / -0.26 / -31 / -103 | -36.3 | -51.9 | -158 | -209 | 19.5 kHz |
| MIN (minimum-phase LONG) | 0 / 0 / 0 / ~0 | -58.5 | -59.7 | -70.5 | -148 | 20.9 kHz, mostly moved after the event |

What this shows (e):
1. **A non-apodizing playback filter, long or short, passes the file's ringing unchanged.** LONG and SHORT rows are the
   same to 0.1 dB. The "pre-ringing of the upsampler" on real 44.1 material is the mastering/ADC filter's, not the
   player's.
2. **Within about 1 ms of the event, all band-limited reconstructions look alike** (-35 dB at 0.5 ms, -42 dB at 1 ms):
   that is the shape of any signal band-limited near 20 kHz, not a filter artefact. Filters differ only in the
   low-level tail: -57 to -80 dB at 5-20 ms for a sharp transition, -100 dB and below for a transition of 1.5 kHz or
   more.
3. **Apodizing replaces the file's ringing with the player's.** A sharp apodizing filter does not shorten the
   ringing; it moves it to its own lower cutoff with its own length. Shortening the tail needs a wider transition,
   which here means giving up 19-20 kHz (APOD-gentle is -0.26 dB at 19 kHz and -31 dB at 20 kHz). For listeners whose
   hearing stops at 16-18 kHz that costs nothing audible; for a young listener at high level it is a measurable top-
   octave loss. This is the real trade the "apodizing" choice makes.
4. **Minimum phase does not remove the file's ringing; it delays it.** Its group delay at the band edge (3.5 ms at
   20.8 kHz relative to 1 kHz) moves the baked-in 20.9 kHz ring from before the transient to after it, cutting the
   pre-event level at 0.5 ms from -35 to -58.5 dB. That is the mechanism behind the claim that a minimum-phase
   upsampler "removes pre-ringing of the recording". It is correct as signal processing and costs phase distortion
   near the band edge (next section).

## 4. Phase and group-delay audibility: the literature

| study | stimulus, presentation | threshold found | read |
|---|---|---|---|
| Blauert and Laws 1978 (JASA 63) [blauert1978] | 25 µs pulses through second-order all-pass sections at 0.5-8 kHz, headphones | peak group delay 3.3 ms at 500 Hz, minimum 0.9 ms at 2 kHz, 1.9 ms at 8 kHz; a typical-transducer simulation dominated by a 7 kHz section detected at 1.1 ms; training lowered thresholds; measured real transducers "in most cases well below" threshold | abstract + via [moller2007] and [liski2021] |
| Lipshitz, Pocock and Vanderkooy 1982 (JAES 30) [lipshitz1982] | first- and second-order all-pass, 100 Hz-3 kHz, many signals | "even quite small midrange phase nonlinearities can be audible on suitably chosen signals"; "far greater on headphones than on loudspeakers"; on normal music or speech "not generally audible, although it was heard with 99% confidence on some recorded vocal material"; no present requirement for phase linearity in loudspeakers | abstract and conclusions (copy found 2026-12-21) + [moller2007] |
| Preis and Bloom 1984 (JAES 32) [preis1984] | minimum-phase anti-alias filters at 4 kHz and 15 kHz | at 15 kHz, cascades of up to four pairs of seventh-order elliptic filters produced no perceptible effect | abstract (French record) + search summary |
| Deer, Bloom and Preis 1985 (JAES 33) | 2 kHz second-order all-pass | about 2 ms | via [liski2021], [moller2007] |
| Møller, Minnaar, Olesen, Christensen, Plogsties 2007 (JAES 55) [moller2007] | all-pass sections 1-12 kHz, headphones, unfiltered reference always present | ringing ("pitchiness") audible with impulses when the decay time constant exceeds about 0.8 ms (peak group delay 1.6 ms), independent of frequency; with the sections **time-reversed (pure pre-ringing)** the threshold is lower, 0.6 ms (peak group delay 1.2 ms), and the difference is significant; "often masked with everyday sounds such as speech and music"; an all-pass in one ear only shifts the image when its low-frequency delay exceeds about 35 µs | full |
| Hoshino, Morita, Mizoguchi 1983 (NHK; the first form of the test) [nakayama1988] | nine low-passes, cutoffs 10, 12, 15 kHz × slopes 280, 560, 840 dB/oct, each against the same attenuation with flat group delay; pulse trains and tone bursts; 10 listeners | detection limit at a cutoff of 12-13 kHz for 560 dB/oct and about 15 kHz for 840 dB/oct; harder to detect as the cutoff nears the hearing limit | full account in a 1988 review (Japanese); level, transducer, ages and statistics not given |
| Hoshino and Takegahara 1986 (NHK; ICASSP, pp. 25-28) [hoshino1986] | low-pass group-delay distortion; per Liski at **10, 12, 15 and 20 kHz** against linear phase, square-wave pulse trains | "about **2 ms**, in the high frequency range" | abstract; the four frequencies and the stimulus only via [liski2021]; listeners, level and method unknown |
| Minnaar et al. 2002 [minnaar2002] | the earlier form of the Møller tests, same all-pass sections to 12 kHz | decay time constants of the same size (about 0.6-0.8 ms; peak group delay 1.2-1.5 ms) | full |
| Flanagan, Moore, Stone 2005 (JAES 53) [flanagan2005] | click-like signals, group delay changed around 1, 2, 4 kHz | about 1.6 ms on headphones at all three; only slightly higher on loudspeakers in a room | abstract + [liski2021], [gerhardsson2024] |
| Korhola and Karjalainen 2008-09 [korhola2008] | linear-phase crossovers at 0.1, 1 and 3 kHz with 0-0.5 ms between the drivers (so the pre-ringing does not cancel), HD 600 headphones, impairment scale; then loudspeakers with 5 people | headphones: at 3 kHz ringing clearly audible for FIR orders 1000-2000 even with 0.01-0.03 ms misalignment (panel size not stated in the text); loudspeakers: inaudible up to order 600 (square wave) and 900 (castanets) | full (thesis) |
| Gerhardsson 2024, Luleå bachelor thesis [gerhardsson2024] | tweeter band delayed by 0.25, 0.5, 1 ms at a 2 kHz crossover, loudspeakers, ABX, 13 students × 8 trials a condition | castanets: 8, 1 and 7 of 13 passed 7/8; full music mix: 0, 0 and 1 | full; see the note below |
| Liski, Mäkivirta, Välimäki 2021 (IEEE/ACM TASLP 29) [liski2021] | positive and negative group-delay peaks 0.5-4 kHz, ABX on headphones, unit impulse, pink impulse, synthetic hi-hat, castanets | smallest mean thresholds -0.56 ms (negative) and 0.64 ms (positive), pink impulse; **negative group-delay deviations are more audible than positive**; a hi-hat decaying 60 dB in 80 ms hides a positive deviation; castanets harder than synthetic signals | full (abstract, results) |

Reading (f): (1) The lowest measured group-delay thresholds are about 0.5-1 ms, with impulsive signals on headphones,
at every frequency tested, 0.5 to 12 kHz. (2) Negative group delay (energy arriving *earlier* at some frequencies, which is what
pre-ringing is) is detected at slightly smaller deviations than positive (Liski; Møller: 0.6 against 0.8 ms): a small,
real asymmetry in favour of the pre-echo worry. (3) Above 12 kHz there are two results: NHK's (about 2 ms, now from the abstract; the 1983 test from a
1988 review) and nothing heard from a cascade of 15 kHz elliptic filters (Preis and Bloom, abstract). (An earlier version of this file said no thresholds exist above 8 kHz: wrong.) (4) To 18 kHz the computed
minimum-phase deviation is below every measured threshold: 0.04 to 0.17 ms at 15 kHz, at most 0.45 ms at 18 kHz. Near the cutoff it depends on
the steepness; see the next paragraph.

**Our filters against the NHK limits (e, `scripts/group_delay_slopes.py`).** NHK's variable is the delay *peak at the cutoff*, set by the
slope in dB/octave, so reading our curve at 20 kHz only, as this file did, is the wrong comparison. Slope here is counted from the passband edge
(-0.1 dB) to -100 dB, the definition that fits Takegahara's own arithmetic [takegahara1983]. NHK gave two practical limits: 840 dB/oct for cutoffs of 15 kHz and
above (1983), and about 900 dB/oct in total for a 20 kHz PCM system (1985) [aes-tokyo85-report]. Analogue filters rebuilt at the reported
limits peak at 1.3-1.7 ms (elliptic) or 2.4-3.4 ms (Chebyshev), which brackets the 2 ms of 1986, so the figures hang together.

| minimum-phase version of | slope, dB/oct | deviation at 15 / 18 / 20 kHz, ms | peak at the cutoff (to -3 dB) | passes 2 ms above | against NHK |
|---|---|---|---|---|---|
| DAC-chip class, 20.0-24.1 kHz | 475 | 0.05 / 0.10 / 0.18 | 0.44 ms | never | inside |
| SHORT, 601 taps | 532 | 0.04 / 0.08 / 0.16 | 0.41 ms | never | inside |
| 20.0-22.05 kHz, 120 dB | 900 | 0.07 / 0.16 / 0.42 | 0.93 ms | never | at the slope limit, half the delay limit |
| apodizing gentle, 19.5 kHz | 936 | 0.09 / 0.28 / (stopband) | 0.92 ms | never | the same |
| C1, 12,207 taps | 2,500 | 0.13 / 0.31 / 0.74 | 4.2 ms at 21.5 kHz | 21.1 kHz | outside |
| LONG, 32,767 taps | 19,900 | 0.10 / 0.26 / 0.85 | 24 ms at 21.0 kHz | 20.6 kHz | far outside |

All linear-phase versions, the normal form of C1 and sinc-Mx, have 0 ms everywhere, so none of this concerns them.

(f) What follows. *Ordinary minimum-phase filters are fine*: about 5 times below 2 ms for chip-class ones, about 2 times for a 900 dB/oct one. *Very steep ones break NHK's
limit*, by 2 to 140 times. It does not help that detection had ended near a 15 kHz cutoff in 1983: that was at 840 dB/oct, and in the same test the
limiting cutoff rose with the slope (12-13 kHz at 560). What does help is where the excess lies: only above 20.2-21.1 kHz, where thresholds exceed
75 dB SPL and most adults hear nothing (`hearing-limits-and-ultrasound.md` §1-3). So it is probably inaudible because of the *frequency*, not because
the delay is small, and for a young listener at high level nobody has tested it. (Corrected: this file gave "a margin of about 2 at 20 kHz" for a minimum-phase 44.1k
filter. That is the LONG filter read at one frequency; at its cutoff there is no margin, and for ordinary filters it is larger.) For a minimum-phase option, a transition of
about 2 kHz (900 dB/oct or less) keeps the peak under 1 ms at no cost.

(5) *Gerhardsson's low figure is not a phase threshold* (e): delaying one half of a fourth-order Linkwitz-Riley crossover
at 2 kHz by 0.25 ms shifts it half a period there, so the two halves cancel and leave a deep notch at 2 kHz. At 0.5 and
1 ms they are back in phase at 2 kHz. That is a change of *magnitude*, and it explains the odd 8, 1, 7 pattern the
author could not. (6) *Korhola's result is the clearest evidence that linear-phase ringing can be heard at all*: it
needs a cutoff in the middle of the audio band (3 kHz) and thousands of taps, which is a crossover's or an equaliser's case,
not a reconstruction filter's at 20-22 kHz.

**Interchannel.** Møller's 35 µs lateralisation threshold for a one-ear all-pass is a reminder that *channel
mismatch* in phase is far more audible than common-mode phase: both channels must go through the same filter.

## 5. Listening tests that bear on reconstruction filters

What listeners prefer, blind and sighted, and more tests with counts: [`listeners-and-filters.md`](listeners-and-filters.md).

| test | what was compared | result | grade |
|---|---|---|---|
| Jackson, Capp, Stuart 2014, 2016 [jackson2014] [jackson2016] | 2014 (read in full): two steep linear-phase equiripple low-passes (21.6-22.05 kHz, 1629 taps; 23.5-24 kHz, 1496 taps, at 192 kHz) vs no filter, 192/24 string quartet | detected above chance by eight listeners with "minimal training" (61 %; 60-62.5 % in every condition); no difference between the two filters over all data, and the *shorter* one easier in three phrases picked afterwards. 2016: 56.9 % (via Reiss) | B- (in-house, unreplicated; see `hi-res-listening-evidence.md` §5) |
| Nittono 2020 [nittono2020] | 192 kHz noise bursts vs their 44.1 kHz round trip (includes the anti-alias filter's smearing of a sharp onset) | MMN not significant (one-tailed p = 0.094), Bayes factor near 1; ABX 52.6 % | B+ (preregistered; inconclusive, leaning null) |
| Ohwan and Nittono 2021 [ohwan2021] | 0.1 ms clicks, uncut vs a 22 kHz high cut (whose ringing before and after the click was the object of the study), 24 listeners | brainstem responses unchanged; not distinguished by ear; an 11 kHz cut was | B (null; the closest published test of band-edge ringing on a transient; abstract only) |
| Archimago 2015 [archimago2015-linmin] | SoX steep (99 % passband) linear vs minimum phase, 44.1 → 176.4 | no group preference | C |
| Putzeys (Purifi), reported in a 2026 interview [putzeys2026] | own decimate-to-44.1-and-upsample round trips of hi-res files, ABX/forced preference; earlier, Polyhymnia studio's comparison of DSD originals with versions through each of the designer's filters | "the very sharp filter I was so proud of was the most audible, and the bog-standard half-band filter was virtually transparent"; the super-sharp filter "took [Putzeys] a minute: 20 rounds, all correct"; at 44.1 kHz Putzeys "could never make the round trip completely inaudible", at 48 kHz "the problem all but disappears"; a slight roll-off just below 20 kHz was less audible than "the long ringing of an overly sharp filter" | D as evidence (self-administered, filters and data unpublished), but (c) from an engineer who designs to blind tests and reports a result against the designer's own earlier preference |
| Howard 2006, Stereophile "Ringing False" [stereophile-howard2006] [stereophile-atkinson2006] | seven 256-tap filters at 96 kHz derived from a 28th-order Butterworth at 21.3 kHz (flat to 20 kHz within 0.1 dB, response accurate to below -130 dB): linear phase, half phase, minimum phase, **maximum phase (all pre-ringing)** and three all-pass equivalents, applied to four 24/96 tracks; identities hidden but order fixed; two listeners (Atkinson, Rubinson; a third gave up) | "differences very hard to identify, if at all"; only the maximum-phase filter was described consistently by both ("wiry", sibilants forward, "thinner and a little harder"); author: energy smear "surprisingly reluctant to show its face" | D (two listeners, no trial statistics, fixed order) but the only test found that includes a pure pre-ringing filter |
| Kirollos 2023, Roon forum [roon-kirollos2023] | HQPlayer poly-sinc-gauss-xla (apodizing) vs -xl (not), 16/44.1 tracks with hundreds of "apodizing errors", PCM 705.6k and DSD256, foobar2000 ABX, headphones | could not pass ABX on either track or format; the difference file was audible only after about +20 dB gain | D (one listener, trial counts not given) |
| "pma" and "j_j", Audio Science Review, Sep-Oct 2026 [asr-72721] | linear-phase 20 kHz low-passes, one steeper than the other, ripple about 1e-4 dB, each **against the unfiltered 96/24 original** (not against each other); random file names, foobar2000 ABX, an identical file and a ±1 dB ripple file as controls | the two filters together 45/82 = 55 % (p = 0.22); one listener 16/20 on one of them, the other listener 6/16 on the same file; details below | C- (two listeners with scores, self-selected, unsupervised) |
| "amirm" 2014, Hydrogenaudio [ha-107124-o75] | a **maximum-phase** filtered music clip (all ringing before the event) against a reference; cutoff, rate and steepness not in the page read | 19/22, then 16/16 with a signed log | D (one listener, known for finding processing tells) |
| pkane 2022, ASR [asr-pkane2022] | 16k-tap vs 4M-tap linear-phase filters, cutoff 21.15 kHz, on a 24/44.1 track (DeltaWave) | null test, not listening: difference -124.4 dBFS RMS; transient differences under -112 dB and only above the cutoff; phase difference about 1e-7 degrees; the difference file posted for listening | (e)-type measurement; agrees with §1 |

**The 2026 forum test in detail (b, e; `scripts/asr72721_filter_abx.py`) [asr-72721].** One 96/24 music excerpt was filtered in software by "j_j", so there is no converter or level error between the files: they
subtract directly, and the organiser reports that for "cahadwlas" what is left lies well above 20 kHz. All filters have constant delay. Tap counts are not given; the response plots are images and were not read, so which file is
the steeper one is unknown here.

| file against the original | scores | together |
|---|---|---|
| bit-identical (negative control) | 11/16 | - |
| 20 kHz, ±1 dB ripple (positive control) | 38/48, 21/30, 16/16 | 75/94, p = 2e-9 |
| "cahadwlas", 20 kHz, clean | 16/20, 6/16 | 22/36, p = 0.12 |
| "drvabdeal", 20 kHz, clean | 15/30, 8/16 | 23/46, p = 0.56 |
| "rebkaldc", clean, second set | 11/16 | p = 0.11 |
| 11 kHz, sharp, clean | 10/12, 16/16 | 26/28, p = 2e-6 |

- The one positive (16/20, p = 0.006; 0.024 after correction for the four files tried) belongs to a listener aged 59 who puts their own limit at 14-15 kHz, expected intermodulation, and announced a repeat of 30 trials
  that was not posted by 16 December. The identical file scoring 11/16 shows what chance does at this size.
- *Not controlled:* who took part and who posted, sessions stopped at will, playback chain, output sample rate, intermodulation, age, and whether anybody looked at the files (one participant found the identical file by its checksum). The organiser
  says they heard only the ±1 dB file, but gives no scores for the others, and one more listener gave up on some files.
- *Power:* 16 trials find a true 60 % listener 17 % of the time, 36 trials 26 %.
- *An earlier 20 kHz "brickwall"* in the thread was not linear phase (a participant's plot shows several hundred degrees of shift below 20 kHz, ripple under 0.02 dB): 19/32 for that participant; the first listener reports 10/16, 10/16 and
  14/16 on what seems to be the same file. The pages describing it were not read.
- *What it shows (f):* clean 20 kHz cuts are at most hard to hear, while an 11 kHz cut and ±1 dB of ripple are easy. *What it does not show:* anything on length or slope (the filters were not compared with each other, and the
  difference between them, 22/36 against 23/46, is within chance: p = 0.22), on apodizing or on minimum against linear phase; and nothing on *reconstruction* of a 44.1k file, since the original held content above 20 kHz.

Two things in the Putzeys account deserve attention because they cut against the usual forum positions (f): (1)
the sharpest filter being *most* audible in a round trip is consistent with Jackson et al. (a steep 22 kHz filter
inserted into a wide-band stream is detectable, though that study compared it with no filter, not with a gentler one) and with the idea that a very narrow transition near 20-22 kHz does
*something* audible in some chains; (2) the method change (stop switching rapidly, use a new snippet each round,
record preference rather than identity) is the same move as Jackson's AX design, and both conflict with BS.1116-
style rapid switching. Neither is a test of *reconstruction* filters alone on 44.1k material, where the steep
filter has already been applied by the ADC/mastering stage. Possible mechanisms if the round-trip result is real:
intermodulation in the playback chain of the energy that a less steep filter leaves at 20-24 kHz, *or* (for the
sharp filter) the 20-22 kHz band removal itself for a young listener at level, *or* processing artefacts; none has
been isolated.

## 6. Long against short filters: what is known

- **No controlled, independent listening test comparing reconstruction filter *length* at fixed passband and phase
  was found** (searched: AES e-library titles via OpenAlex, Google-style web search, Archimago, ASR, Hydrogenaudio,
  Head-Fi, Roon/HQPlayer forums, Audiophile Style; 2026-12-21). The nearest is old and at the wrong cutoff: Lagadec and Stockham 1984 [lagadec-stockham1984]
  compared linear-phase low-passes with the same ripple and nearly the same bandwidth, 48 taps (roll-off over 2 kHz) against 8192 taps (over 4 Hz), at a cutoff **near 5 kHz**. The long one "produces a
  clearly ringing sound"; untrained listeners "easily detect, and strongly object to" steep filters at 5-12 kHz. Higher cutoffs "are less detectable", and "it cannot be stated yet
  whether sharp cutoffs (rather than gentle ones) can be detected by trained listeners above 15 kHz". Informal (no counts), but it says the same as Korhola: ringing is heard when it lies
  where hearing is good. Jackson 2014, now read in full, is not one either: its two filters
  differ by 0.7 ms in length and also in cutoff, and scored the same (294 of 480 each). Every claim that more taps sound better (Watts) or
  that shorter ringing sounds better (apodizing/"minimum ringing" advocates) rests on designers' own listening.
  The 2026 forum test (§5) had a steeper and a gentler filter at 20 kHz but tested each only against the original, with two listeners: no answer either.
- **What physics and §1-3 say (a/e):** at fixed passband and linear phase, length changes only the transition width
  and stopband depth, i.e. the 20-24 kHz response and image rejection, and with them the duration of the low-level
  20-22 kHz ringing. Below 20 kHz the outputs are identical to 105+ dB.
- **Independent null test (b/e):** a 16k-tap and a 4M-tap filter at 21.15 kHz differ by -124 dBFS RMS on music,
  differences only above the cutoff [asr-pkane2022]; the same result as §1 from another tool and another filter pair.
- **The "transient timing" claim (a, e; `scripts/transient_timing.py`, rewritten).** The claim is that a short filter
  makes transients come "a little too early, a little too late", differently from one to the next. *Theory:* below the
  source's Nyquist frequency the output of any fixed interpolator is H(f)·X(f). H does not depend on where the transient
  falls between samples, so in the audio band nothing can move from one transient to the next, with a good filter or a bad
  one. Only the images above 22.05 kHz depend on the position. *Computation:* 200 asymmetric transients at random positions
  between samples, compared with the exact waveform:

  | interpolator (44.1k to 8x) | timing scatter below 20 kHz | scatter of the peak of the full-band waveform (max) | error below 20 kHz |
  |---|---|---|---|
  | LONG, 32,767 taps | < 0.00001 ps | 6 ps (19 ps) | -184 dB |
  | SHORT, 601 taps | < 0.00001 ps | 46 ns (65 ns) | -120 dB |
  | a deliberately poor 97-tap filter | < 0.00001 ps | 4.0 µs (8.3 µs) | -51 dB |
  | linear interpolation | < 0.00001 ps | 5.9 µs (11 µs) | -39 dB |
  | zero-order hold | < 0.00001 ps | 7.7 µs (28 µs) | -23 dB |

  (f) So the designer's description is literally true of the *picture* on an oscilloscope, where the images shift the peak:
  by microseconds for very crude interpolators and by 46 ns for an ordinary 601-tap filter, 150 times less than the best
  interaural threshold (6.9 µs [thavam2019]). It is not true of anything below 22 kHz. (Corrected: the first version of this
  test used symmetric clicks placed exactly on the output grid, so its "0.000 ps" could not have come out otherwise, and its
  full-band figure, 2.5-3.1 ns, was too small.)
- **Passband ripple, not length or ringing, sets the one broadband time-domain error (a, b, e).** A passband ripple
  1 + d·cos(2πfτ) is a pair of echoes of size d/2 at ±τ (Wheeler 1939); the pre-echo is a *broadband* copy of the
  transient, not band-edge ringing, so it is the one filter artefact that falls inside the audible band. Dunn 1998
  tabulated real converter filters: echoes from -51 to -118 dB at ±0.3-0.8 ms, and asked for an audibility
  threshold test [dunn1998]; Lagadec and Stockham 1984 (now read in full [lagadec-stockham1984]) found echoes of about -32 dB at ±40 ms, outside backward masking,
  "very perceptible to a majority of untrained listeners" on a 400 Hz tone burst; no listener count, level or method is given. The filter was a 512-band
  noise-reduction filter bank with **±0.5 dB** ripple, not a converter filter. (Corrected: ±0.2 dB, as Dunn quotes it, is their figure for typical
  converter filters, with echoes "in the order of -40 dB".) They then designed for ripple below 0.001 dB, which they say removes the problem (no listening result reported); Purifi 2026 measured a
  current DAC chip's sharp filter (±0.005 dB) at -73 dB, 0.58 ms early, another DAC at -114 dB, and the same DAC's
  *apodizing* setting 28 dB worse than its linear-phase one [purifi2026-preecho] (c/b: vendor measurement, method
  published, probe files downloadable). Computed here (`scripts/passband_ripple_echoes.py`): an equiripple 225-tap
  filter at 88.2k with 0.006 dB peak-to-peak ripple gives -75.5 dB echoes at ±1.26 ms (the rule "echo = ripple level
  - 6 dB" holds); a 601-tap equiripple 8x filter -104.5 dB at ±0.82 ms; the Kaiser-windowed 601-tap SHORT -116 dB at
  0.85 ms; the 32,767-tap LONG -186 dB at 46 ms. (Corrected: this file gave -124.9 and -143.6 dB. The
  second was leakage of the measuring pulse itself; topic 04 found the same independently, with a probe that is exactly zero
  above the band: `04-phase-time-domain-apodizing/passband-ripple-echoes.md`.) The level is set by the *window and the
  length*. Length: with the window held fixed, topic 04 found that beyond about 2,400 taps each doubling
  lowers the echo by 6 dB (Kaiser), 12 dB (Lanczos) or 18 dB (Hann)
  (`04-phase-time-domain-apodizing/scripts/echo_length.py`). Of the roughly 70 dB
  between SHORT and LONG, 27-32 dB comes from length and 37-42 dB from the window, depending on which is changed first. The
  length also sets when the echo arrives: at about half the filter's length. (Corrected: an earlier version said the window
  alone sets the level.) The two topics' scripts were written separately and agree
  within 4 dB everywhere. Windowed-sinc designs have passband ripple about equal to
  their stopband ripple, so their echoes sit at or below the stopband level; equiripple designs that trade passband ripple for stopband depth are the
  ones with -65 to -75 dB echoes.
- **Can such an echo be heard? Not measured at these levels, but bounded (b, e; `scripts/pre_echo_bound.py`).** There are
  two ways to hear it, and both have been measured with much larger echoes.
  *As coloration* (the ripple in the spectrum): Brunner, Maempel and Weinzierl 2007 [brunner2007] added one echo at
  0.1-15 ms, three-interval forced choice, 36 audio students and staff in three groups of 12, headphones. Best mean
  threshold -18.2 dB (snare roll) and -13.2 dB (piano), both at 0.8 ms; best single listener -27 dB. That last echo makes
  0.38 dB peaks; a ±0.01 dB equiripple filter makes peaks 44 times smaller, Purifi's chip 98 times smaller. (Buchholz 2011
  [buchholz2011] adds that high frequencies contribute less than low ones. Amir et al. found 2.7 dB of ripple depth just
  noticeable in noise [amir2005-ripple].)
  *As an event before the transient*: Feth and O'Malley 1977 [feth1977], a click before a louder click: -12 dB at 1 ms, -22 dB
  at 1.5 ms, about -40 dB at 5 ms. A -66 dB echo at 1.24 ms is about 49 dB below that, a -75.5 dB one 58 dB below.
  *A direct test of ripple on music now exists, at a much higher level* [asr-72721]: a cosine ripple of 3 kHz period (echoes at ±0.33 ms). ±1 dB: 14/16; ±0.5 dB: 12/16, 12/16 and 27/40, together 51/72 = 71 % (p = 0.0003), but a fourth listener
  heard nothing at ±0.5 dB in some 20 trials and posted no score. ±0.5 dB is a pair of echoes at -30.6 dB, with the peaks of one echo at -24.5 dB: between Brunner's mean and best listener, so the two agree. The cue named was a
  louder bass (the ripple starts with a peak at 0 Hz), not a pre-echo. Below ±0.5 dB nobody posted a score; ±0.005 dB, as in the chip above, is 40 dB lower. Grade C.
  (f) So a chip filter's echo is most likely inaudible by a wide margin, and a windowed sinc's by a far wider one. What
  keeps this from being proof: the click data were taken at 45 dB sensation level (at high level Elliott's 60 dB of
  masking 1 ms before a 90 dB SPL noise implies a threshold near -30 dB, still 35 dB above the echo), the thresholds are
  for one echo and not a symmetric pair, and few listeners were tested. Echoes tens of milliseconds early, as in Lagadec
  and Stockham's case, lose the protection of masking: only a filter with fast ripple, hence a long equiripple design, can
  make those.
  The filters of Jackson 2014 are a case in between: ±0.025 dB equiripple, so echoes of about -58 dB at ±4 ms (rebuilt from the paper's
  specification, `scripts/jackson2014_check.py`), some 18 dB below the 5 ms click threshold. That is a much smaller margin than the 45-60 dB of the chip filters
  above, in the one controlled study where a filter was detected. Whether the two are connected is untested (f); it is one more reason to keep ripple out.
- **So the question "can long vs short be heard?" reduces to three testable sub-questions (f):** (i) is the
  20-22.05 kHz band (passed by the long filter, attenuated by the short) audible on the material, for the listener,
  at the level? (ii) do images above 22.05 kHz (left by a short filter) produce audible intermodulation in the DAC's
  analogue stage, amplifier and tweeter? (iii) is the long filter's low-level 20-21 kHz ringing tail (-57 dB at 5 ms
  for a full-scale impulse) audible? The evidence above says no to (iii) for all published listeners, no to (i) for
  adults above about 35 and "only at high level" for the young, and "depends on the chain, measurable" for (ii).

## 7. Designer and vendor claims

| who | claim (c) | evidence for | evidence against / what is missing |
|---|---|---|---|
| Rob Watts (Chord) [stereophile-dave2017] [hifinews-hugo2] [watts-pta2026] | "Digital audio's Achilles' heel is the timing of transients"; "Every time you increase the number of taps, you improve the perception of pitch, timbre gets better ... the localization of sounds get better"; a 100-tap filter is good in frequency but "not in the time domain"; the WTA window was tuned by "extensive listening tests" to approach an infinite sinc; it is "not just the tap length that matters"; high rates help by "improved timing of transients", not bandwidth | sighted listening by the designer; the mathematical fact that an infinite sinc is the exact interpolator of band-limited data | no blind data published; §1: below the transition band, filters of different length agree to 105+ dB; for band-limited input "transient timing" is already exact with any good linear-phase filter (`temporal-resolution-and-masking.md` §2); Watts also says that a 1M-tap filter made by stretching a normal design is not better (head-fi, secondary), which concedes that tap count alone is not the variable; in a 2026 interview: low-tap filters make transients "a little bit too early, a little bit too late" and they "modulate backwards and forwards" (00:27:59-00:28:16), "algorithms are far far more important than the number of taps" but with a given algorithm doubling taps gives "better sound quality" (00:30:38-00:31:08), Quartet 4M taps, Mojo 2 about 44k (00:33:31); computed here, the timing scatter in the audio band is zero for every filter, and 46 ns for a 601-tap filter on the full-band waveform, images included (§6) |
| Jussi Laako (Signalyst/HQPlayer) [laako-via-northernaudio] [roon-hqp-p138] | ringing is "baked into" 44.1/48k content by ADC decimation filters; apodizing filters replace it; a 1M-tap linear-phase filter at 705.6k "has almost a second of pre-ringing"; aim is a filter "as short as possible in the time domain ... while giving as good a frequency domain reconstruction as possible"; minimum phase removes pre-ringing at the cost of phase | §3 confirms the signal-processing claims exactly (baked-in ringing, apodizing replaces it, min-phase delays it) | no blind evidence offered that baked-in ringing or its replacement is audible; §2: the long pre-ring tail is 57-80 dB down at 5-20 ms; (note: HQPlayer's own sinc-M is a 1M-tap filter, so the designer offers both philosophies) |
| Bob Stuart / Peter Craven (Meridian, MQA) [melchior2019] [jackson2014] [stuart2004] [stuart-craven2019h] | conventional anti-alias and reconstruction filters "blur" the temporal structure; apodizing/leaky filters with short impulse responses reduce it; high rates help mostly by allowing short filters | Jackson et al.'s positive filter-insertion results (in-house); but the 2014 paper tested no apodizing, leaky, short or minimum-phase filter, and its authors wrote "we do not claim that our results support this hypothesis" of smearing [aesforum-9174]. The 2004 and 2019 papers add no test: 2004 rests on "experience" and "anecdotal evidence", 2019 says a 10 µs blur "should ensure transparency" and that listening tests "consistently show very positive results", with no design, count or score | conflict of interest; no independent replication; MQA's own blind comparison (Archimago 2017, community) null |
| Bruno Putzeys (Purifi) [putzeys2026] [purifi2026-preecho] | linear phase is most neutral; minimum phase is for latency; a very sharp filter is more audible than a half-band one; a slight roll-off below 20 kHz is less audible than long ringing ; the broadband pre-echo from passband ripple, not the band-edge ringing, is the overlooked artefact, so EigenDAC uses ±1.5e-7 dB ripple and accepts -0.1 dB at 20 kHz | own blind tests (unpublished data); the pre-echo mechanism is textbook (Wheeler, Dunn) and measured with a published probe | self-administered, single listener; Purifi itself says "nobody knows where the audibility threshold lies. Our claim is about the direction" |
| Keith Johnson and Michael Pflaumer (Pacific Microsonics, HDCD), AES 91st Conv. 1991, preprint 3208 [johnson-pflaumer1991] | the anti-alias + interpolation cascade "had a considerable effect on the sound" (paper snare drums, zinc cymbals, hardened piano); faster settling improved "resolution" but hurt timbre, so filters were chosen by content | long-term, level-matched A/B listening against analogue sources, designers listening | not blind as described; no trial data; vendor of the resulting encoder; settling claims untested since |
| Asahi Kasei (AKM), DAC chips [akm-meister] | the "short delay" filter exists because a prototype that had pre-echo and no post-echo sounded "outrageous"; the chip that followed made a customer say cymbals and toms had moved, which led to the short-delay slow roll-off version; Asian customers tend to prefer the symmetrical filters, Western ones the short-delay sharp one | listening by engineers and customers, not described as blind | no data; the regional preference is offered by AKM as a guess. It is the origin story of the filter menu in most DACs |
| Malcolm Story (dCS) 1997, Dan Lavry 2004 | (the [engineering page on windowed sincs](../../engineering/windowed-sinc.md)) energy dispersal vs "60 kHz suffices" | - | both expert statements, no listening test |

## 8. Graded conclusions and how to test

| statement | grade |
|---|---|
| Below the transition band, long and short linear-phase filters are identical (to 105+ dB) | (a)/(e) certain |
| A playback filter cannot remove the ringing in a 44.1k file; non-apodizing passes it, apodizing replaces it, minimum phase delays it | (e) certain |
| Pre-ringing of a 21 kHz cutoff filter on real music is below hearing threshold | (e) from measured thresholds; high confidence for adults, moderate for the most sensitive young listeners at very high level |
| Minimum-phase dispersion of a 44.1k filter is below measured group-delay thresholds | (b)+(e). To 18 kHz: high. At the cutoff: moderate for filters up to about 900 dB/oct (peak under 1 ms against 2 ms, one laboratory, abstract only); **false** for steeper ones (C1 and LONG made minimum-phase), whose excess lies above 20.6-21.1 kHz and is probably inaudible for that reason only |
| A steep (equiripple) filter *inserted* into wide-band playback can be told from no filter, slightly above chance | (b) one in-house group, one designer's anecdote; low-moderate |
| More taps (beyond what is needed for flat passband and deep stopband) improve transients, pitch, localisation | (c) only; no controlled test found. In band the outputs are identical (to 105+ dB), so an effect would have to come from 20-24 kHz, by one of the routes in §6 |
| Shorter ringing (apodizing/gentle) sounds better | (c)/(d) only; no controlled test found |
| A shorter linear-phase filter moves band-limited transients in time | refuted for the audio band, from theory (a) and by computation (e); certain. True only of the images above 22 kHz (46 ns at 601 taps) |
| Passband ripple creates broadband pre-echoes at -65 to -75 dB in common equiripple DAC-chip filters, far lower in long windowed-sinc designs | (a)+(b)+(e) certain |
| Those echoes are inaudible | (b)+(e), by extrapolation from comb-filter and click-pair thresholds, margin about 40-60 dB; high confidence, not directly tested |

The protocol for testing these at home is in `design-decisions-evidence-map.md` §3.
