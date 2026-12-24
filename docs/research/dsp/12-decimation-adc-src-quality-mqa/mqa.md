# MQA: what it claimed, what it does, what was measured, and what our chain should do with it

**Summary.** MQA (Meridian, 2014; MQA Ltd until its administration on 2023-04-03; Lenbrook since 2023-09-19) is a
hierarchical codec: a high-rate master is split into octave bands; the top band is lossily "encapsulated", the
next is buried losslessly under the noise of the baseband (subtractive buried data), and the result is a 44.1/48 kHz
24-bit PCM file whose top ~16 bits play on any DAC. Decoding "unfolds" it in software (to 88.2/96k) and a "renderer"
upsamples with one of 16 short minimum-phase filters chosen by metadata (6-20 taps at 2×, images of 20-40 kHz content
only 3-20 dB down). The 2014 patent prints sampling filters, and three of the 16 firmware kernels contain its "legacy
unflattener" to 3·10⁻⁷ (computed here). Measured here on seven real MQA encodes against their DXD masters: in the five
made with the 2018 encoder the undecoded 44.1 kHz layer is flat to 22 kHz but attenuates folded content by only 14 dB at
10 kHz, 4 dB at 15 kHz and 0.4 dB at 20 kHz (leakier than the patent's simplest kernel); in the two made in 2016 and 2017
the folding is that of an ordinary gentle decimator (about −10 dB at 20 kHz). All carry strongly rising buried-data noise. For our chain:
detect MQA from its bitstream, treat it as noisy, aliased 44.1/48k PCM; do not emulate the renderer.

## Contents
1. Timeline
2. The claims (vendor, class c)
3. The encoder as patented and as described by its authors
4. The bitstream (reverse engineered)
5. The decoder: core unfold and the renderer, with the 16 filters computed
6. What the undecoded and decoded signals contain: measurements and critiques
7. "Temporal blur" and "de-blurring", examined
8. Successors: SCL6/MQair/AIRIA, FOQUS, QRONO
9. What our chain should do with an MQA stream
10. Open questions and limits

Pointers: the sampling-theory principle of folding → `../01-sampling-theory/bandpass-sampling.md` §6; MQA
renderers as reconstruction filters (time domain) → `../04-phase-time-domain-apodizing/commercial-filter-philosophies.md`
§7; listening tests of MQA → `../05-psychoacoustics-audibility/hi-res-listening-evidence.md`; HQPlayer's
poly-sinc-mqa filters (corner 18.4 kHz) → `../09-hqplayer-and-commercial-upsamplers/hqplayer-filters-catalogue.md` §4.7;
MQA/Craven patents list → `../09-hqplayer-and-commercial-upsamplers/patents.md`.

---

## 1. Timeline

| Date | Event | Source |
|---|---|---|
| 2012-06 (priority), 2013-12-19 | Craven, Law, Stuart (Meridian) file/publish WO2013186561 "Doubly compatible lossless audio bandwidth extension" | [pat-wo2013186561] |
| 2014-10 | Stuart & Craven, "A Hierarchical Approach to Archiving and Distribution", AES 137th Convention, paper 9178 | [aes-9178]: the sampling theory, without the name MQA (§3) |
| 2019-05 | Stuart & Craven, "A Hierarchical Approach for Audio Capture, Archive, and Distribution", JAES 67(5) 258-277 (open access; the journal form of the 2014 paper) and "The Gentle Art of Dithering", JAES 67(5) 278-299 | [sc-jaes2019], [sc-dither2019] |
| 2014-12-04 | Meridian launches MQA | [archimago-2025] |
| 2014-06-10 (filed), 2015-12-17 | Craven & Stuart (Meridian), WO2015/189533 "Digital encapsulation of audio signals": the sampling and rendering filters, with coefficients (§3) | [pat-wo2015189533] |
| 2016 | Warner (May), RIAA Hi-Res MUSIC logo eligibility (May); Stuart's Q&A in Stereophile; Benchmark "Is MQA DOA?" | [wiki-mqa], [sph-mqa-qa], [benchmark-2016] |
| 2016-01-11 | Miska (J. Laako): undecoded MQA 44.1/24 noisier than a 16-bit conversion; an optimal 120/18 FLAC smaller | [miska-2016] |
| 2017 | Universal (Feb), Sony, Merlin; Rullgård's bitstream and renderer-filter extraction from Bluesound firmware; XiVero hypothesis paper (Mar); Archimago's filter measurements and blind test; Linn "MQA is bad for music" | [wiki-mqa], [rullgard-mqa], [xivero-2017], [archimago-2017-07], [linn-2017] |
| 2021-03/04 | GoldenSound publishes test material through a distributor, measures Tidal's MQA versions; MQA replies ("All that glitters is not gold(en)", four appendices) | [goldensound-2021], [mqa-reply-2021] |
| 2023-04-03 | MQA Ltd enters administration | [wiki-mqa], [search-mqa-admin] |
| 2023-09-19 | Lenbrook (Bluesound/NAD) acquires MQA's assets including SCL6 | [wiki-mqa], [search-mqa-admin] |
| 2024-06-05 | Lenbrook Media Group forms MQA Labs: AIRIA (= SCL6, ex "MQair"), FOQUS (ADC side), QRONO (DAC side) | [audioxpress-2024] |
| 2024-07-24 | Tidal drops MQA in favour of FLAC | [wiki-mqa] |
| 2025-01 | QRONO d2a filters shown: weak minimum-phase at 48k, near-NOS at 192k (Archimago's reading) | [archimago-2025] |

## 2. The claims (vendor, class (c))

From Stuart's 2016 Q&A [sph-mqa-qa] and later material:
- **Time-domain:** steep linear-phase filters in ADCs and DACs cause "temporal blur"; listeners' temporal acuity
  "beats" the Fourier uncertainty; MQA designs "complementary" sampling and reconstruction kernels, encoder and
  decoder, so the end-to-end impulse response is short. Quoted figures (as reported by critics): total impulse
  response ≈ 50 µs against ≈ 500 µs for a standard 24/192 chain (Sound on Sound, quoted by [archimago-2017-02]); "time
  smear of about 10 µs for existing digital recordings, with the aim of achieving 3 µs for newly recorded material"
  (quoted by [archimago-2017-09]). Stuart accepts that "16/44 already resolves to 220 ps" in timing (as summarised by
  [archimago-2018-02]), which agrees with dsp-01's Cramér-Rao computation.
- **Aliasing is acceptable:** "The existence of aliasing is not evil—it is after all the right signal reproducing at
  the wrong frequency"; and, crucially for this topic, Stuart's own footnote: "A/D converters commonly use steep
  half-band filters, which allow downward-aliasing into the region between 18 and 22kHz", tolerated "possibly ...
  because the human judges all signals between approximately 18 and 26kHz to have the same low pitch"
  [sph-mqa-qa, "Temporal blur in sampled systems"]. The patent family says the same: "We accept that aliasing may take
  place and are proposing to balance aliasing against 'time-smear' of transients" (WO2015/189533, quoted in
  [xivero-2017]).
- **Coding:** the music's spectrum and the recording's noise leave a "triangle" of information; everything inside
  is carried losslessly, the rest is noise; bits below ~18-19 "carry no useful information"; an undecoded file plays
  at ">15 bits"; the "signalling" sits "in the region of the 16th bit" for 16-bit compatibility (CD, AirPlay,
  automotive), and in most files is "reversibly and losslessly removable"; "MQA is completely different to MP3 ... it
  does not smear in time; it does not have a dynamically-varying frequency response and it does not introduce a
  signal-dependent noise floor" [sph-mqa-qa, "origami", "bit-depth"].
- **Authentication:** green ("MQA") and blue ("MQA Studio") indicators certify an unaltered, approved file [wiki-mqa].

## 3. The encoder as patented and as described by its authors

**The 2012 patent** [pat-wo2013186561] (Stuart called it "rather crude" and "quite old" in 2016 [sph-mqa-qa]; the
only primary description found of the band split and the buried data):
1. A 96 kHz noise shaper requantises the input to ~17 bits (Gerzon's 1995 96 kHz shaper "provides nearly five bits of
   perceptual improvement"; the patent argues a 16-bit 96 kHz channel with shaping is "entirely adequate").
2. A **lossless band-splitter** (Figure 4: lifting, i.e. integer-reversible) splits the 96 kHz signal into a 0-24 kHz
   (LF) and a 24-48 kHz (HF) signal, each at 48 kHz. Because the split is reversible on integers, its filters need not
   be sharp: perfect reconstruction comes from the lifting structure, not from band separation (as in a QMF bank with
   alias cancellation). Inference (class (f)): the LF output, which is what a legacy player hears, may contain
   aliased HF content that only the decoder's band-joiner cancels; §6 shows a measurement consistent with this.
3. The HF signal is **lossily compressed** to a few bits (1-3 in the examples) with a **lossless "touchup"** stream;
   the compressed bits go into the low bits of the top 16, the touchup into bits 17-24.
4. **Subtractive buried data** (Gerzon & Craven, JAES 43(1/2), 1995): the compressed HF bits are subtracted (in
   antiphase) before the LF noise shaper, so a legacy listener hears them cancel; for the 13-bit quantiser they act
   as subtractive dither (4.77 dB less noise than TPDF).
5. The decoder with all 24 bits recovers the 96 kHz input exactly; with only 16 bits, a lossy wide-band version;
   a legacy player plays the top 16 bits as ordinary 48 kHz PCM. Prior art acknowledged: Komamura (JAES 43(1/2), 1995),
   PCM-compatible wide-band coding with ADPCM of the HF band in 1-2 LSBs.

**The first public account, October 2014** [aes-9178] (read in full; class (c) for what it says of audibility). Same theory
as the 2019 paper below; what matters is what it claims and what it leaves out:
- **Folding.** The rule for a resampling filter: aliased products "will not be objectionable and downward aliases preferably
  remaining below an original noise-floor". The one worked case is **192 → 96 kHz**: folded components "at least 40 dB below" the
  recording's own filtered noise for images under 20 kHz, hence "innocuous" and their audible effect "miniscule".
- **44.1 kHz is named and not examined.** The method is offered "within a hierarchy of rates such as 44.1, 88.2, 176.4 and 352.8 kHz",
  with no filter, alias figure or caution for the 88.2 → 44.1 kHz step, although the patent filed four months earlier treats that step.
  The paper does not discuss how an undecoded file sounds or what it contains. §6.1 sets the measured files against the rule.
- **Filters.** Triangle sampling and triangle reconstruction with a minimum-phase flattener, as in 2019; "for much commercial source
  material something closer to a B-spline of order 4 or 5 has been found preferable". The kernel is chosen per track and may use
  "knowledge of the A/D converter or prior processing", the seed of "de-blurring" (§7); no method is given.
- **Resolution.** 18-20 bits suffice for distribution; the 96 kHz version "could be benignly quantized to 16 bits". "Lossless"
  refers to delivery of the encapsulated version, not to the 192 kHz original.
- **Audibility.** A blur of 10 µs "should ensure transparency"; listening tests "consistently show very positive results". No design,
  number of listeners or result is given.

**The authors' own account, 2019** [sc-jaes2019] (read in full; this is the theory MQA's sampling rests on, the
"novel sampling kernels" the 2016 Q&A leaves undescribed; the filters themselves are in the 2014 patent, next block):
- **B-spline sampling kernels.** Samples are taken through a B-spline kernel (order 1 = rectangle, 2 = triangle,
  ... → Gaussian), whose spectrum is sinc^order. B-splines obey **two-scale relations**: a spline-sampled signal at
  rate 2F becomes exactly the spline-sampled signal at F by convolving with binomial coefficients ((1,1)/2,
  (1,2,1)/4, (1,3,3,1)/8, (1,4,6,4,1)/16) and dropping every other sample. So "a spline-sampled signal at a low
  sample rate (for example 48 kHz) can be derived precisely from a spline-sampled signal archived at any
  power-of-two multiple", the "hierarchy". CIC decimators already approximate B-spline kernels ("a cascade of n
  integrator-combs can be used to implement a spline kernel of order n"; order 5-6 suffices for a 4th-5th order
  modulator's noise).
- **Reconstruction** is also a B-spline (order 2, linear interpolation, assumed throughout); triangle sampling plus
  triangle reconstruction gives a 4th-order B-spline end to end, 42 µs wide at 96 kHz, with 2.5 dB droop at 20 kHz
  (verified here: sinc⁴(20/96) = −2.52 dB [calc-bspline]). A maximally flat **minimum-phase FIR "flattener"** run at 2× corrects
  the droop (Table 3: 3rd-order flattening, 0.03 dB at 20 kHz, extent 5.5 samples; with a 5th-order sampling spline,
  0.13 dB, 8.5 samples).
- **Aliasing accepted on purpose.** "This new approach runs contrary to some conventional audio desiderata such as
  the complete elimination of aliasing." For a 192 kHz Ravel quartet recording resampled to 96 kHz with a (5,3)
  system, the folded components are "less than the kernel-filtered noise" and "at least 40 dB below for image
  frequencies under 20 kHz"; the audible effect is asserted to be "minuscule", supported by listening with
  recording professionals (no controlled test reported). Footnote 7 concedes that "in many chip converters, the
  ideal is further compromised by use of a half-band filter".
- **Real-world kernels:** 192 → 96 → 192 kHz with a **six-tap** downsampler and a **six-tap** upsampler (with
  flattening) at 192 kHz, 11 taps combined. Six taps is the length of the 5th-order two-scale relation
  (1,5,10,10,5,1)/32 and also of the patent's printed downsampler (next block); the paper does not say which. For the
  former (class (e)): −2.4 dB at 20 kHz and −49 dB at 76 kHz, the frequency that folds onto 20 kHz at 96 kHz. The
  same scheme one octave lower is another matter: at 88.2 → 44.1 kHz the frequency that folds onto 20 kHz is 24.1 kHz,
  and orders 2-6 attenuate it by only 7-22 dB while drooping 5-15 dB at 20 kHz [calc-bspline].
- **Flattening for legacy players.** "For compatibility with existing playback equipment, the signal's frequency
  response may be flattened using an invertible filter prior to consumer delivery"; new equipment "should invert the
  flattening filter" first. So the delivered PCM is not the spline samples but those samples through a flattener.
- **Data:** the convergence of peak spectrum and noise ("triangle") lies below 48 kHz in "more than 100,000 24-bit
  recordings", highest 60 kHz; the Ravel excerpt needs 930 kb/s on average against 9.2 Mb/s for 192/24. Target: an
  end-to-end "blur" under 10 µs, comparable to 4.5-6 m of air; new recordings at ≥ 352.8 kHz. The encoding kernel
  "may be chosen separately for each song ... on the basis of signal analysis but should be kept constant for that
  segment" (this is the render-filter index of §4-5).
- **Cross-family conversion** (96 → 88.2 kHz) is outside the method: they recommend conventional "severe filtering
  to suppress aliases" first, then the spline steps within a family.

**The 2014 encapsulation patent: the filters, printed** [pat-wo2015189533] (read in full; the primary technical source,
filed four months before the AES paper; class (c) for its listening claims, (a) for the arithmetic, checked here
[calc-mqapatent]):
- **Principle.** Encoder and decoder filters are designed "as a pair". The claimed quantity is the end-to-end impulse
  response (averaged over sampling phase): the time for the cumulative |h| to rise from 1 % to 95 % must not exceed
  five sample periods of the transmission rate, preferably three. Aliasing is bounded separately: "at least 32dB at
  frequencies that would alias to the range 0-7 kHz".
- **192 → 96 kHz example.** Downsampler, 6 taps: 0.0633, 0.2321, 0.3434, 0.2544, 0.0934, 0.0134. Upsampler (½, 1, ½).
  Corrector, 4 taps, minimum phase: 4.3132, −5.3770, 2.4788, −0.4151, preferably in the **decoder**, because in the
  encoder it raises downward aliasing. Computed: −2.3 dB at 20 kHz, −14.6 dB at 48 kHz, alias rejection 45 dB at
  20 kHz, 26 dB at 30 kHz, 0 dB at 48 kHz; duration of encoder plus corrector 2.66 periods, the patent's own figure.
- **"Infra-red" coding:** (1,2,1)/4 for a 2:1 step ((1,2,3,2,1)/9 for 3:1, (1,2,3,4,3,2,1)/16 for 4:1), i.e. the linear
  B-spline, with the same kernel for upsampling plus a flattener (for 176.4 → 88.2 kHz: 2.1451, −1.4365, 0.2914).
  "This is perhaps surprising", the patent says, but the same (1,2,1)/4 was "found to provide audibly good results when
  downsampling from 88.2kHz to 44.1 kHz".
- **Legacy flattener.** A minimum-phase filter in powers of z² only at the high rate (equivalently a filter at the
  transmission rate), so its response is symmetric about the transmission Nyquist and scales a wanted component and its
  alias equally. Printed example: 1.660575124/(1 + 0.6108508622 z⁻² + 0.0497242615 z⁻⁴). The decoder multiplies by the
  inverse, which "may be merged" into the upsampler; "its presence may be deduced" from factors in z⁻² alone (§5 does
  exactly that).
- **Filter choice per track.** The encoder analyses the ultrasonic noise (examples: "Take 5", whose noise rises
  42 dB between 33 and 55 kHz in its 176.4 kHz release, and "Brothers in Arms"), picks a steeper downsampler when the noise rises fast at the
  transmission Nyquist, and sends the choice as metadata. A decoder response **rising** by ≥ 2 dB at that Nyquist is a
  claim of the patent.

Alias rejection `dB(f) − dB(fs − f)` of the (1,2,1)/4 kernel by output frequency (computed; a legacy flattener or
any decoder filter cannot change these numbers):

| Output frequency | 5 kHz | 7 kHz | 10 kHz | 15 kHz | 18 kHz | 20 kHz | 21 kHz |
|---|---|---|---|---|---|---|---|
| 176.4 → 88.2 kHz | 42.0 | 36.1 | 29.8 | 22.5 | 19.2 | 17.2 | 16.2 dB |
| **88.2 → 44.1 kHz** | 29.8 | 23.8 | 17.2 | 9.1 | 5.1 | 2.5 | 1.3 dB |
| half-band ADC model, 88.2 → 44.1 kHz | > 100 | > 100 | 101 | 110 | > 100 | 101 | 25.9 dB |

At 44.1 kHz the 0-7 kHz figure (23.8 dB at 7 kHz) misses the patent's own 32 dB preference, which it states for the
96 kHz case. On real music the damage is smaller than the table suggests, because little lies above 22 kHz: with the
band powers of the 24/96 recording of `spectral-forensics.md` §1, folded over wanted power is −14 dB in 20-22.05 kHz,
−26 dB in 18-20 kHz, −45 dB in 14-18 kHz and below −75 dB under 14 kHz; for a 12 dB/octave spectrum −2.9, −8.6, −17.5
and −35 dB [calc-mqapatent]. **Shipped 44.1 kHz files do not use this kernel for their undecoded layer: they leak more**
(measured, §6.1).

**MQA's 2021 reply to GoldenSound** [mqa-reply-2021] adds two vendor statements of interest here: the system "is
based on a hierarchy of modified B-spline kernels", and "to make the step from 1x (44.1 or 48 kHz) content to the
hierarchy we use a very specific low-blur interpolator that precisely matches the encoder" which "the blog confused
with an aliasing defect"; and that within its "performance envelope" MQA introduces no "detectable downward aliasing".
The reply attributes GoldenSound's results to test signals with ultrasonic levels "100 times higher than in music",
"10x encoder overload" and ignored encoder warnings, of which it quotes "Audio invalid – Excessive alias" (class (c); GoldenSound's part 2
disputes this). It also names two encoder modes: "MQA" when input and transmission rates are equal, "MQL" when the
input rate is higher and the folds are used; a 44.1 kHz source is thus filtered ("deblurred") but not folded.

**The 2016 description** [sph-mqa-qa, "Tutorial: music origami"]: two kinds of fold. An "E" (encapsulation) fold
halves 192 → 96 kHz and stores the content above a point "P" lossily below the noise; an "L" fold halves 96 → 48 kHz
and buries the 24-48 kHz band losslessly "within the noise floor below 24 kHz". "Novel sampling kernels ... which
provide tight time resolution" and "fractional-bit lossless coding" are mentioned without detail (the 2019 JAES paper,
above, gives the kernels). The scheme is hierarchical: 352.8 kHz needs three folds; a 96 kHz source only the L fold.

