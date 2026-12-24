# Patents: Signalyst/Laako (none), Watts/Chord, and the others in the field

**Summary.** No patent or application names Jussi Laako as inventor or Signalyst as assignee (Google Patents, Espacenet and Justia,
searched 2026-12-21: 0 relevant results; the two "Laako" hits are a different person's paper-machine patents).
HQPlayer's designs are unpublished, and its EULA forbids reverse engineering; no patent covers them.
Rob Watts's patents cover PWM/class-D feedback amplifiers (US 7,046,080, lapsed 2014; US 7,286,008), not the WTA
window or the Pulse Array DAC; Chord Electronics' own filings found are mechanical ("Conductive element"). Wadia's
spline interpolation (US 5,075,880 / 5,226,000, 1988–1993) is the old patented "time-domain" filter and has
expired. Craven and Stuart (Meridian, MQA, Lenbrook) hold the dense family on lossless coding
and dither; Craven's 2004 apodizing idea itself was not found as a patent.
Meitner's 1992 patent on switching to a "transition optimized filter" when a transient is detected (US 5,388,221,
expired) is the prior art for transient-adaptive filtering, and Wadia's 1994 patent (US 5,532,950, expired) already
claims a filter whose coefficients follow the *signal*, chosen by a neural network.

Contents
1. What was searched
2. Signalyst / Laako
3. Chord / Watts
4. Others (Wadia, Pioneer, Sony, ESS, Craven/Stuart/Meridian/MQA, dCS, Meitner, Lyden)
5. What the patent record means for the project

---

## 1. Searches (all 2026-12-21)

| Query | Engine | Result |
| --- | --- | --- |
| inventor "Jussi Laako" | Google Patents | 0 [gp-laako] |
| inventor Laako + audio terms | Google Patents | 2, both Ossi Laako / paper machines (not ours) [gp-laako] |
| assignee Signalyst | Google Patents | 0; free-text "signalyst" 72 irrelevant hits [gp-signalyst] |
| inventor/jussi-laako | Justia | 0 [justia-laako] |
| inventor "Robert Watts" (+ audio), Westlake | Google Patents | US 7,286,008 B2; US 2005/0054307 A1 = US 7,046,080 B2 [gp-watts] |
| assignee "Chord Electronics" | Google Patents | 2: WO 2020/058728 A1, GB 2020 04267 "Conductive element" [gp-chord] |
| inventor "Peter Graham Craven" | Google Patents | 36 [gp-craven] |
| inventor "John Robert Stuart" | Google Patents | 20 [gp-stuart] |
| assignee "Data Conversion Systems" (dCS) | Google Patents | 6 [gp-dcs] |
| "pulse array" with inventor Watts | Google Patents | 0 [gp-pulsearray] |
| inventor Andreas Koch + audio terms | Google Patents | 24, none by the Playback Designs founder (namesakes) [gp-koch] |
| inventor Meitner + audio terms | Google Patents | Edmund Meitner: 6 incl. US5388221A [gp-meitner] |
| apodizing audio, priority < 2012 | Google Patents | medical imaging only [gp-apod] |
| assignee Wadia Digital | Google Patents | 5: US 5,226,000; 5,075,880; 5,260,704 ("Direct power output digital to analog converter"); **5,532,950**; 4,983,930 (unrelated) |
| assignee ESS Technology + audio converter terms | Google Patents | 24; the relevant ones in §4 |
| assignee Playback Designs; Roon Labs | Google Patents (page) | 0; 0 |
| assignee Purifi | Google Patents (page) | about 61; the first page is loudspeakers, class-D amplifiers and power supplies, no digital filter |
| assignee Pioneer, spline/impulse terms, priority < 2000 | Google Patents (page) | 2: EP 0 497 060, EP 0 497 050 (§4) |
| assignee Sony, HF interpolation terms | Google Patents (page) | 7,982, unusable without narrowing; two word-length patents in §4 |
| assignee Denon, bit-extension terms | Google Patents (page) | 0 |
| inventor "laako jussi"; applicant "signalyst" | **Espacenet** | 0; 0 |
| applicant "chord electronics" | **Espacenet** | one family: GB 2578717 "Conductive element", carbon-nanotube conductors, J. Franks et al. (latest publication 2025) |
| inventor Ted Smith at PS Audio; assignee Schiit Audio | Google Patents (page) | 0; 0 |

## 2. Signalyst / Laako

None. The published GPL code of libDSP (2000–2005) is prior art for its block-filter techniques (`laako-libdsp.md`).

## 3. Chord / Watts

- **US 7,046,080 B2** (pub. US 2005/0054307 A1), R. Watts and J. Westlake, "Signal processing circuit", priority
  GB 2001-04-27, filed 2002-04-22, granted 2006-05-16, **lapsed 2014** for non-payment; family EP1384317, WO02/089321,
  JP2005506727. Claim 1: difference stage, ≥ 2 integrators, "time continuous pulse width modulating stage … with
  reference to a continuously varying spread spectrum carrier signal non-correlated to the input signal", continuous-
  time feedback [watts-us7046080] (a).
- **US 7,286,008 B2**, R. Watts (assignee Zetex Semiconductors), "Digital amplifier", filed 2005-10-28 (priority GB
  2004-11-01), granted 2007-10-23: digital PWM amplifier with comparator feedback, digital integrator and summed
  correction [justia-7286008] (a).
