# Hearing limits that set the targets: threshold, upper frequency limit, ultrasound, dynamic range

**Summary.** The free-field threshold of a young normal ear is about -6 dB SPL at 3-4 kHz, 40 dB SPL at 16 kHz and
73 dB SPL at 18 kHz; above 20 kHz every measured threshold is above 75 dB SPL and at 24 kHz above 88 dB SPL, and
nobody in the controlled studies heard 30 kHz in air. The usable upper limit falls with age fast: only about half of
ears aged 21-30 respond to 20 kHz on an audiometer, under 10 % at 31-40. The "hypersonic effect" (brain responses to
inaudible >20 kHz content) rests on one group's pseudoreplicated statistics and partial, weak replications; the one
preregistered experiment nearby (Nittono 2020) tested something else, the automatic detection of a 22 kHz cut, and was
inconclusive rather than null. A TPDF-dithered 16-bit floor is inaudible for a median listener only up to a
full-scale level of about 105 dB SPL (computed here); 20 bits moves that to about 129 dB SPL, so 24-bit output keeps the digital floor below
hearing with a wide margin, and what it adds beyond that is linearity.

## Contents
1. The threshold in quiet (absolute threshold) and its numbers
2. The upper frequency limit and age
3. Air-conducted ultrasound: what has been measured above 20 kHz
4. The hypersonic effect: claims, studies, grades
5. Bone-conducted ultrasound
6. Dynamic range of hearing against 16, 20 and 24 bits (computed here)
7. How much music lives above 20 kHz
8. Level discrimination, and why tests match level to 0.1 dB
9. What this means for the chain

The engineering notes have the 24-bit TPDF floor figures ([dither](../../engineering/dither.md), [measurement](../../engineering/measurement-method.md)) and the A-weighting figure; they have no threshold data.

---

## 1. The threshold in quiet

The reference is ISO 389-7:2005, Table 1: the median free-field (frontal incidence, binaural) threshold of
otologically normal listeners aged 18-25, in dB SPL re 20 µPa; its values are taken from ISO 226 [iso389-7]:

| f (Hz) | 20 | 50 | 100 | 200 | 500 | 1000 | 2000 | 3000 | 4000 | 6000 | 8000 | 10000 | 12500 | 14000 | 16000 | 18000 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| T_f | 78.5 | 44.0 | 26.5 | 14.4 | 4.4 | 2.4 | -1.3 | -5.8 | -5.4 | 4.3 | 12.6 | 13.9 | 12.3 | 18.4 | 40.2 | 73.2 |