**What this means in numbers (critics' estimates, class (d)/(b)):** 17 audio bits + 7 data bits at 96 kHz (XiVero's
reading [xivero-2017]); "13 to 15 bits" effective for the undecoded layer, "17 bits at 96 kHz" decoded, the 24-bit
original "never recovered" (Benchmark [benchmark-2016]); Wikipedia: high-frequency noise in the three LSBs of the
16-bit layer, "effectively 13 bits" [wiki-mqa]. MQA's answer: >15 bits undecoded, noise "frequency shaped to minimise
audibility", and the decoded noise floor "should not be increased anywhere there is music signal" [sph-mqa-qa].

## 4. The bitstream (reverse engineered)

Rullgård's description [rullgard-mqa, `mqa.rst`], names aligned with strings in the decoder binary:
- The MQA bitstream is the **XOR of one bit from each left/right sample pair**, the bit's position within the 24-bit
  sample being 8-15 (counted from the LSB, i.e. around the 16th bit from the top: Stuart's "region of the 16th bit").
- Packets: 4-bit type (hole, reconstruction = "touchup data for the audio base band", data, terminate,
  authentication, datasync, metadata, key), payload, 4-bit CRC.
- **datasync** opens with the 36-bit magic `0x11319207d` and carries `orig_rate` and `src_rate` (2-bit base 44.1/48/64
  kHz × 2^k, k = 0-7), **`render_filter` (5 bits: the index of the upsampling filter)**, `render_bitdepth`
  (dither depth in the render stage: 20, 18, 16 or 15 bits), authentication level (≥ 9 = "Studio"/blue), a type-0
  item with `stage2_dither` (pseudo-random dither on/off) and a gain index, and optionally a Salsa20 IV used to
  descramble "bits 16-21 of the audio data".
- **authentication**: 3072-bit RSA-encrypted block with a BLAKE2s hash of the top 16 bits after stage 1 and hashes of
  the low 8 bits; a file whose low bits were truncated can still show a light if one of the 9 provided LSB hashes
  matches (consistent with GoldenSound's finding that a file with ~30 % of its bits truncated still lit blue
  [goldensound-2021, 14:03]).

**The marker, stated exactly** [rullgard-mqa, `mqascan.c`; checked in `scripts/mqa_headers.py`]. For each sample n take
b[n] = bit p of L XOR bit p of R of the 24-bit words, bit 0 being the least significant. Fields are sent least significant bit
first. A datasync packet is the 4-bit type 5 followed by the 36-bit magic 0x11319207d, so the word to search for is the 40-bit
**0x11319207d5**. (`mqa_pair_measure.py` prints 0xbe0498c88: the same 36 bits read in the other direction.) The next fields
are, in order: stream-position flag 1 bit, pad 1, `orig_rate` 5, `src_rate` 5, `render_filter` 5, unknown 2,
`render_bitdepth` 2, unknown 4, `auth_info` 4, `auth_level` 4, item count 7; each packet ends in a 4-bit CRC.

**How sure is a hit?** (class (e))
- By chance, 36 given bits turn up once in 2³⁶ positions: 0.3 % of ten-minute 44.1 kHz tracks would show one false hit
  somewhere in the eight bit positions. "Exact" therefore needs a rule: **two or more hits, or one 40-bit hit with a
  plausible header.** One bare 36-bit hit is not proof.
- **Detection:** 27 of 27 readable MQA files (first 3.5 MB of each; 24-bit and MQA-CD) were found, with 10 to 95
  hits each, always in bit 8 and always with a plausible header [calc-mqaheaders].
- **False alarms:** none in 1,223 ordinary files (nearly the whole of one library, whole tracks, 44.1 to 192 kHz, 2.4·10¹¹ bit positions over
  all 24 bits) [calc-payload]. Two more files had the marker many times, and are the two whose tags say MQA. The first 32 bits alone matched 56 times, where coin tosses predict 55.6: audio
  bits behave as random here, so about 3.5 false hits must be expected of the 36-bit magic in such a scan, and 0.2 of the 40-bit word. The count supports the rule; it does not replace it.
- **What defeats it:** any change to the samples (volume, EQ, dither, resampling), or a mono sum. An MQA file that has been
  processed is no longer detectable, and no longer decodable either.

**What the headers of 27 real encodes say** [calc-mqaheaders, `scripts/mqa_headers.py` + `.out`; all from 2L]:

| Render index | Files | Encoder versions and dates |
|---|---|---|
| 6 | 20 | 2.3.2 (April and July 2017) to 2.3.3 (May 2018); all from 352.8 kHz |
| 8 | 3 | 2.1.0 (April 2016); 2.3.3 (July 2018), for encodes from DSD128 |
| 4 | 4 | 2.3.3 (2018): from 44.1 kHz (twice), 96 kHz, and one from raw DXD |

(27 files, not 27 recordings: several are the 24-bit and the CD version of one track.) The index therefore varies between files,
and even between encodes of one performance: a session take was encoded with index 4 from its raw DXD and index 8 from its
DSD128 versions. The 24-bit files carry authentication level 9, the MQA-CDs and the session take level 4.

## 5. The decoder: core unfold and the renderer

The **core decoder** (in software players: Tidal, Roon, Audirvāna) undoes the L fold to 88.2/96 kHz; a **renderer**
(in the DAC) does the E unfolds and upsamples to 176.4-384 kHz with a filter selected by `render_filter`, then
requantises with dither at `render_bitdepth` [rullgard-mqa; goldensound-2021, 04:38-05:00]. Archimago measured these
filters on ESS-based renderers (AudioQuest Dragonfly, Mytek Brooklyn): MQA programs the ESS chip's custom FIR slots;
the Brooklyn's default 96 kHz filter equals MQA's typical one [archimago-2017-07].

**The 16 renderer filters, computed here** [calc-mqarender, `scripts/mqa_render_filters.py` + `.out`] from
Rullgård's coefficients (x2 kernel: 96 → 192 kHz; gains normalised so DC = 0 dB; "image" = gain at 96 − f, i.e. the
image of an input tone at f):

