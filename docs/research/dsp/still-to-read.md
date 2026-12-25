# Still to read, still to measure

What this research has not read or measured yet. If you have one of these, or a library login, an analyser or a DAC on the bench, a contribution here goes straight into the page named beside it. For most entries the result is already known from another source; the first two tables are the ones that could change something.

## Measurements

| Wanted | What it would settle | Page |
| --- | --- | --- |
| The analogue output of a ladder DAC, fed at 705.6 or 768 kHz | Whether its distortion is fixed per code, and so whether it can be corrected; which rate and which noise shaper suit it. So far: one bench, one other DAC, 1 kHz only | [experiments for our chain](08-dac-architecture/experiments-for-our-chain.md), [measuring the ladder](14-measurement-and-experiments/measuring-the-ladder.md) |
| The same noise shaper and plain 20-bit dither on one ladder DAC, spectrum to beyond 90 kHz | What high-rate shaping does on real resistors; so far there is a maker's plot and a model | [open questions, dither](06-dither-noise-shaping/open-questions-and-experiments.md) |
| A blind test that changes only a filter's length, with passband and phase held | The question behind every long filter. No published test was found | [design decisions, evidence](05-psychoacoustics-audibility/design-decisions-evidence-map.md) |
| A blind group test of NOS against oversampling, of apodizing against not, or of intermediate phase; level and response stated | Whether the preferences listeners report survive without the names | [listeners and filters](05-psychoacoustics-audibility/listeners-and-filters.md) |
| The level above 20 kHz at a listening seat, real loudspeakers and real music | How much ultrasound reaches a listener at all | [hearing limits and ultrasound](05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md) |
| A single-sample pulse through a Chord M Scaler, recorded digitally at 16 times the rate | The window of its filter, which is not published | [commercial filter philosophies](04-phase-time-domain-apodizing/commercial-filter-philosophies.md) |
| A pulse from 44.1 to 705.6 kHz through Apple's `afconvert`, quality "bats" | Type, length and attenuation of the converter in macOS | [resamplers in systems](03-multirate-structures-and-src-code/code-system-and-voice-resamplers.md) |
| HDCD material through a player with a PMD-100 and a digital output | Whether the chip changes its filter when the hidden code asks for it | [legacy and lossy sources](12-decimation-adc-src-quality-mqa/legacy-and-lossy-sources.md) |
| 96 kHz test files converted by Pyramix, Sequoia or Samplitude, each filter type | How much folds back below 22.05 kHz in tools used for mastering | [downsampling](12-decimation-adc-src-quality-mqa/downsampling-and-mastering-src.md) |
| A 22.5 kHz tone recorded at 44.1 kHz with an Apogee AD-1000 or PSX-100, a Prism AD-1 or AD-2, a Lavry, a Weiss ADC or a Pacific Microsonics converter | The filters of classic studio converters; their makers publish none | [converters and decimation](12-decimation-adc-src-quality-mqa/adc-and-decimation-chains.md) |
| FFT accuracy and speed of cuFFT; fast against efficient processor cores | Where a graphics card pays off | [numerics](10-numerics-realtime-implementation/README.md) |

## Papers and documents that could change a page