- No patent found on WTA, the Pulse Array DAC or the M Scaler/Quartet filters. (f) Chord protects them as trade
  secrets: Watts calls WTA's algorithm "unique"; the M Scaler detects impulse test signals and outputs a zero-order
  hold instead [goldensound-mscaler].

## 4. Others

- **Wadia (D. R. Moses et al.)**: US 5,075,880 (filed 1988) and its continuation-in-part **US 5,226,000** (filed
  1991-05-31, granted 1993-07-06), "Method and system for time domain interpolation of digital audio signals":
  spline-based interpolation where "the interpolating filter primarily fulfills a curve fitting function rather than a  frequency domain filtering operation", parallel DSPs, direct power D/A [pat-US5226000]. Expired.
- **Wadia, signal-adaptive filter:** US 5,532,950, D. W. Moses, C. H. Hustig, J. Kinne and H. L. Najafi,
  "Dynamic digital filter using neural networks", filed 1994-04-25, granted 1996-07-02, "Expired - Lifetime". Claim 1: a
  trained neural network, fed with the audio samples, "dynamically" supplies the coefficients of the reconstruction filter. For
  periodic signals they make a brickwall, for aperiodic ones a slow "monotonic" filter [pat-US5532950] (a). So choosing
  the reconstruction filter from the signal is 1994 prior art, twenty years free of patent by age. The text also states
  Purifi's 2026 point: "The amplitude of these echoes is directly proportional to the amplitude of the passband ripples".
- **Pioneer (T. Hasegawa):** EP 0 497 060 and EP 0 497 050 B1 (priority 1991-01-31), CD playback with
  zero-stuffing and "spline-function interpolating with an FIR digital filter" [gp-pioneer] (abstracts only): the slow-filter
  school beside Wadia's. Expired by age (f).
- **Sony (T. Fukui):** JP 3297792 and JPH08172362 (priority December 1994), "Signal expansion apparatus":
  oversampling or Lagrange interpolation to *lengthen the word*, the idea sold elsewhere as bit extension [gp-dsee] (abstracts only).
- **ESS Technology** (titles and abstracts only) [gp-ess]: US 8,937,991 B2 (FIR with unclocked delay
  elements), US 2013/0106486 A1 "Feedback in Noise Shaping Control Loop", US 2005/0215216 A1 (modulator that compensates
  amplifier noise), WO 99/49578 A1 (tone modulation with square-wave dither), CN 101326725 A (asynchronous rate conversion). Status
  not checked; they matter to a converter design, not to a filter in software (f).
- **Craven / Stuart / Meridian / MQA / Lenbrook** (titles and priority dates; claims not read):
  "Analogue and digital convertors" EP 0 573 472 B1 (B&W, 1991); "Compensating filters" EP 0 898 364 B1 (1990) and
  US 6,760,451 B1 (1993); "Digital converter" US 5,708,433 A (1993); "Dithered digital signal processing system" WO
  94/03988 (Gerzon & Craven, 1992); "Doubly compatible lossless audio bandwidth extension" US 9,548,055 B2 (Meridian,
  2012); "Digital to analogue conversion" US 10,224,950 B2 (Stuart, 2015); "Lossless bandsplitting and bandjoining
  using allpass filters" EP 3 394 853 B1 (MQA, 2015); "Discrete dither" US 11,095,304 B2 (MQA, 2018); MQA
  "Digital encapsulation of audio signals" family (2013–2014) [gp-craven; gp-stuart]. The apodizing reconstruction
  filter of Craven's JAES 2004 paper was not found under his name as a patent (unverified absence; full-text search
  of claims not done).
- **dCS**: US 5,138,317 A (Story, 1988, D/A input selection), GB 2,205,208 A (1987, A/D converter), later transport
  and headphone filings; no Ring DAC filter patent found in this search [gp-dcs].
- **Meitner**: **US 5,388,221**, E. Meitner and R. P. Gendron, "Adaptive digital audio interpolation system", filed
  1992-05-05, granted 1995-02-07, expired (fee related; anticipated expiry 2012-05-05): "A transition signal detector
  switches the processing of a digital audio signal between a frequency optimized filter for normal operation and a
  transition optimized filter when a transition condition is detected"; claim 1 detects a transition from the sign of
  the change in successive absolute sample differences and holds the transition filter for a counter period
  [gp-US5388221A] (a). This is the IDAT (1993) and the prior art for AuraEngine's hybrid phase. Also US 5,329,556
  "Reproduction equipment for digital audio" (1991), US 5,404,362 "Very low jitter clock recovery" (1991)
  [gp-meitner].
- **Apodizing**: a Google Patents query for (apodising OR apodizing) with interpolation/sample rate and audio,
  priority before 2012, returned only medical-imaging patents [gp-apod]: no audio apodizing patent found.
- **Lyden & Keady (University College Cork)**: US 5,986,595, "Reduction of mismatch errors for multibit oversampled data
  converters" (filed 1997) [pat-US5986595]: relevant to multi-level modulators (AHM) and DSC1-type converters
  (`../08-dac-architecture/`).

## 5. Meaning for the project (f)

- No Signalyst patent was found on any filter or modulator technique. What is left to clear is third-party patents of
  others, which this search did not do. A freedom-to-operate check on modulator and DEM
  techniques (ESS, Craven/MQA, Lyden) is a legal task for a human before anything ships commercially.