| Filter | Taps (x2) | 20 kHz | 30 kHz | 40 kHz | 48 kHz | image of 20 / 30 / 40 kHz | group delay 1k / 20k | zeros inside unit circle |
|---|---|---|---|---|---|---|---|---|
| 0 | 11 | −0.09 | −0.99 | −3.83 | −6.12 | −11.1 / −5.7 / −5.5 | 3.6 / 5.0 µs | 80 % |
| 1 | 8 | −0.06 | −0.41 | −1.49 | −3.17 | −17.8 / −10.6 / −5.8 | 3.6 / 4.5 µs | 71 % |
| 2 | 8 | **+0.05** | **+0.85** | **+2.83** | **+3.91** | −7.3 / **+0.3** / **+3.6** | 1.4 / 0.8 µs | 86 % |
| 3 | 7 | −0.02 | −0.25 | −0.89 | −1.63 | −9.6 / −4.8 / −2.6 | 2.3 / 2.9 µs | 83 % |
| 4 | 6 | −0.55 | −2.11 | −4.69 | −6.60 | −13.7 / −9.3 / −7.7 | 4.0 / 5.2 µs | 80 % |
| 5 | 7 | −0.13 | −0.86 | −2.51 | −3.68 | −8.6 / −4.8 / −4.0 | 2.6 / 3.5 µs | 67 % |
| 6 | 10 | −0.26 | −1.67 | −4.87 | −7.44 | −16.7 / −10.2 / −8.3 | 4.7 / 6.5 µs | 89 % |
| 7 | 8 | −0.76 | −2.89 | −6.63 | −9.24 | −13.6 / −9.9 / −9.5 | 4.6 / 6.0 µs | 71 % |
| 8 | 11 | −0.06 | −0.77 | −3.00 | −4.80 | −11.9 / −5.9 / −4.8 | 3.5 / 4.7 µs | 90 % |
| 9 | 11 | −0.11 | −1.13 | −3.77 | −5.52 | −10.3 / −5.5 / −5.3 | 3.5 / 4.9 µs | 90 % |
| 10 | 19 | −0.07 | −1.65 | −6.67 | −8.62 | −13.6 / −6.6 / −8.3 | 5.3 / 7.7 µs | 89 % |
| 11 | 12 | −0.12 | −1.29 | −4.83 | −8.02 | −19.7 / −11.1 / −8.6 | 5.4 / 7.4 µs | 73 % |
| 12 | 13 | −0.18 | −1.82 | −6.56 | −11.41 | −26.9 / −22.5 / −14.7 | 6.4 / 9.0 µs | 83 % |
| 13 | 12 | −0.02 | −0.42 | −2.56 | −6.75 | −51.7 / −31.3 / −14.2 | 7.9 / 9.8 µs | 82 % |
| 14 | 20 | −0.00 | −0.10 | −1.78 | −6.89 | **−99.8** / −46.5 / −17.8 | 12.0 / 14.3 µs | 58 % |
| 15 | 10 | −0.26 | −1.69 | −4.91 | −7.49 | −16.6 / −10.2 / −8.3 | 4.7 / 6.5 µs | 89 % |