| Wanted | What it would add | Topic |
| --- | --- | --- |
| Norcross, Soulodre, Lavoie, "Subjective Investigations of Inverse Filtering", JAES 52(10), 2004 | Listening tests: when is a room or headphone correction worse than none? | [11](11-level-headroom-eq-convolution/README.md) |
| Lorho et al., "Round Robin Subjective Evaluation of Stereo Enhancement Systems for Headphones", AES 22nd Conf., 2002 | The blind comparison of cross-feed systems, beyond its abstract | [11](11-level-headroom-eq-convolution/README.md) |
| Ravizza et al., AES 155th, 2023; Olive and Clark, Express Paper 394, 2025; Olive et al., paper 9919, 2018 | Headphone target curves at first hand | [11](11-level-headroom-eq-convolution/README.md) |
| Parodi and Rubak, JAES 59(7/8), 2011; Akeroyd et al., JASA 121, 2007; the Huddersfield study of crosstalk cancellation, AES 2024 | Whether crosstalk cancellation is preferred | [11](11-level-headroom-eq-convolution/README.md) |
| Ohwan and Nittono, Neuroscience Letters, 2021, doi 10.1016/j.neulet.2021.136254 | The only published test of a 22 kHz cut on clicks: scores per listener and level | [05](05-psychoacoustics-audibility/README.md) |
| Elliott, JASA 1962; Raab, JASA 1961 | How well a sound hides what comes just before it, by level: a tighter bound for pre-echo | [05](05-psychoacoustics-audibility/README.md) |
| Hoshino and Takegahara, ICASSP 1986, pp. 25-28, doi 10.1109/ICASSP.1986.1169170 | The group-delay limit for steep minimum-phase filters, at first hand | [05](05-psychoacoustics-audibility/README.md) |
| Mizumachi 2015; Plenge 1980; Muraoka 1981; Yoshikawa 1995; Theiss 1997; Woszczyk 2007; Pras 2010; King 2012 | The trial counts behind the 2016 meta-analysis of hi-res listening tests | [05](05-psychoacoustics-audibility/README.md) |
| AK4191EQ, AK4493SEQ and AK4499EQ full datasheets (AKM, free account) | Phase and length of the filters in these chips | [04](04-phase-time-domain-apodizing/README.md) |
| Photos of the ladder board in a Gustard R26 | Resistors per channel, and perhaps the coding | [08](08-dac-architecture/README.md) |
| What "EC", extended compensation, compensates in HQPlayer's modulators; its author has not said in public | Whether it is a known technique | [09](09-hqplayer-and-commercial-upsamplers/README.md) |
| Dinis et al., "Improving the performance of all-digital transmitter based on parallel delta-sigma modulators through propagation of state registers", MWSCAS 2017 | Prior work on running one modulator on several cores | [10](10-numerics-realtime-implementation/README.md) |
| Schreier and Temes, *Understanding Delta-Sigma Data Converters*, 2005, chapter 6 | Element matching in multi-bit converters, at first hand | [08](08-dac-architecture/README.md) |
| Service manual of the Sony PCM-1610 or PCM-1630: the filter boards | The analogue filters in front of early digital masters | [12](12-decimation-adc-src-quality-mqa/README.md) |

## Originals known through later work

The result is in the pages already, from a paper that quotes or proves it. The original would give the first-hand citation.