Footnote in the standard: the 18 kHz value comes from one laboratory only. Nothing is standardised above 18 kHz.
The minimum near 3-4 kHz is the ear-canal quarter-wave resonance; the steep rise above 14 kHz is middle-ear and
cochlear (Stuart's account: the highest-frequency auditory filter centres near 15 kHz with an estimated noise
bandwidth of about 3 kHz, and "middle-ear transmission loss seems to prevent the cochlea from being excited
efficiently above 20 kHz" [stuart-coding1998], designer's statement). The hearing-science literature disagrees on the
cause: Ruggero and Temchin compared audiograms with middle-ear transfer functions and argue that the middle ear by
itself does not set the upper limit in the species where the comparison is possible, and that the cochlea's own
frequency map does [ruggero2002] (abstract). The limit is the same either way; the reason is not settled.

**Spread between people (b).** The minimum audible field has a standard deviation of roughly 10 dB, and some
listeners reach -20 dB SPL at 4 kHz [stuart-coding1998, citing Dadson and King and Robinson]. A design target that
must hold for the most sensitive 1-2 % of listeners should therefore assume thresholds 15-20 dB below the median
table (f).

**Analytic approximation.** Terhardt's formula `T(f) = 3.64 (f/kHz)^-0.8 - 6.5 exp(-0.6 (f/kHz - 3.3)^2) + 1e-3 (f/kHz)^4`
dB SPL is what MPEG psychoacoustic models use; it is good below 10 kHz but gives 65.9 dB SPL at 16 kHz against ISO's
40.2 (e, computed), so it overstates the threshold above about 12 kHz and must not be used to argue about the
16-20 kHz region.

## 2. The upper frequency limit and age

Audiometric thresholds above 8 kHz ("extended high frequency", EHF) are measured in dB HL on special earphones; ISO
389-5 defines the reference only up to 16 kHz (HDA 200: 0 dB HL = 56 dB SPL in the coupler at 16 kHz) [iso389-5].
So "dB HL at 18-20 kHz" is device-defined, and response rates depend on the audiometer's maximum output.

**Wang et al. 2021** (Jinan, 162 healthy adults screened for noise and ototoxic exposure, HDA-200, 9-20 kHz)
[wang2021] - percentage of ears giving any response:

| age | 14 kHz | 16 kHz | 18 kHz | 20 kHz |
|---|---|---|---|---|
| 21-30 | 100 | 100 | 78.3 | 52.2 |
| 31-40 | 96 | 64 | 20.0 | 8.0 |
| 41-50 | 79.5 | 38.6 | 2.3 | 2.3 |
| 51-60 | 59 | 30.8 | 2.6 | 0 |
| 61-70 | 45.2 | 16.1 | 0 | 0 |

**Škerková et al. 2022** (Ostrava, 316 adults, HDA300, to 16 kHz) [skerkova2022] - median threshold at 16 kHz, men/women
(dB HL): 18-24 y 7.5/15; 25-34 y 25/22.5; 35-44 y 50/55; 45-54 y 55/55; 55-64 y 70/65. At 16 kHz, 25 dB HL on an HDA
200 is about 81 dB SPL in the coupler (e: 56 + 25).

**Other samples (b).** Of 116 mostly young adults with clinically normal audiograms (to 8 kHz), 74 already had some loss
above 8 kHz [motlagh-zadeh2019] (abstract), so "normal hearing" in a listening-test report says nothing about 16-20 kHz.
Sensitivity to *changes* up there is also coarse: for sung and spoken vowels, listeners needed the 16 kHz octave band to
change by about 8-10 dB, against about 5 dB for the 8 kHz octave, and many could not do the 16 kHz task at all
[monson2011] [monson2014].

**Reading (e/f).** For a listener over 40 the *typical* upper limit is 14-16 kHz at any musical level, with a real
minority above it: 38.6 % of ears aged 41-50 and 30.8 % aged 51-60 still gave a response at 16 kHz at the audiometer's
limit (table above), and 2-3 % at 18 kHz. For a listener in their twenties, 18-20 kHz is reachable only at 70-100 dB SPL.
Any audible consequence of a reconstruction filter's
transition band (20-22.05 kHz at 44.1k input) therefore needs either a young listener and a loud
transition-band signal, or a mechanism that moves the energy down (intermodulation, aliasing, or the filter's
effect on in-band content). ISO 7029:2017, the age standard, stops at 12.5 kHz (secondary, via [skerkova2022]);
Rodríguez Valiente 2014 has 9-20 kHz norms on 645 subjects but its numbers are paywalled [rodriguez2014] ([still to read](../still-to-read.md)).

## 3. Air-conducted ultrasound

**Ashihara, Kurakata, Mizunami, Matsushita 2006** [ashihara2006] (read in full; grade B). Fifteen listeners aged
18-33, free field at 2 m, a super-tweeter high-passed at 14 kHz, adaptive 2AFC with 2-Hz amplitude-modulated
tones. Distortion was controlled two ways: acoustic spectra showed no sub-harmonic or low-side products, and the
thresholds were re-measured under a 57 dB SPL low-pass noise masker that would have masked any audible-band
distortion. Results: all 15 heard 18 kHz or below; at 20 kHz 11/15 had a measurable threshold (4 exceeded the
system's ~97-99 dB SPL maximum); 22 kHz 6/15; 24 kHz 4/15, all above 88 dB SPL; 26 and 28 kHz none. Above 20 kHz every
threshold exceeded 75 dB SPL. The masker raised >20 kHz thresholds by only a few dB, so detection was by the
ultrasonic tone itself, plausibly on the skirt of the highest auditory filter. The curve rises fast from 14 to
20 kHz and more slowly from 20 to 24 kHz.

**Ashihara 2007** [ashihara2007] (abstract; B): up to about 110 dB SPL at the ear canal, pink-noise masker against
sub-harmonics, 32 ears: thresholds at 28 kHz in 3 ears, none at 30 kHz.

**Kühler et al. 2019** [kuehler2019] (abstract; B), an independent German laboratory: 26 listeners aged 19-33, 14-24 kHz.
Thresholds rose steeply to about 21 kHz, then with a smaller slope to 24 kHz, and the number who could respond at all fell
"dramatically" above 21 kHz: the same shape as Ashihara's. MEG and fMRI showed **no auditory-cortex activation for tones
below the individual threshold**. Fujioka et al. 2002 [fujioka2002] (abstract) had found no N1m response to 20 and 40 kHz
tones the listeners could not hear.

**Fletcher et al. 2018, part II** [fletcher2018b] (abstract; B): double-blind, a 20 kHz tone for 20 min at least 15 dB below
each listener's threshold (typically 84 dB SPL) provoked no symptoms; expecting it did, slightly (nocebo).

**What they do not show.** These are thresholds for isolated tones at high level. Music never puts 90 dB SPL at
24 kHz (§7), and a sound above 20 kHz that is audible is audible as a faint high tone in isolation, not as
"air" around in-band content.

## 4. The hypersonic effect

**Claim (c/b mixed).** Oohashi and colleagues report that adding the >22-26 kHz part of a wide-band recording
(gamelan, recorded at 1.92 MHz 1-bit, later DSD 5.6 MHz) to the audible part, through separate amplifiers and
super-tweeters, raises occipital EEG alpha power and regional blood flow in the brainstem and thalamus, with a lag
of tens of seconds, and that listeners rate the full-range version more comfortable and play it louder, although the
ultrasonic part alone is inaudible and causes nothing [oohashi2000] [oohashi2006] [fukushima2014].

**Grading of the studies.**

| study | N | design | finding | problems | grade |
|---|---|---|---|---|---|
| Oohashi et al. 2000, J Neurophysiol [oohashi2000] (full) | EEG 11 and 17, PET 12, ratings 26 | full-range vs high-cut vs high-only; separate drivers designed by the lead author | alpha FRS > HCS only in a late window (Exp 2 whole period p = 0.26); PET contrast on 6 subjects | error df (63 with 11 subjects; 131 with 17) imply epochs treated as independent (pseudoreplication); Exp 1 fixed order; window chosen after seeing time course; with the standard short-excerpt method the authors found no difference | C |
| Oohashi et al. 2006, Brain Res [oohashi2006] (abstract) | n/a | ultrasonic part to ears (earphones) vs to body surface | effect only when the body surface was exposed | contradicts any ear mechanism; same group; full text not read | C |
| Fukushima et al. 2014, PLoS ONE [fukushima2014] (full) | 11; band sub-experiments 7-10 per band from a pool of 19 | ultrasonic bands 16-24 ... >112 kHz added to a 16 kHz low-passed signal | neither condition differed from control in Exp 1; >32 kHz "positive", <32 kHz "negative" after a post hoc split; pooled t(103) treats 104 sessions from 19 people as independent | post hoc split, pseudoreplication, "inaudible" band starts at 16 kHz | C |
| Kuribayashi, Yamamoto, Nittono 2014 [kuribayashi2014] (abstract) | 20 | 192/24 Bach, with/without >20 kHz, ordinary 2-way speakers, double-blind | alpha larger only in the last quarter of 200 s; listeners could not tell | single window, one transducer for both bands (IMD not excluded) | C |
| Kuribayashi & Nittono 2017 [kuribayashi2017] (full) | 22 | same, 400 s, Go/NoGo task | alpha/beta and one mood scale; identification 41 % (chance) | many measures, p 0.01-0.05, uncorrected | C |
| Kuribayashi 2016 PhD thesis, study 6 [kuribayashi-thesis2016] (summary, Japanese) | not given in summary | tambourine background sound (rich >20 kHz at onsets), hi-res vs >20 kHz cut, tempo series, behavioural pace | hi-res had no effect on behavioural pace, self-reported pace or arousal; thesis summary of studies 3-4 repeats: listeners could not tell the versions apart, high-alpha rose after 200 s, vigilance performance unchanged | unpublished thesis chapter; same lab | C |
| Nittono 2020 [nittono2020] (full) | 38 | preregistered MMN oddball, 192 kHz noise bursts vs 44.1 round trip, ABX | MMN for the 22 kHz cut t(37) = 1.34, one-tailed p = 0.094, dz = 0.22, BF₁₀ = 0.72; ABX mean 52.6 % (range 25-81 %) | one stimulus, 62 dB(A); tests automatic *detection* of the cut, not the slow alpha change that the hypersonic claim is about; BF₀₁ = 1.39 is anecdotal, so it does not show absence | B+ (inconclusive, leaning null) |
| Ohwan and Nittono 2021, Neurosci Lett [ohwan2021] (abstract) | 24 | auditory brainstem responses to 0.1 ms clicks, uncut vs cut at 22 kHz and at 11 kHz | no change in amplitude or latency of any of five waves; the 22 kHz cut not distinguished by ear, the 11 kHz cut was | clicks only; abstract gives no effect sizes | B (null) |
| Ohwan 2021, master's thesis, exp. 1 [ohwan-master2021] (summary, Japanese) | not given | EEG during 5 min of forest sound: 192 kHz original, the same cut at 22 kHz at 192 kHz sampling, and at 44.1 kHz sampling | **removing >22 kHz changed no EEG band**, against Oohashi; theta and slow alpha were higher for the 192 kHz than for the 44.1 kHz *version of the same cut signal* after 2-3 min; no difference in arousal, mood or sound quality | exploratory, one uncorrected time window | C |
| Takasao et al. 2026, Cureus [takasao2026] (part) | 20 men | participant-blind crossover, separate HF chain | alpha-2 main effect p = 0.074; one HRV contrast; none of 20 subjective ratings differed | small, single-blind, trend | C |
| Lin et al. 2024, Eur J Med Res [lin2024] (abstract) | 32 | single-blind crossover, piano and harp, broadband vs audible band, 15 min | no significant difference between conditions in heart rate, cognitive flexibility or executive function; the "effects" are before-after changes within one condition | no between-condition effect | C (null) |
| Kawai et al. 2022, Sci Rep [kawai2022] (full) | 30, 25 analysed | rainforest sound, full range vs 20 kHz cut vs silence, oral glucose test | glucose area smaller with the full range than with the cut (p = 0.039, Holm-corrected) | silence always first; single-blind; Oohashi group's own transducers; an effect on blood sugar, not hearing | C |
| Schneider et al. 2026, Front Neurosci [schneider2026] (methods and results) | 1 | a qigong practitioner said to produce and hear >20 kHz, MEG | an extra early N1 to speech sounds high-passed at 17 kHz | the one subject is a co-author; stimulus ">17 kHz", not >20 kHz, through 90 cm plastic tubes; 202 singers showed nothing | D |

Animal work: a 2025 rat study found 12-24 h of 100 kHz airborne ultrasound, shown inaudible to the rats
by c-Fos counts and a failed fear-conditioning cue, lowered a depression-model behaviour score and corticosterone
[scirep2025-rat-us]; it cites a human study (Ascone et al.) in which 28 nights of 22.4 kHz exposure changed grey matter
but the sham group also reported somatic changes (nocebo). Neither involves music playback or hearing; noted so that
the literature is not read as more human evidence than it is.

(f) **Assessment.** No study here shows that listeners can *detect* the presence of >20 kHz content in music; the
claim is of a non-conscious physiological effect, and that is still open. Most of the positive studies share one lab, in-house transducers, long
exposures with late windows, and statistics that treat epochs as independent subjects. The only independent group
(Hiroshima/Osaka: Kuribayashi and Nittono) reproduced a weak late-alpha effect with ordinary speakers in which the
ultrasound shares the tweeter with the audible band (so intermodulation into the audible band is not excluded), and
then ran two tests of whether the auditory system registers a 22 kHz cut at all: the brainstem test found nothing, the
preregistered MMN test was inconclusive (small, non-significant, Bayes factor near 1). Neither tests the slow late-alpha
effect itself, which nobody outside the original group has tested with separate transducers and correct statistics. Oohashi 2006's own result (body surface, not
ear) would mean headphones could never deliver the effect. For our chain: there is nothing here that a 44.1k source
could benefit from (its >22 kHz content is gone before we see it), and for hi-res sources the chain already passes
everything to 300 kHz+. For the filter design it bears on the output bandwidth, together with the IMD risk of that bandwidth (`artefact-audibility.md` §2).

## 5. Bone-conducted ultrasound

Ultrasound applied to the skull (bone conduction) is heard, as a high-pitched sound: Lenhardt et al. 1991
(Science) report frequency discrimination and speech *detection* when speech was modulated onto an ultrasonic
carrier, even in some profoundly deaf subjects [lenhardt1991] (abstract). Nishimura et al. 2003 used an ultrasonic
masker to study the mechanism [nishimura2003] (record only). Reiss: "this assisted form of rendering ... does not
correspond with typical listening conditions" [reiss2016 §1.3.1]. Stuart: bone-conducted ultrasonic excitation "ends
up in this first 'bin'", the highest auditory filter [stuart-coding1998] (designer's account). Airborne sound reaches the cochlea through the skull 40 to 60 dB less efficiently than through the ear canal, on
average, from 125 Hz to 8 kHz: that is the measured ceiling on what any earplug can attenuate [berger2003] (abstract; no
figure above 8 kHz was found). (f) So bone conduction is not a route by which loudspeaker ultrasound at music levels becomes
audible; it is relevant only to headphones pressed on the head, and there only at ultrasonic levels music does not
have.

## 6. Dynamic range of hearing against 16, 20 and 24 bits (computed here)

`scripts/noise_vs_threshold.py`, output `scripts/noise_vs_threshold.out`. Model: a flat noise is just detectable at
frequency f when its power within one auditory filter (ERB_N = 24.7(4.37 f/kHz + 1) Hz) equals the ISO 389-7 tone
threshold at f (the power-spectrum model of masking; a 1/3-octave filter, Stuart's choice, is the variant). Full-scale
sine at the listener = L_fs dB SPL. TPDF-dithered requantisation noise = q²/4, i.e. -93.32 dB (16 bit), -117.40 dB
(20 bit), -141.48 dB (24 bit) relative to a full-scale sine over 0..fs/2.

| format | noise density re FS sine | highest L_fs with the noise below the median threshold everywhere (ERB / 1/3-oct) |
|---|---|---|
| 16 bit, 44.1 kHz, flat TPDF | -136.75 dB/Hz | 104.8 / 101.7 dB SPL |
| 20 bit, 44.1 kHz | -160.84 dB/Hz | 128.8 / 125.8 dB SPL |
| 24 bit, 44.1 kHz | -184.92 dB/Hz | 152.9 / 149.9 dB SPL |
| 16 bit, 705.6 kHz flat (noise spread over 352.8 kHz) | -148.79 dB/Hz | 116.8 / 113.7 dB SPL |
| 24 bit, 705.6 kHz flat | -196.96 dB/Hz | 165.0 / 161.9 dB SPL |

At L_fs = 110 dB SPL the 16-bit flat floor exceeds the median threshold by up to 5.2 dB in the 2.5-5 kHz bands; at
120 dB SPL it is audible from about 630 Hz to 12.5 kHz by up to 15 dB (1/3-octave criterion). That reproduces
Stuart's figure ("the component of noise between 700Hz and 13kHz should be audible" at 120 dB SPL full scale)
[stuart-coding1998], repeated in the journal version, which adds 2-6 kHz for 18 bits and "inaudible" for 20 [stuart2004 §4.3]; the model here gives a 20-bit limit of 129 dB SPL. It also agrees with Meyer and Moran's positive control: their reference put a -16 dBFS octave of
noise at 85 dB SPL, so +14 dB of gain gives L_fs in the region of 115-118 dB SPL, where the model predicts a floor
5-10 dB above threshold in a quiet room, and they scored 10/10 [meyer-moran2007] (e: the calibration conversion is
mine and approximate).

For a listener 15 dB more sensitive than the median: 16 bit is safe only to L_fs ≈ 90 dB SPL; 20 bit to ≈ 114; 24 bit
to ≈ 138 dB SPL (e).

**Caveats (f).** (1) The room: a quiet domestic room has 20-30 dBA of noise, which masks the 2-5 kHz bands that
dominate this result; Meyer and Moran's room was 19 dBA. (2) Real recordings have their own noise floors (room,
microphones, preamps) 10-30 dB above a 16-bit floor; "the vast majority of productions have a minimum noise level that
swamps the residual noise in the CD link" [bas-mm-explanation]. (3) This is the threshold *in quiet*; during music the
floor is masked, so audibility is about fades, silences and quiet passages at high gain. (4) Noise shaping moves the
16-bit floor out of 2-5 kHz and gains 10-20 dB of perceived dynamic range at 44.1k (the [engineering page on noise shaping](../../engineering/noise-shaping.md); topic
`06-dither-noise-shaping/`).

**Shaped-noise audibility at 16/44.1 (computed here, same script, appended part).** Same ERB model, threshold
extrapolated above 18 kHz to 85 dB SPL at 20 kHz and 100 dB SPL at 22.05 kHz (assumption, consistent with §3):

| 16-bit, 44.1 kHz noise | highest L_fs with noise below the median threshold everywhere | gain over flat |
|---|---|---|
| flat TPDF | 104.8 dB SPL | 0 |
| SoX "f-weighted" 9-tap shaper (the 15-phon / threshold-fitted design attributed to Wannamaker 1992; coefficients the [engineering page on noise shaping](../../engineering/noise-shaping.md)) | 121.4 dB SPL | +16.6 dB |
| ideal shaper whose noise follows the threshold, NTF peak capped at +20 / +30 / +40 dB | 125.8 / 129.3 / 132.1 dB SPL | +21.1 / +24.5 / +27.3 dB |
| ideal, uncapped (Gerzon-Craven bound; NTF peak +68 dB, so depends on the extrapolated threshold) | 135.3 dB SPL | +30.6 dB |

(e) So a good psychoacoustic shaper makes a 16-bit 44.1k delivery inaudible in quiet up to about 121 dB SPL peak for
a median listener, comparable with 20-bit flat; the theoretical ceiling is about 25-30 dB above flat. The shaping
target is the threshold in quiet (or a 15-phon equal-loudness contour, which has nearly the same shape at these levels;
the contour itself was not recomputed here). For our 24-bit output none of this is needed; it matters only for a
16-bit delivery (e.g. a 16-bit-only DAC input).

**Consequence for our chain (f).** At 24 bits the requantisation floor of our output is 40-50 dB below the hearing
threshold for any normal level, flat or shaped. A shaper at the 24-bit output therefore acts elsewhere, at the DAC:
what matters is the DAC's own analogue noise (typically 115-125 dB below full scale for good DACs, i.e.
about 19-20 bits) and what the shaper's ultrasonic noise does to the DAC and the amplifier. This agrees with the [engineering page on noise shaping](../../engineering/noise-shaping.md)
(finding 12) and adds the threshold-based numbers.