Findings (class (e)):
- **Every kernel is tiny**: 6-20 taps at 192 kHz (31-104 µs span), delays of 1-15 µs. The x4 and x8 kernels are the
  x2 kernel followed by one fixed interpolator, the same for all 16 filters (least-squares residual ≤ 1.5·10⁻⁸): x2 → x4
  is three-point quadratic Lagrange interpolation, (3, 8, 6, 0, −1)/8, which keeps the x2 samples; x2 → x8 is a fixed
  13-tap kernel that does not. The audio-band character is the x2 kernel's [calc-mqafactors].
- **They are not Nyquist (interpolating) filters** (no polyphase branch is a delta): the original 96 kHz samples are
  not preserved. Every kernel has an exact zero at 96 kHz (the image of DC), nothing more.
- **The audio band is almost untouched** (−0.0 to −0.8 dB at 20 kHz at a 96 kHz input; at 88.2 kHz multiply
  frequencies by 0.919). The 30-48 kHz band droops by 1-11 dB, and **images** of 20-40 kHz content land at 56-76 kHz
  only 3-20 dB down (filter 2 even boosts the 30-48 kHz band, +3.9 dB at 48 kHz, and its images: the rising decoder
  response the patent claims, §3). Only filters 13 and 14 reject the image of 20 kHz by 50-100 dB.