- **Sampling** ([01](01-sampling-theory/README.md)): Helms and Thomas, Proc. IRE 50(2):179-184, 1962 · Jagerman, SIAM J. Appl. Math. 14(4):714-723, 1966 · Yao and Thomas, IEEE Trans. 2(6):640-647, 1966 · Brown, IEEE Trans. IT 15:440-444, 1969 · Kohlenberg, J. Appl. Phys. 24:1432-1436, 1953 · Yen, IRE Trans. Circuit Theory 3(4):251-257, 1956 · Papoulis, IEEE Trans. CAS 24(11):652-654, 1977 · Kadec, Sov. Math. Dokl. 5:559-561, 1964 · Balakrishnan, IRE Trans. IT, 1957 · Lloyd, Trans. AMS 92:1-12, 1959
- **Filter design** ([02](02-fir-design-long-filters/README.md)): Albrecht, ICASSP 2001, pp. 3081-3084 · Burrus, Soewito, Gopinath, IEEE TSP 40(6):1327-1340, 1992 · Adams, IEEE TCAS 38(4):376-388, 1991 · Kaiser 1974, Slepian 1978, Harris 1978, Nuttall 1981 on windows · harris, *Multirate Signal Processing for Communication Systems*, 2004
- **Rate conversion** ([03](03-multirate-structures-and-src-code/README.md)): Renfors and Saramäki, IEEE TCAS 34(1), 1987 · Farrow, ISCAS 1988 · Erup, Gardner, Harris, IEEE Trans. Comm. 41(6), 1993 · Gazsi, IEEE TCAS 32(1), 1985 · Kwentus, Jiang, Willson, IEEE TSP 45(2), 1997 · Coffey, IEEE SPL, 2003 and 2007
- **Phase** ([04](04-phase-time-domain-apodizing/README.md)): Orchard and Willson, IEEE TCAS I 50(3):365-375, 2003 · Wadia's DigiMaster brochure, 1990s
- **Hearing** ([05](05-psychoacoustics-audibility/README.md)): Preis and Bloom, JAES 32:842, 1984 · Blauert and Laws, JASA 63:1478, 1978 · Flanagan, Moore, Stone, JAES 53:593, 2005 · Blech and Yang, AES 116th, 2004 · Marui et al., AES 136th, 2014 · Oohashi et al., Brain Research 1073-1074:339-347, 2006 · Kuribayashi et al., NeuroReport, 2014 · Leventhal, JAES 34(6):437-453, 1986 · Toole and Olive, AES preprint 3894, 1994 · Buchholz, Hearing Research, 2007 and 2011 · Resnick and Feth, JASA 57:1493, 1975 · Jesteadt et al., JASA 61:169, 1977
- **Dither and noise shaping** ([06](06-dither-noise-shaping/README.md)): Gerzon and Craven, AES preprint 2822, 1989 · Lipshitz, Vanderkooy, Wannamaker, JAES 39(11), 1991 · Wannamaker, JAES 40(7/8):611-620, 1992 · Craven and Gerzon, AES preprint 3356, 1992 · Gerzon, Craven, Stuart, Wilson, AES preprint 3501, 1993 · Gray and Stockham, 1993 · Dunn and Sandler, JAES 45(4):212-223, 1997
- **DSD** ([07](07-delta-sigma-dsd/README.md)): Reefman and Janssen, "Signal processing for Direct Stream Digital", Philips, 2002 · Hein and Zakhor, IEEE Trans. SP 41(7), 1993, and their book · Norsworthy, ISCAS 1992, pp. 1304-1307 · Norsworthy and Rich, AES 95th, 1993 · Angus, AES preprints 5393, 5478, 5950 and 6281 · Reiss, JAES 56(1/2):49-64, 2008 · patents US 7,170,434, 7,138,934, 7,196,647, 5,757,301, 5,144,308 and EP 1449304
- **Numerics** ([10](10-numerics-realtime-implementation/README.md)): Agarwal and Burrus, Proc. IEEE 63(4):550-560, 1975 · Schatzman, SIAM J. Sci. Comput. 17(5):1150-1166, 1996 · Higham, *Accuracy and Stability of Numerical Algorithms*, chapter 24 · Parhi 1991 · Cordeiro et al., DSD 2014
- **Level and equalisers** ([11](11-level-headroom-eq-convolution/README.md)): Massberg, AES paper 8551, 2011 · Christensen, 2003 · Berners and Abel, AES 115th, 2003 · Hämäläinen, DAFx 2002 · Wise, AES paper 7171, 2007 · Sierra, AES Express Paper 109, 2023 · Rämö, Välimäki, Bank, IEEE TASLP 22(12), 2014 · Lindau and Brinkmann, JAES 60, 2012 · Hendrickx et al., JASA 141, 2017 · Werner et al., AES 142nd, 2017
- **Converters and MQA** ([12](12-decimation-adc-src-quality-mqa/README.md)): Malvar and Staelin, IEEE Trans. Comm., 1988 · GoldenSound, "MQA Deep Dive Part 2", video, 2021
- **Quantisation at the frontier** ([13](13-frontier-optimal-reconstruction/README.md)): Quevedo and Goodwin, IEEE TCAS I 52(3), 2005 · Derpich, Quevedo, Goodwin, ICASSP 2008 · Craven, JAES 41(5):291-313, 1993
- **Measurement** ([14](14-measurement-and-experiments/README.md)): AES17-2020 · IEC 61606-3 · IEEE 1057 and 1241