## 7. How much music lives above 20 kHz

Boyk 1992 (Caltech, "There's life above 20 kilohertz!") [boyk1992] measured instruments with B&K and ACO quarter-inch
microphones to 102.4 kHz and checked the microphone and analyser distortion. Share of energy above 20 kHz, with the level
of the sample: crash cymbal 40 % (108 dB SPL), trumpet with Harmon mute 2 % (76 dB SPL) and 0.5 % (96 dB SPL), claves 3.8 %,
a spoken sibilant 1.7 %, violin 0.04 %, oboe 0.01 %; trumpet harmonics to about 80 kHz; clarinet and vibraphone
had none (b). A 2 % energy share is -17 dB relative to the total; 0.04 % is -34 dB. Measured at about 4 ft; at a
listening position in a room, the ultrasonic part falls further through air absorption (several dB per metre above
40 kHz, not computed here) and the directivity of instruments.

(e, rough) Put together with §3: Boyk's crash cymbal was 108 dB SPL, and 40 % of its energy is 108 - 4 = 104 dB SPL above
20 kHz *at four feet from the instrument*, spread over 20-100 kHz, so a young listener standing there could plausibly detect its 20-24 kHz part on
its own. At a home listening position, after the recording chain, mastering, a tweeter that is 10-20 dB down at
30-40 kHz and air absorption, and at a playback level well below the live level, the 20-24 kHz part lands near or below
the 75-90 dB SPL thresholds of §3; and it arrives together with the same crash's 5-15 kHz energy, which masks
upward. I did not find a measurement of >20 kHz SPL at a listening position for real recordings ([still to read](../still-to-read.md)).
Stuart: "The author knows of no program material that has any significant content above 20kHz and 100dBspl!"
[stuart-coding1998]. The 2004 version lowers the figure to 90 dB SPL, puts a cymbal crash played at a 113 dB SPL peak right on the noise threshold at 20 kHz and "well below any recognized threshold" at
30-40 kHz, and says there is "no evidence that the human can perceive these ultrasonic stimuli as sound when they arrive on air" [stuart2004 §5.1, §5.3]: a statement against the author's interest.