- **Minimum phase.** No zero lies further out than |z| = 1.03, and those above 1 are repeated zeros at z = −1 split
  by the coefficients' own 10⁻⁷ rounding (so the 58-90 % "inside" column counts rounding, not maximum-phase zeros)
  [calc-mqafactors]. Energy peaks at the first to fourth tap.
  These are what dsp-04 calls "short, leaky, near-minimum-phase" filters; at 96 → 192 kHz their images lie at
  48-96 kHz, ultrasonic, so the cost is ultrasonic image energy (IMD risk downstream, dsp-04 `slow-short-and-nos.md`
  §3), not audio-band error. Applied to 44.1/48k (MQA's 1× case, where Archimago saw the same type of filter on a
  Dragonfly [archimago-2017-06]), the same shapes would put their droop and images inside 20-28 kHz.

**The kernels are the patent's filters** [calc-mqafactors, `scripts/mqa_kernel_factors.py` + `.out`]. Dividing each x2
kernel into its factors (class (e)):

| What the publications predict | What the 16 kernels show |
|---|---|
| Reconstruction by a triangle, (½, 1, ½): two zeros at z = −1 [sc-jaes2019, pat-wo2015189533] | **all 16** have a double zero at z = −1, to the coefficients' precision (~10⁻⁷); 10 have a third, 3 of those a fourth |
| A legacy unflattener merged in, visible as factors in z⁻² only | **13 of 16** have such factors (zero pairs ±z matched to 10⁻⁵-10⁻⁸); not filters 2, 13, 14 |
| The printed unflattener 1 + 0.6108508622 z⁻² + 0.0497242615 z⁻⁴ (roots in z²: −0.514137, −0.096714) | **filters 0, 11 and 12 contain exactly this factor** (division residual 1.3-2.5·10⁻⁷) |
| A corrector with rising response that makes up the encoder's droop | the remainder rises 1.8-6.0 dB at 20 kHz and 5-20 dB at 48 kHz in the 12 filters with a falling unflattener |

So the firmware's filters and the patent describe one system, and each kernel reveals the legacy flattener its encoder
applied to the delivered 88.2/96 kHz signal. Filters 0, 11 and 12 share one flattener but differ in the rest (so do
7 and 8), which points to several encoder downsamplers with nearly the same in-band droop and different alias rejection,
as the patent's per-track choice by noise spectrum requires. Assuming a flat end-to-end response at 20 kHz, the implied
encoder droops run from about
−0.4 dB (filters 3, 4) through −1.7 dB (0, 11, 12) to −4.6 dB (filter 10): filter 10 pairs with the steepest encoder, the
"Take 5" case (inference, class (f)). The encoder kernels themselves cannot be recovered from the renderer alone.

## 6. What the undecoded and decoded signals contain: measurements and critiques

| Source (class) | What was done | Finding |
|---|---|---|
| Miska / J. Laako 2016 [miska-2016] (b, d) | 2L DXD original vs. its 44.1/24 MQA, as plain FLAC | undecoded MQA has "significantly less than 16-bit worth of resolution", MQA data visible as HF noise; mid-band noise no lower than 16-bit; a 120 kHz/18-bit FLAC keeps all content (to ~57-60 kHz) at 13 MB vs 16 MB for MQA; he wrote an "MQA-stripper" removing the noise LSBs |
| Benchmark / J. Siau 2016 [benchmark-2016] (c, from the patent) | analysis of WO2013186561 Fig. 7 | undecoded 13-15 bits at 44.1/48k; decoded 17 bits at 96 kHz; leaky "adaptive" filters alias; volume, EQ or room correction break decoding |
| XiVero 2017 [xivero-2017] (d) | hypothesis paper from patents | MQA lossy by definition; long linear-phase filters at 96 kHz do not limit "temporal resolution" |
| Rullgård 2017-2021 [rullgard-mqa] (b) | firmware reverse engineering | bitstream, authentication, 16 render filters (§4-5) |
| Archimago 2017-2018 [archimago-2017-07, archimago-2018-02] (b, d) | renderer impulse responses; "blurring" analysis | weak, short minimum-phase upsampling; minimum-phase filters add group delay, so MQA "probably worsens transient smearing" in the group-delay sense; blind test: no preference (dsp-05) |
| GoldenSound 2021 [goldensound-2021] (b, one uncontrolled case) | own music + test tones published through a distributor; Deezer copy bit-identical, Tidal MQA copy compared | the 44.1k MQA file differs from the master: overshooting transients, minimum-phase ringing, HF noise even in silence (a −60 dBFS 1 kHz tone gained HF noise ~45 dB below it and broadband noise ~65 dB below; in the hi-res-sourced version the HF noise was ~20 dB above the tone) [10:00-11:50]; **35 and 40 kHz tones of the 88.2 kHz master appeared at 9.1 and 4.1 kHz in the undecoded 44.1k layer, "barely attenuated"**; sweeps above 22 kHz folded back into the audio band; the first unfold moved them back but left a noise band around 25 kHz and artefacts to about −60 dB [17:05-18:30]; files with ~30 % of bits truncated still showed the blue light [14:03] |
| MQA's reply (c) [mqa-reply-2021; goldensound-2021, 30:46] | — | the encoder "is not configured" for such test signals, whose level above 22 kHz exceeds any known music; its warnings were ignored (§3); MQA removed the releases |
| Linn / J. Collinson 2017 [linn-2017] (c) | business critique | supply-chain monopoly, DRM-like control, licensing costs |

Computed context for the 9.1/4.1 kHz finding [calc-leaky, calc-mqapatent]: for an 88.2 → 44.1 kHz decimator the alias
gain of 35 kHz (landing at 9.1 kHz) and 40 kHz (at 4.1 kHz) is −9.9/−16.7 dB for a 2-tap box, **−19.9/−33.5 dB for the
patent's (1,2,1)/4**, −34/−42 dB for Lanczos-2 and about −105 dB for a 0.4535/0.5465 half-band. So tones that survive at
clearly visible levels are normal for MQA's filters and impossible for an ordinary decimator. The real layer, measured
next, gives about −17 dB at 9.1 kHz and (interpolated) −35 dB at 4.1 kHz: that explains the first tone as "barely attenuated" and not
quite the second, for which overload of the encoder, MQA's account, remains possible.

### 6.1 Real MQA files measured against their masters

The label 2L published test sets with the DXD original (352.8 kHz/24) and the MQA encode of the same edit; the Wayback
Machine keeps them [audio-2l]. An 8:1 decimator is linear, so at each output frequency the undecoded file is a weighted
sum of the master's direct band and its folded bands plus noise; the weights were solved by least squares over 7,384
and 15,468 frames [calc-mqapair, `scripts/mqa_pair_measure.py`, `.._056.out`, `.._053.out`] (class (e)). A control with
a known kernel is recovered to about 1 dB; the label's own CD-rate file serves as a second control. Both MQA files: sync
word found in bit 8 (58 and 130 times, none in the CD file), original rate 352.8 kHz, **render filter 6**, 18-bit render
dither, authentication level 9 ("Studio").

| Output frequency | 5 kHz | 7 kHz | 10 kHz | 12 kHz | 15 kHz | 18 kHz | 20 kHz | 21 kHz |
|---|---|---|---|---|---|---|---|---|
| Gain of the wanted content (both) | 0.00 | 0.00 | 0.00 | 0.00 | −0.01 | −0.05 | −0.06 | −0.1 dB |
| **Folded relative to wanted gain, 2L-056** | −30.6 | −23.6 | −13.7 | −9.7 | −4.3 | −1.3 | −0.4 | −0.2 dB |
| **same, 2L-053** | −31.0 | −22.6 | −14.1 | −9.6 | −4.3 | −1.3 | −0.4 | −0.2 dB |
| the patent's (1,2,1)/4 (§3) | −29.8 | −23.8 | −17.2 | −13.7 | −9.1 | −5.1 | −2.5 | −1.3 dB |
| the label's CD-rate file, 2L-056 | −71 | −70 | −70 | −70 | −48 | −37 | −41 | — |

- **One filter for both albums**, equal within 1 dB everywhere (but not for all encodes: next block). As a low-pass on the master it is flat to 22 kHz, −3 dB
  near 27.5 kHz, −14 dB at 34 kHz and about −33 dB at 44 kHz. Its impulse response is asymmetric: a main lobe of about
  40 µs, then ringing afterwards only; by the patent's 1-95 % measure 1.6 periods.
- **How much folds in music.** Folded over wanted power in 2L-053: −38 dB in 8-14 kHz, −21 dB in 14-18, −14 dB in 18-20
  and −4 dB in 20-22.05 kHz (2L-056: −53, −28, −12, −2 dB). In 2L-053 the folded part exceeds the layer's own noise from
  about 10 kHz up, by 8-11 dB at 12-14 kHz; in 2L-056 it stays under the noise up to 19 kHz.