## 8. Level discrimination and level matching

The just-noticeable difference in level for tones is 0.5-1.5 dB. Jesteadt, Wier and Green 1977 fitted all their
frequencies with one law, ΔI/I = 0.463 (I/I₀)^-0.072, with I₀ the intensity at threshold [jesteadt1977] (the fit as quoted
by two later papers; the paper itself is paywalled). That is 1.4 dB at 10 dB sensation level, 0.93 dB at 40 dB and 0.50 dB
at 80 dB (e). Level differences below that are not heard as "louder" but can be heard as "different" or "better" in
forced-choice comparisons, which is why controlled tests match levels to 0.1 dB or better (Meyer and Moran: under 0.1
dB per channel [meyer-moran2007]; the AIX/AVS test failed partly on a 0.2 dB gain patch audible in quiet sections
[realhd-p3499]). See `listening-test-methodology.md` §4 for the arithmetic of level matching with filters whose
passband ripple or roll-off changes the broadband level.

## 9. What this means for the chain

- **Output bit depth:** 24-bit output (or the DAC's own word length) puts the digital floor out of reach of hearing at
  any level; 20 bits would already do so for any listening level a person can tolerate (e). What 24 bits and TPDF/shaped dither at the end add
  is linearity and determinism.
- **Cutoff:** for most listeners over about 35, nothing above 16-18 kHz is audible in air at music levels (§2 gives the
  minority); for young listeners 18-20 kHz is audible only at 70-100 dB SPL. A reconstruction filter that is flat to 20 kHz and stops by 22.05 kHz
  loses only content whose measured thresholds lie above 75 dB SPL (§3); a cutoff starting at 19 kHz (sinc-Mx's measured cutoff
  is 21.02 kHz at 44.1k input, well above this) costs little (e/f).
- **Wide output bandwidth (hi-res input):** passing ultrasound to the DAC is harmless *to hearing*; its risk is
  intermodulation in the analogue chain (see `artefact-audibility.md`).