- **The noise.** What is not a linear copy of the master is the same in both albums: about −139 dBFS/Hz at 5 kHz (the
  level of plain 16-bit TPDF dither, −139.7), −134 at 10 kHz, −125 at 16 kHz and −115 at 20 kHz. The CD-rate file, with
  noise-shaped dither, is 8-18 dB quieter at 5-14 kHz and up to 3 dB noisier at 18-21 kHz. Below 4 kHz the method's own
  alignment error dominates, so no figure is given.
- **What a decoder can undo.** The layer is the low half of a band split; the buried data hold the other half, and a
  split of this kind lets the decoder cancel the folding (class (a) for such splits, (c) that MQA's does). These
  figures therefore describe undecoded playback only.

**Checks** [calc-mqapairchecks, `scripts/mqa_pair_checks.py` + `.out`] (class (e)):
- *Is the folded term real?* Replacing the folded regressors by the same ones taken 200 frames away gives −38 to −58 dB
  at 7-21 kHz in 2L-056, against −23.6 to −0.2 dB with the right ones. The two halves of the excerpt agree within
  0.2 dB from 7 kHz up. Fitted on one part and tested on another, the folded term lowers the error by 2-6 dB at 12-21.9 kHz;
  for the label's CD-rate file by nothing (0.0 dB).
- *Is the master the source of the encode?* For 2L-056 it explains 99.99 % of the layer's power up to 14 kHz, 97.6 % at
  18 kHz and 85 % at 21.9 kHz (the rest there is the layer's noise), and the delay is constant through the file. The CD-rate
  file is explained equally well, so all three come from one edit.
- *Below 5 kHz* the ratio is under the null level and means nothing; read those columns as "no more than".
- *Near 22.05 kHz* the ratio must tend to 0 dB for every decimator, because the two frequencies meet there. The values at
  20-21 kHz are therefore weak evidence of a leak; **the informative ones are at 10-18 kHz**, where an ordinary half-band is below −100 dB.

**More encodes: the folding follows the encoder version, not the render index.** Five further encodes were measured the same way:

| Encode (same method) | Encoder, date | Render index | 10 kHz | 12 kHz | 14 kHz | 16 kHz | 18 kHz | 20 kHz | 21 kHz |
|---|---|---|---|---|---|---|---|---|---|
| 2L-056, 2L-053 | 2.3.3+862, Jan 2018 | 6 | −14 | −10 | −6 | −3 | −1.3 | −0.4 | −0.2 |
| 2L-106 | 2.3.3+932, Apr 2018 | 6 | −13 | −9 | −5.5 | −2 | −2 | −1.3 | −0.5 |
| JGH take, from raw DXD | 2.3.3+951, Jun 2018 | 4 | −14 | −8 | −6 | −4 | (−1) | — | — |
| JGH take, DSD128 made from DXD | 2.3.3+951, Jul 2018 | 8 | −13 | −8 | −5 | −3 | (0) | — | — |
| **2L-125** | 2.3.2+667, Apr 2017 | 6 | < −17 | −23 | −26 | −26 | −24 | −12 | −6 |
| **2L-106, the same master as above** | 2.1.0, Apr 2016 | 8 | < −29 | < −33 | < −35 | −30 | −20 | −10 | −7 |

(dB, folded relative to wanted. "<" marks values at the null level; brackets and dashes, where the master explains under 1 % of the
layer and the estimate scatters by several dB.) Reading:
- The cleanest pair is 2L-106: one master, two encodes. The 2016 one folds like a gentle ordinary decimator (wanted
  content −1.0 dB at 21 kHz, −3.0 dB at 21.9 kHz); the 2018 one leaks into the whole top octave and is flat to 22 kHz.
- Render indices 4, 6 and 8 occur with the leaky response, and 6 and 8 also with the steeper one. **The index says nothing
  about the undecoded layer.**
- All five encodes by version 2.3.3 leak, both older ones do not. Seven encodes from one label suggest a change of encoder
  between April and December 2017; they do not prove it, since the operator's settings may have changed instead (class (f)).
- 2L-125 is a weaker pair: its layer is 1.6 dB louder than the published DXD file and at 1-3 kHz only about 99 % explained by it, so it was
  probably made from another master of the same recording. That lowers precision, not the 20 dB difference at 12-14 kHz.

**Against the inventors' own rule.** Their 2014 paper wants downward aliases below the recording's original noise floor, and shows it for 192 → 96 kHz
[aes-9178] (§3). At 44.1 kHz the 2018 encodes do not keep to that in every case: in 2L-053 the folded part is above the layer's noise from about 10 kHz up, and that layer's
noise already includes MQA's buried data. In 2L-056 it stays below up to 19 kHz, because that music has little above 22 kHz. The table's
figures are ratios of gains and the paper's 40 dB is a level against noise, so the two must not be subtracted from each other. The older encodes show that much weaker folding was possible
with MQA's own encoder. The paper's claim is thus not refuted for its example; it does not carry over to the undecoded 44.1 kHz layer.

**No fold, but not a copy: a 44.1 kHz original.** 2L-120 (header: original rate 44.1 kHz, index 4) was compared with the label's CD-rate file. The gain is
0 dB to 5 kHz, but the phase, after removing a constant delay, lags by 4° at 5 kHz, 15° at 7 kHz, 58° at 10 kHz and 113° at 12 kHz: a dispersive
filter separates the two files. That fits MQA's statement that a 1× source is "deblurred" though not folded (§3), but the
two files may also have been made by different rate converters, so the cause is not established. Above 14 kHz the CD file's
own dither spoils the estimate.

- **Limits.** Seven encodes, five recordings, **one label**, 352.8 → 44.1 kHz. They show what MQA's encoder did in these cases and that it did not
  always do the same. They cannot show what share of the MQA catalogue leaks, what other labels' encodes do, or
  anything about audibility. The excerpts are 43-60 s long, and nothing below 5 kHz was resolved.
- **Independent support.** Stereophile measured the undecoded and decoded signals of 2L files: Atkinson found the undecoded noise
  floor rising above about 12 kHz to a peak at 20-22 kHz [sph-inside-mqa], as here; Austin found the noise added by a decoded file rising from
  about 10 kHz, by 10 dB at 20 kHz and over 20 dB by 30 kHz [sph-mqa-tested2]. Neither measured the folding.

**Settled by the evidence above (b):** MQA is not lossless with respect to a 24-bit master; the undecoded layer has
more noise than a dithered 16-bit conversion above about 10 kHz and contains in-band aliases of ultrasonic content (strong from 10 kHz up in five of
seven encodes tested, only above 18 kHz in the other two); the renderer
filters are short and leaky; authentication does not detect LSB truncation. **Contested:** whether the decoded
result sounds better or different (vendor and early press yes; the blind tests in dsp-05 found no preference).

## 7. "Temporal blur" and "de-blurring", examined

- **Aliasing and timing, in the inventor's words.** Asked in 2018 whether aliasing disturbs timing, Stuart answered that B-spline kernels keep the
  **centre of gravity** of a pulse exactly in place whatever its position between samples (the Strang-Fix conditions), that the leading edge
  may move by about 2.6 µs, and that "aliasing cannot be a problem if there are no signals to alias" [sph-mqa-aliasing] (class (c)). The first
  point is a true property of B-splines and, as the interviewer notes, of the sinc as well: it is no advantage over ordinary PCM.
- **No standard definition, but a patent one.** "There is no standard measure for temporal blur but we believe our use of the term is clear and
  intuitive" (Stuart, as quoted in [archimago-2018-02]). The quoted "50 µs vs 500 µs" and "10 µs" figures are
  impulse-response durations of the end-to-end filter chain by some unstated threshold. The patent does define one: the
  1 %-95 % rise time of the cumulative |h| (§3). By it the 6-tap system lasts 2.7 transmission periods (28 µs at 96 kHz)
  and a 131-tap half-band 21 periods (computed). It measures filter length; that shorter is audibly better is asserted
  from the inventors' listening, with no controlled test in the patent or in the 2014 and 2019 papers. By this metric any long sinc
  scores as badly as possible, which says nothing about audibility (dsp-05).
- **What it can mean, and what is measurable** (class (e)/(f), consistent with dsp-01 and dsp-04): (i) the duration of
  the band-edge ring of the chain, which is set by the transition widths, and is short at 96 kHz+ for any filter
  (dsp-04 computed 3-96 µs for later stages); (ii) group-delay dispersion, which a minimum-phase short filter
  *increases* in the top octave (Archimago's argument); (iii) timing resolution, which is not limited by the sample
  rate at all (dsp-01: ~200 ps at 16/44.1). Only (i) is reduced by MQA's renderer, and only for content near the band
  edge; a 96 kHz linear-phase chain already rings for tens of µs at ~45 kHz.
- **"De-blurring" of the ADC** (correcting a known converter's filter, Wikipedia: "starts with the ADC, either by a
  known make and model or by analyzing artifacts in the recording" [wiki-mqa]) is the one part with a sound idea
  under it: a known in-band phase or droop can be equalised (§ `adc-and-decimation-chains.md` §7 computes this for an
  analog filter). No public evidence shows MQA did it for a catalogue, how the ADC was identified, or with what error.
  FOQUS (2024) re-markets the idea as an ADC-side product [audioxpress-2024].

## 8. Successors

- **SCL6 → "MQair" → AIRIA (2024):** an adaptive codec scaling "seamlessly from full lossless to very lossy rates"
  (20 Mbit/s to below 200 kbit/s, up to 384 kHz, for Bluetooth/UWB/Wi-Fi) [audioxpress-2024, wiki-mqa]. Technical
  detail unpublished.
- **FOQUS:** ADC-side processing against "time smearing" [audioxpress-2024]. **QRONO d2a / dsd:** DAC-side filters
  "optimised for the musical spectrum of each input sample rate" and a DSD→PCM converter; the published impulse
  plots show a short minimum-phase filter at 48 kHz and near-NOS behaviour at 192 kHz (Archimago's reading,
  [archimago-2025]). Lenbrook says these "neither require nor result in MQA encoded files" [audioxpress-2024].
- Tidal, MQA's main outlet, dropped it on 2024-07-24 [wiki-mqa]: MQA files are now a legacy-library question.

## 9. What our chain should do with an MQA stream

Ranked, class (f) judgement built on §4-6:
1. **Detect it** (cheap; no false alarm in the test of §4): the 40-bit word in the L⊕R bit at positions 8-15, accepted on two hits or one with a
   plausible header. Log `orig_rate`, `render_filter` and the encoder tag; a file without the word is ordinary PCM, or an
   MQA file somebody has processed.
2. **Play an MQA 44.1/48k file as what it is**: 13-16 effective bits, a top band that may contain aliased
   ultrasonics, HF noise from buried data. Use an early-rolloff (apodizing) reconstruction that removes ≥ ~19-20 kHz
   strongly: this is exactly HQPlayer's documented response, poly-sinc-mqa ("for cleaning up MQA encoded content",
   later "MQA or MP3 encoded content in order to clean up high frequency noise"; corner ≈ 18.4 kHz, dsp-09). The
   measurement of §6.1 supports the corner for the leaky encodes: above 18 kHz folded and wanted content pass within 1.3 dB of each other.
   For the steeper ones it removes little but noise. The
   aliases below it cannot be removed by any filter: they are in band.
3. **Do not emulate the renderer.** The 16 filters are known and could be applied, but they are leaky by design
   (images 3-20 dB down); our long filters are strictly more accurate on the decoded 88.2/96 kHz signal. If a user
   wants "the MQA sound", offering filter index n as a labelled option is a few lines; it should not be a default.
   A core-decoded 88.2/96 kHz stream without rendering is flat by design (the legacy flattener is in it), so a normal
   long filter needs no correction; the only trace is the flattener's short minimum-phase ring near 44-48 kHz.
4. **Decoding**: the core unfold is proprietary, licensed and not open; Rullgård's `mqadec` wraps a vendor binary.
   Our chain should not decode. If a user feeds the output of a licensed software core decoder (88.2/96 kHz), treat it
   as ordinary 2× PCM with a long filter; GoldenSound's advice (first unfold in software, then a normal good filter,
   no MQA rendering) matches this [goldensound-2021, 27:15-27:50].
5. **Stripping the buried-data noise** (Laako's "MQA-stripper"): possible only where the buried data are
   separable without decoding; MQA says the signalling is "reversibly and losslessly removable" in most files. A
   truncation/re-dither to 16 bits with a good shaper removes the visible LSB noise but not the noise or aliases
   folded above bit 16; measure before shipping (Experiment M1 in `ideas-and-open-questions.md`).

## 10. Open questions and limits

- Why the undecoded layer's filter differs between encodes (§6.1: it goes with the encoder version, not with the render index), what other
  labels' files show, and its exact coefficients (§6.1 gives the response, not a factorised design).
- What filter separates a 1× MQA encode from the CD-rate file of the same recording.
- What "touchup" and "stage 2 gain/dither" do exactly; what the Salsa20-scrambled bits are.
- All numbers on the renderer filters assume Rullgård's extraction is complete and that the renderer applies them
  as plain FIRs (his `mqarender` calls the vendor library, so this was not checked here).
