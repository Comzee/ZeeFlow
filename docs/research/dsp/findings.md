# Headline findings, topic by topic

Level 0, second page: the conclusions drawn from these across topics are on the map, [README.md](README.md). Each line
is a finding as its topic states it, with where it is proved; "computed" means a script in that topic's `scripts/`
produced the number. Every topic was examined a second time.

## 01 Sampling theory ([level 1](01-sampling-theory/README.md)) · examined
A second check found 18 errors or over-statements; none reverses a recommendation; every script reproduced.
- **Filter length is set by transition width and depth, not by the design method.** The best possible equal-ripple
  linear-phase filter obeys δ ≈ e^(−πD/2)/(π√D) with D = taps × transition width / fs. This law is published (Fuchs;
  Shen and Strang 1999; Eremenko and Yuditskii 2007, 2011), not ours. A Kaiser window is asymptotically 6.02 dB from
  the optimum, which is 7 % more taps at 100 dB and 3 % at 200 dB. A minimum-phase filter can be 20 to 25 % shorter.
  At 705.6k a million taps buys an 8.8 Hz transition at 200 dB and nothing else.
  → [time-frequency-limits.md](01-sampling-theory/time-frequency-limits.md)
- **The band a long filter preserves is part alias.** In the 20 to 22.05 kHz band of a 44.1k file the alias is 13 to
  16 dB below the true content with a classic half-band ADC decimator, and only 4.5 to 8.4 dB below with the
  asymmetric filters of several current chips (models of datasheet corners, not measured recordings). No linear
  filter removes it: the best (Wiener) gain over droop-corrected pass-through is 0.4 to 1.8 dB across five modelled
  ADC filters, for stationary content. → [oversampling-and-reconstruction.md](01-sampling-theory/oversampling-and-reconstruction.md)
- **Timing resolution is not the sample period.** The bound is 1/(2π f_rms √SNR), unchanged by sampling: about 200 ps
  for a full-scale transient in a 16-bit 44.1k file (computed). Separating two events is a different limit, about
  100 µs at 20 kHz. → [time-frequency-limits.md](01-sampling-theory/time-frequency-limits.md), [beyond-bandlimited.md](01-sampling-theory/beyond-bandlimited.md)
- **Upsampling does not lower in-band noise density, and dithered audio gets no 1/R² gain from oversampling** (now
  proved or computed). The sample peak of our 705.6k output is the true peak within 0.04 dB.
  → [error-bounds.md](01-sampling-theory/error-bounds.md), [converter-chain.md](01-sampling-theory/converter-chain.md)
- Sampling without band-limiting, finite rate of innovation, generalised and bandpass sampling:
  [sampling-without-bandlimiting.md](01-sampling-theory/sampling-without-bandlimiting.md),
  [finite-rate-of-innovation.md](01-sampling-theory/finite-rate-of-innovation.md), [generalised-sampling.md](01-sampling-theory/generalised-sampling.md),
  [bandpass-sampling.md](01-sampling-theory/bandpass-sampling.md).
- Not settled: what real 44.1 kHz catalogues contain at 20 to 22.05 kHz (all alias figures are models).
  [examination.md](01-sampling-theory/examination.md)

## 02 FIR design and very long filters ([level 1](02-fir-design-long-filters/README.md)) · examined
- **A windowed sinc's transition width at a given attenuation is a property of the window alone,** not of the length
  (checked to 0.3 % against full designs). → [window-method.md](02-fir-design-long-filters/window-method.md)
- **The best possible length is a theorem:** A = 13.64·D + 10 log10 D + 9.9 dB for an equal-ripple linear-phase
  filter (D = taps × transition width / fs), published by Fuchs, Shen and Strang, and Eremenko and Yuditskii, not a
  result of this project. A Kaiser window sits exactly 6.02 dB below it: 6.5 % more taps at 100 dB, 3.2 % at 200 dB,
  2.5 % at 260 dB. A minimum-phase filter needs about 24 % fewer taps (computed on two designs). The first version's "0.3 dB per doubling of taps" was false. Relaxing the passband ripple saves 28 % more
  taps, but such a filter cannot return the input samples unchanged. → [tap-count-laws.md](02-fir-design-long-filters/tap-count-laws.md),
  [constrained-and-structured-designs.md](02-fir-design-long-filters/constrained-and-structured-designs.md)
- **A flat-top window (HFT248D) costs 53 % more taps than a Kaiser window at 200 dB and 22 % at 260 dB.** The parametric windows (ultraspherical,
  DPSS, Dolph-Chebyshev, Kaiser) lie within 1.4 to 3.5 % of each other; the ultraspherical is the best, not the DPSS.
  → [window-method.md](02-fir-design-long-filters/window-method.md)
- **sinc-Mx's million taps buy the band from 20.0 to 21.02 kHz** (−3 dB at 21.024 kHz, measured by a third party), which a 12,207-tap filter also passes.
  → [hqplayer-filters-analysed.md](02-fir-design-long-filters/hqplayer-filters-analysed.md)
- **Below the passband edge every flat filter gives the same output, sample for sample;** length matters only for
  content in the last hertz below Nyquist. → [million-tap-class.md](02-fir-design-long-filters/million-tap-class.md)
- **A million-tap kernel built in double the ordinary way is good to about −265 dB,** and one operation is to blame:
  the rounding of the sine's argument. With that reduced exactly a cosine-sum kernel reaches −315 dB (built), a
  Kaiser kernel only −293 to −298 dB (the Bessel argument) unless the window is rewritten; computed in 80 bits and
  rounded once, any of them reaches −329 to −334 dB. → [design-numerics.md](02-fir-design-long-filters/design-numerics.md)
- **Chord's WTA window:** the first version's "behaves like a Hann window" is withdrawn; Watts' published figures are
  consistent with each other and with topic 09's fit of a flat centre of about 60 %.
  → [million-tap-class.md](02-fir-design-long-filters/million-tap-class.md)
- **The best candidate is a right-sized filter:** 12,207 taps, identical to a million-tap filter of sinc-Mx's class to −260 dB below 21 kHz,
  pre-ringing 5 ms instead of 160 ms at −100 dB, latency 8.7 ms instead of 743 ms; it differs only in the 21.0 to
  22.05 kHz band. From topic 04's census the music in that band is estimated at −82 dBFS in the median track, above
  a 24-bit floor, so its listening test is still needed. A Nyquist-centred variant (6,111 taps, 4.33 ms latency,
  input samples returned exactly) leaves images up to 23.1 kHz, estimated at −102 dBFS for the median track.
  → [candidates-and-open-questions.md](02-fir-design-long-filters/candidates-and-open-questions.md)
- Not settled: relaxed-passband designs at 10^5 to 10^6 taps and 260 dB (none published, none computed); every claim
  that filter length is audible. Four older computations were not re-run. [examination.md](02-fir-design-long-filters/examination.md)

## 03 Multirate structures and SRC code ([level 1](03-multirate-structures-and-src-code/README.md)) · examined
Figures marked measured come from the libraries themselves, built and run here.
- **Seven open libraries have a setting that is 24-bit transparent at 44.1k → 705.6k; no operating system default
  is.** Measured worst image of 0 to 20 kHz: SSRC −239 dB, KFR −215, libsoxr 32-bit −205 and VHQ −181, rubato −200,
  r8brain default −175, PipeWire top quality −157, libsamplerate best −147.5; against Android default −87, PipeWire
  default −81, PulseAudio default −44, FFmpeg default −25 dB. → [comparison.md](03-multirate-structures-and-src-code/comparison.md)
- **r8brain falls 20 to 36 dB short of its own setting at 16x and above, both up and down, since version 7.4:** a speed
  change makes its planner use half-band filters meant for chains that start with ×3. A one-condition change restores
  it (−177 → −214 dB for a 21 kHz tone at 16x). Deliberate for speed; the loss is not documented. → [code-libraries.md](03-multirate-structures-and-src-code/code-libraries.md)
- **libsoxr's 16-bit dither is broken where `unsigned long` is 32 bits (all Windows builds, 32-bit Linux):** the last
  seven of every 16 samples get no dither, so a 2.3 LSB sine has a 3rd harmonic at −32 dB (confirmed by compiling its own
  routine; reported in 2023). Float and 32-bit output, and all our measurements, are unaffected.
  → [code-soxr-and-sox-rate.md](03-multirate-structures-and-src-code/code-soxr-and-sox-rate.md) §9
- **libsoxr's structure is the model design:** the sharp filter at the lowest rate in an FFT stage, then cheap
  stages sized from an attenuation budget. → [code-soxr-and-sox-rate.md](03-multirate-structures-and-src-code/code-soxr-and-sox-rate.md)
- **In the cheapest cascade the first stage is ×2 and carries the bill:** a search over every factorisation finds 5
  to 7 times fewer multiplies than one stage at ×16; three stages are within 4 % of the best. A CIC filter fed at
  88.2 kHz loses 10.5 dB at 20 kHz for 150 dB of image rejection; fed at 705.6 kHz it loses 0.06 dB. → [multirate-theory.md](03-multirate-structures-and-src-code/multirate-theory.md)
- **A million taps needs FFT convolution, and low latency is nearly free with a non-uniform partition:** 5.8 ms for
  0.46 GFLOP/s against 1.5 with equal blocks (operation counts, not timed; the method reproduces a published
  optimum exactly). → [fast-convolution-and-staging.md](03-multirate-structures-and-src-code/fast-convolution-and-staging.md)
- **A two-stage filter saves cost and keeps the response** (HQPlayer's manual says the same of its "-2s" filters): in our own design a 33-tap second stage equals the
  single stage within 10^−9 dB in band and −196 dB at every image. → [fast-convolution-and-staging.md](03-multirate-structures-and-src-code/fast-convolution-and-staging.md)
- **Arbitrary ratios:** interpolating a stored kernel with a polynomial of order p gains 6.02·(p+1) dB per doubling
  of the phase count; a polynomial designed for the band does 35 dB (order 3) to 78 dB (order 5)
  better than Lagrange at the same size after ×8, and its degree sets the limit (corrected against Franck's 2011 thesis); an
  asynchronous converter needs about 0.5 ps rms of timing accuracy (23.6 fractional bits) for −144 dB at 20 kHz.
  → [arbitrary-ratio-and-asrc.md](03-multirate-structures-and-src-code/arbitrary-ratio-and-asrc.md)
- **libDSP 5.0.2 (2005), an earlier public DSP library by HQPlayer's author, already had both strategies** and a matching window list; its
  default FFT resampler is limited to about −97 dB by wrap-around, confirmed on the library itself (−96.6 dB).
  → [code-system-and-voice-resamplers.md](03-multirate-structures-and-src-code/code-system-and-voice-resamplers.md)
- Not settled: libDSP's Chebyshev filters measure −68 and −87 dB where our re-implementation gives −119 dB (cause
  unknown); resampy and Android's mixing loop were not run. [examination.md](03-multirate-structures-and-src-code/examination.md)

## 04 Phase, time domain, apodizing ([level 1](04-phase-time-domain-apodizing/README.md)) · examined
Ten of the older scripts were re-run once, in the first examination, and not again in the second.
- **Ringing is a tone at the centre of the transition band, and the transition width sets its length, not the tap
  count.** Every sharp linear-phase low-pass overshoots a step by about 8.9 % whatever its length.
  → [ringing-and-gibbs.md](04-phase-time-domain-apodizing/ringing-and-gibbs.md)
- **Measured on a local library (164 tracks at 44.1k, one library, left channel only: not to be quoted as general):**
  90 % have signal at 21.0 kHz, a median 55 dB below their own 1 kHz level; 70 % show no sharp band edge. This is the first real-recording data in
  the research on the 20 to 22 kHz band. → [ringing-and-gibbs.md](04-phase-time-domain-apodizing/ringing-and-gibbs.md)
- **sinc-Mx rings at 21.02 kHz above −100 dB for 160 ms before a peak** (measured from outside on a test signal). How high that ring stands in real music is an open experiment.
  → [ringing-and-gibbs.md](04-phase-time-domain-apodizing/ringing-and-gibbs.md)
- **Passband ripple is a pair of echoes,** and the window and the length decide their level (6 to 18 dB lower per
  doubling of length, by window): −66 dB for a typical equiripple DAC-chip filter. The conflict with
  topic 05 is settled: both old figures were limits of the test pulse.
  → [passband-ripple-echoes.md](04-phase-time-domain-apodizing/passband-ripple-echoes.md)
- **Minimum phase is not shorter, and its construction matters:** at 44.1k a sharp minimum-phase filter delays
  20 kHz by 180 to 520 µs more than low frequencies; a published "exact" method turns out not to be exact. A third
  way, linear phase in the passband only, halves the pre-ring for a few µs of dispersion.
  → [phase-and-minimum-phase.md](04-phase-time-domain-apodizing/phase-and-minimum-phase.md)
- **Apodizing is a system property:** at 44.1k a 20 to 22.05 kHz apodizer lengthens the ring of a half-band-ADC
  recording and helps only sharp-edged ones. Half-band recordings do carry a ring (the first version's "almost none"
  came from a click placed exactly on a sample). No rule fits every filter HQPlayer marks "½ Apod".
  → [apodizing.md](04-phase-time-domain-apodizing/apodizing.md)
- **The original apodizing paper, read in full (Craven 2004), does not support apodizing at 44.1k.** His condition is
  that the apodizer is already at zero where the recording's own filter *begins* its transition, with one apodizer
  per chain; he offers filters for 96k and 192k only and says 44.1/48k leaves "little freedom"; audibility is
  conjecture, labelled as such, with no listening test. On the local library his rule would need zero from about
  20 kHz (77 % of tracks are occupied to at least 21.9 kHz): a fall from 15 to 20 kHz removes content a median
  27 dB below the track's peak, and the usual 20 to 22.05 kHz fall breaks the rule. At 96k his filters work as
  claimed (rebuilt here from his formulas: a fifth of the ringing or less for 0.10 to 0.14 dB at 20 kHz), and are
  recommended for 88.2k and above; the best balanced at 96k by computed figures is his 33-tap one, and his first
  paper (2003, read in full) names the final DAC as a natural place for it. → [apodizing.md](04-phase-time-domain-apodizing/apodizing.md)
- Slow, short and NOS filters, the Gaussian and the three meanings of "time-frequency optimal", DAC-chip menus,
  commercial philosophies, the decision framework: [slow-short-and-nos.md](04-phase-time-domain-apodizing/slow-short-and-nos.md),
  [gaussian-and-time-frequency-optimal.md](04-phase-time-domain-apodizing/gaussian-and-time-frequency-optimal.md),
  [dac-chip-filter-menus.md](04-phase-time-domain-apodizing/dac-chip-filter-menus.md),
  [commercial-filter-philosophies.md](04-phase-time-domain-apodizing/commercial-filter-philosophies.md),
  [decision-framework.md](04-phase-time-domain-apodizing/decision-framework.md), [examination.md](04-phase-time-domain-apodizing/examination.md).

## 05 Psychoacoustics and audibility ([level 1](05-psychoacoustics-audibility/README.md)) · examined
- **Pooled hi-res discrimination is 53 to 54 %, and about 52 % without the vendor-authored and undithered studies**
  (Reiss's meta-analysis re-run from its own table); with the interval now recommended for few, unequal studies it is
  49.1 to 55.0 %, which includes chance. The table's rows are not all independent or clean: three are one NHK
  programme and two carry twice the trials their papers state. Training is the only factor that clearly matters.
  With a 2020 survey added (54.4 % of 6,181 trials; its printed P is wrong, and every listener had the same A/B
  labels) the pooled figure is 54.2 %, or 52.3 % on the stricter set: the conclusion stays.
  → [hi-res-listening-evidence.md](05-psychoacoustics-audibility/hi-res-listening-evidence.md)
- **The one controlled study of upsampler-type filters, read in full (Jackson, Capp and Stuart 2014):** eight
  listeners told a steep 22.05 or 24 kHz linear-phase filter from the unfiltered 192/24 original 61 % of the time
  (588 of 960; significant in all six conditions by an exact test here). It is the filter they detected, not the
  word length: 24-bit, 16-bit undithered and 16-bit dithered versions scored 196 of 320 each, so the paper's own
  conclusion about 16 bits does not follow. It compares a filter with no filter on material with content above
  22 kHz; its two filter lengths scored the same, and apodizing and minimum phase were not tested. Its statistics
  have errors (the t values fit a 52 % null, not the stated 56.25 %).
  → [hi-res-listening-evidence.md](05-psychoacoustics-audibility/hi-res-listening-evidence.md)
- **Long and short linear-phase filters are the same filter below 20 kHz** (difference −105 to −112 dB, computed) and
  a shorter filter does not move band-limited transients; the differences live at 20 to 24 kHz.
  → [filter-phase-and-ringing-audibility.md](05-psychoacoustics-audibility/filter-phase-and-ringing-audibility.md)
- **Ripple echoes are set by the window and the length** (each doubling of length lowers them 6 dB for a Kaiser window
  from about 1,200 to 2,400 taps up, 12 dB for Lanczos, 18 dB for Hann; a Dolph-Chebyshev window's end spikes hold
  its echo at about −140 dB whatever the length; computed in topic 04)**:** −65 to −75 dB in equiripple DAC-chip filters, −116 dB in a
  601-tap and −186 dB in a 32,767-tap windowed sinc (the two topics' scripts agree within 4 dB; this topic's old −143.6 dB was
  leakage of its own test pulse). Nobody has tested echoes that small; the nearest measured thresholds leave a margin
  of 40 to 60 dB, by extrapolation. → [filter-phase-and-ringing-audibility.md](05-psychoacoustics-audibility/filter-phase-and-ringing-audibility.md)
- **The 16-bit noise floor can be heard at high gain; the 24-bit floor stays below hearing** (a TPDF 16-bit floor reaches the median threshold at a
  full-scale level of about 105 dB SPL; computed). Whether undithered 16-bit truncation is audible is contested.
  → [hearing-limits-and-ultrasound.md](05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md)
- **Microsecond hearing does not require microsecond sampling,** and Kunchur's result is consistent with a level cue:
  one listener who heard nothing above 9.4 kHz still scored 10/10.
  → [temporal-resolution-and-masking.md](05-psychoacoustics-audibility/temporal-resolution-and-masking.md)
- **Jitter becomes audible at nanoseconds, not picoseconds:** about 2 ns rms at the converter's clock on a full-scale
  20 kHz tone (computed from the 1998 primary, read in full), 20 to 370 ns at the interface on revealing music.
  → [artefact-audibility.md](05-psychoacoustics-audibility/artefact-audibility.md)
- **The hypersonic effect is not established;** the often-quoted Nittono 2020 is inconclusive, not null. Ultrasound
  reaches hearing through intermodulation in the loudspeaker.
  → [hearing-limits-and-ultrasound.md](05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md), [artefact-audibility.md](05-psychoacoustics-audibility/artefact-audibility.md)
- **Phase is audible only at millisecond group-delay deviations with clicks.** The one study near our case (NHK,
  1983 to 1986: about 2 ms permissible, about 900 dB per octave for a 20 kHz system) measures the delay peak at the
  filter's cutoff, which grows with its slope. Made minimum-phase, ordinary filters stay inside it (DAC-chip class
  0.4 ms, a 20 to 22.05 kHz transition 0.9 ms); steep ones do not (12,207 taps 4.2 ms, a million-tap filter far more),
  though only above 20.2 to 21.1 kHz, where nobody has tested. Linear-phase filters have no such deviation. A
  minimum-phase option with a transition of about 2 kHz keeps the peak under 1 ms. The first version's "factor of 2
  at 20 kHz" is withdrawn. → [filter-phase-and-ringing-audibility.md](05-psychoacoustics-audibility/filter-phase-and-ringing-audibility.md)
- **Listeners do not agree on a phase or a length.** The one group test (45 people, linear against minimum phase) found no preference; two single listeners scored 18/20 and 20/20 on filters that differ at the band edge.
  What sighted listeners share is a dislike of audible droop and of an audible edge.
  → [listeners-and-filters.md](05-psychoacoustics-audibility/listeners-and-filters.md)
- Not settled: no controlled blind test of long against short reconstruction filters was found in English, German or Japanese; a 2026 forum
  ABX of two 20 kHz filters against the unfiltered original gave 45/82 (two listeners, p = 0.22). Passband ripple of ±0.5 dB was heard on music
  (51/72). The announced 2016 follow-up to the Jackson study was probably never published. Test design and the evidence map for our decisions:
  [listening-test-methodology.md](05-psychoacoustics-audibility/listening-test-methodology.md),
  [design-decisions-evidence-map.md](05-psychoacoustics-audibility/design-decisions-evidence-map.md), [examination.md](05-psychoacoustics-audibility/examination.md).

## 06 Dither and noise shaping ([level 1](06-dither-noise-shaping/README.md)) · examined
All twelve original scripts reproduced byte for byte.
- **Low orders do the job at 16x, shown by solving the optimisation problems:** at 705.6k an order-4 filter reaches
  −48 dB in band (−202 dBFS at 24 bits) with 3.5 dB of total noise power and 6 dB of peak gain; at 10 dB of total noise power, order 7 reaches
  −110 dB. At 24 bits none of this is measurable in band.
  → [optimal-high-rate-shapers.md](06-dither-noise-shaping/optimal-high-rate-shapers.md)
- **At 24 bits no shaper is measurable in band:** flat TPDF at 705.6k is −154 dBFS, 20 to 40 dB below every DAC; a
  shaper only adds ultrasonic power. At 16 bits shaping is what makes the format work (the 16-bit floor is −94 dBFS).
  → [word-length-and-the-dac.md](06-dither-noise-shaping/word-length-and-the-dac.md)
- **The ladder-aware ("known-level") shaper is not our idea and has been tested on a real ladder:** published since
  1989 to 2005, and run by Eielsen and Fleming (2017) on a 16-bit ladder DAC with its own measured levels: 12 dB
  gained at 99 Hz, 3 dB at 999 Hz. Any error the model leaves out (drift, glitch, interaction between bits) reaches
  the output unshaped; one weight per bit was not enough for that DAC's published levels and made −60 dBFS signals
  15 to 21 dB worse than no correction (computed in topic 08). Advice: measure first, do not build it yet.
  → [known-level-shaper.md](06-dither-noise-shaping/known-level-shaper.md)
- **TPDF dither inside the loop is sufficient;** a half-size dither or a high-pass one made from RPDF is not. A shaper can be built so that it never
  overloads: clamp the input first and keep headroom above 1.5‖h‖₁. A loop whose word is clamped can diverge; reset its state.
  → [dither-in-noise-shapers-and-multichannel.md](06-dither-noise-shaping/dither-in-noise-shapers-and-multichannel.md),
  [stability-overload-limit-cycles.md](06-dither-noise-shaping/stability-overload-limit-cycles.md)
- **Noise can only be moved, never removed:** at 705.6k, −48 dB in band needs only +2.9 dB out of band.
  → [noise-shaping-theory-and-limits.md](06-dither-noise-shaping/noise-shaping-theory-and-limits.md)
- Not settled: whether our DAC has a static, stable error at 1 kHz (only a measurement can show it); the best filter
  above order 7 at a peak gain of 16 dB. [examination.md](06-dither-noise-shaping/examination.md)

## 07 Delta-sigma and DSD ([level 1](07-delta-sigma-dsd/README.md)) · examined
All figures are software simulation of bitstreams; nothing was measured on a DAC.
- **The stable range of a 1-bit loop can be predicted from its noise transfer function.** Risbo's criterion (1994)
  lands within 0.1 of simulation for most of 50 loops (checked against his thesis: he calls it "only approximate",
  and it does not predict loops with dither); the peak gain is only a proxy (one filter family has no
  stable input at a peak gain of 2.0, another reaches 0.6). A range measured on a short undithered run is
  flattering: slow ramps lower it by up to 0.2 and constant dither by 0.1 more.
  → [stability-prediction.md](07-delta-sigma-dsd/stability-prediction.md)
- **From DSD256 up, choose the filter corner, not the order.** 7th order with a 140 kHz corner at DSD256 gives 190 dB
  and a stable amplitude of 0.85; a 200 kHz corner at DSD1024 gives 222 dB and 0.96 (the SACD peak is 0.714). The
  first pass's recipe (DSD256, 200 kHz, constant dither) failed within about 11 ms at the SACD peak once its own
  dither was switched on, and is replaced. → [own-modulator-path.md](07-delta-sigma-dsd/own-modulator-path.md)
- **A loop remembers its past through silence:** one tiny leftover sample changes an undithered loop's idle noise by
  18 to 27 dB and adds tones; with the baseline's dither, 0.5 to 2 dB and no tone. The dither must be at full width
  in silence. → [own-modulator-path.md](07-delta-sigma-dsd/own-modulator-path.md)
- **Dither that fades to zero at half level is the better in-loop dither:** it removes idle tones and costs no
  stable range, provided the loop (without internal limiters) survives the full dither in silence. The idea is
  Norsworthy's (1995). → [own-modulator-path.md](07-delta-sigma-dsd/own-modulator-path.md)
- **Look-ahead buys stability and lower distortion, not signal-to-noise:** with 32 paths the stable range rises from
  0.70 to 0.88 and the third harmonic falls 35 dB, as Janssen published, for 10 to 600 times the cost (4 to 64
  paths). The first
  pass's "does not reproduce" was a measurement fault.
  → [look-ahead-implementation.md](07-delta-sigma-dsd/look-ahead-implementation.md)
- **A modulator's distortion can be cancelled by running it twice** (Philips' published pre-correction; Reefman and Janssen, May 2002, read in full):
  subtract the first run's in-band error, pay 3 dB of noise. It also lowers idle tones. Their phase filter raises the gain from 20 to 35 dB in their loops;
  a loop whose signal transfer function is 1 does not need it. How HQPlayer's EC and AHM modulators work is not published.
  → [hqplayer-modulators.md](07-delta-sigma-dsd/hqplayer-modulators.md)
- **Writing multi-level words as 1-bit groups ("word placement") is a published method,** and about 30 dB noisier than
  a plain loop; the first version's large gains over published methods did not survive correction of the dither. A
  multi-level noise shaper followed by a fixed table of symmetric words, selected by computer for matching in-band
  response, is Hawksford's (Institute of Acoustics, 1988). Matching the words' low moments and feeding their known
  error back through the shaper is Craven's (US 5,784,017 and US 6,232,899, priority 1991). The only detail not found
  in print is choosing the pattern at run time by a loop on its second moment, and in simulation it gains nothing over
  a fixed table with feedback (−188.5 against −188.2 dBc at DSD1024).
  For a DAC that decodes the bits directly, a public scheme with one fixed rising edge per 24-bit cell beats ours: edge errors stop being
  distortion (−124.5 dB at DSD256, −168 at DSD512, re-simulated here).
  → [word-placement.md](07-delta-sigma-dsd/word-placement.md)
- **For our chain:** decide per DAC whether DSD is wanted at all (topic 08 advises against DSD to the R26); if it is,
  build the plain baseline and test it with long holds and slow ramps, dither on.
- Not settled: the new DSD256 baseline still fails on full-level random steps; music, the real upsampler and the
  limiter are untested. What a second check found and changed: [examination.md](07-delta-sigma-dsd/examination.md).

## 08 DAC architecture ([level 1](08-dac-architecture/README.md)) · examined
Computed figures are models; the R26 itself was not measured by us.
- **A ladder DAC in true NOS mode converts our samples directly,** so our filter, word length and shaper are the whole
  digital half of the conversion; a chip DAC's "filter bypass" never bypasses its modulator.
  → [chip-dac-signal-chains.md](08-dac-architecture/chip-dac-signal-chains.md)
- **The ultrasonic noise of our 24-bit shaped word is tiny in level.** The first
  pass's "−60 dBFS band at 200 to 350 kHz" was a stress case, not our shaper; its warnings about ultrasonic
  noise reaching the amplifier are withdrawn. → [zoh-nos-mathematics.md](08-dac-architecture/zoh-nos-mathematics.md)
- **What the R26's ladder is, is not known, but it is not a plain untrimmed offset-binary one.** Two ladders that behave
  as offset binary (HiFiMan HM901R and EF400, same laboratory) have a mid-scale step of 56 to 89 ppm; the R26's is
  about 0.8 ppm. Sign-magnitude, segmented and trimmed ladders all still fit, and its coding is unpublished.
  → [gustard-r26-evidence.md](08-dac-architecture/gustard-r26-evidence.md)
- **Shaping to a shorter word helps only a ladder with a large mid-scale step:** with a fifth-order shaper at 16 bits an
  offset-binary ladder gains 11 dB at −90 dBFS and 4 dB at −60 in our model; at 20 to 24 bits, or on a sign-magnitude ladder,
  nothing useful. → [r2r-ladder-dacs.md](08-dac-architecture/r2r-ladder-dacs.md)
- **The ladder-aware shaper drops from "largest gain" to "measure first":** modelled gain about 23 dB at full scale,
  5 dB at −20 dBFS, nothing at −60, and zero if the full-scale error sits in the output stage. Its published
  hardware demonstration (Adhikari 2024) was at 8 bits and 1 MHz with a deliberately induced error.
  → [experiments-for-our-chain.md](08-dac-architecture/experiments-for-our-chain.md)
- **High rate helps a ladder with treble:** at 705.6k the harmonics of a treble tone no longer fold into the audio band.
  In our model that makes static mismatch distortion on a 19 kHz tone 20 to 26 dB lower than at 48k NOS. The R26's own
  treble error is a different and larger one: −55 dB for a 20 kHz tone at 48k NOS, against −100 dB for a Holo Spring 3
  in the same laboratory. It is dynamic, its cause is unknown, and no table of ladder levels can correct it. The R26's
  oversampling mode removes the folded lines, and 705.6k should too, but nobody has measured that, nor two-tone
  distortion at that rate. White-jitter error on multibit PCM falls 3 dB per doubling for the same picosecond figure.
  → [r2r-ladder-dacs.md](08-dac-architecture/r2r-ladder-dacs.md),
  [gustard-r26-evidence.md](08-dac-architecture/gustard-r26-evidence.md),
  [jitter-and-error-mechanisms.md](08-dac-architecture/jitter-and-error-mechanisms.md)
- **Clocking:** in NOS the R26 reportedly runs on the source's I2S clock (second hand). By simulation the C19's clock
  divider then adds an in-band error of −118 dB on a 10 kHz tone at 705.6k and nothing at 768k.
  → [gustard-r26-evidence.md](08-dac-architecture/gustard-r26-evidence.md)
- **The best rate for a ladder is open.** The first published figures against input rate, a Holo Cyan 2 at 1 kHz on one hobby bench, are best at 88.2k (−108.7 dB) and worst at 768k
  (−87.8 dB). Treble may go the other way, and the R26 itself is unmeasured. → [measured-evidence-external-oversampling.md](08-dac-architecture/measured-evidence-external-oversampling.md)
- **The R26's analog stage is about one pole at 92 kHz,** −0.2 dB at 20 kHz, read from a published graph. Owners disagree whether its NOS mode still
  bypasses the filters at 705.6/768k. → [gustard-r26-evidence.md](08-dac-architecture/gustard-r26-evidence.md)
- **705.6/768k is the natural ceiling** of the clock families, the I2S port and one USB transaction.
  → [interfaces-and-rate-ceilings.md](08-dac-architecture/interfaces-and-rate-ceilings.md)
- Not settled: the R26's coding, its behaviour at 705.6/768k, its response above 90 kHz, where its full-scale error
  arises; one analog capture would answer most of it. What a second check found and changed:
  [examination.md](08-dac-architecture/examination.md).

## 09 HQPlayer and the commercial upsamplers ([level 1](09-hqplayer-and-commercial-upsamplers/README.md)) · examined
- **HQPlayer's filters look like standard designs with chosen corners** (an inference from the manual, the author's posts and a
  third party's measurements): what distinguishes them is where the −3 dB point sits (18.4 to 22.05 kHz at 44.1k) and whether the 20 to 22.05 kHz band
  is removed ("apodizing").
  → [hqplayer-filters-catalogue.md](09-hqplayer-and-commercial-upsamplers/hqplayer-filters-catalogue.md)
- **The Desktop 6.3.0 manual (December 2026) was read in full:** no filter, dither, shaper or modulator name is new
  since 6.2.1; the modulator generations are now first-hand. Newer: cleanup filters 18k lp, 18k mp and 20k mp, and 40k as a normal option. The manual ties only the ASDM
  modulators to the signal and says nothing of the kind for the "adaptive clean" filters. A manual cannot show a
  design changed under an old name. → [hqplayer-desktop-manual-6.3.0.md](09-hqplayer-and-commercial-upsamplers/hqplayer-desktop-manual-6.3.0.md)
- **The author's early DSP code is public** (libDSP, GPL, 2000 to 2005: block FFT filters, a midpoint corner rule and many windows;
  no polyphase sinc, HFT windows, dither or delta-sigma code).
  → [laako-libdsp.md](09-hqplayer-and-commercial-upsamplers/laako-libdsp.md)
- **The author's position is stable since 2015:** apodize to remove the recording ADC's aliasing, keep filters short
  in time, ignore tap counts, prefer high-rate delta-sigma. An index of all 8,315 of his posts on one forum is in.
  → [laako-in-his-own-words.md](09-hqplayer-and-commercial-upsamplers/laako-in-his-own-words.md)
- **Measured by a third party, the newer modulators are noisier at idle in band:** EC +3 to 4 dB, Gen7 +7.7 dB at
  DSD256. → [third-party-measurements.md](09-hqplayer-and-commercial-upsamplers/third-party-measurements.md)
- **Chord's WTA looks like a flat-topped sinc window with tapers much smoother than a cosine** (an inference: fitted here to one digitised
  plot: about 12 Hz to −100 dB, about 60 % of taps equal to sinc); Hann, Tukey, Kaiser and a forum reconstruction all
  fail. The formula is still unknown. → [chord-pggb-and-megatap-upsamplers.md](09-hqplayer-and-commercial-upsamplers/chord-pggb-and-megatap-upsamplers.md)
- **PGGB reversed the tap race in 2026:** after removing 20 to 22 kHz, length and window "no longer changed" the
  sound; it now sizes filters (50k to 200k taps at 16x) to arithmetic precision.
  → [chord-pggb-and-megatap-upsamplers.md](09-hqplayer-and-commercial-upsamplers/chord-pggb-and-megatap-upsamplers.md)
- **HQPlayer is no longer alone:** free 2026 players offer million-tap filters and 7th to 9th order look-ahead DSD
  modulators in real time; open libraries are as deep as its filters.
  → [software-players-and-resamplers.md](09-hqplayer-and-commercial-upsamplers/software-players-and-resamplers.md)
- **No Signalyst or Laako patent exists;** an expired 1994 Wadia patent covers a filter that sets its coefficients
  from the signal. → [patents.md](09-hqplayer-and-commercial-upsamplers/patents.md), [hardware-vendors.md](09-hqplayer-and-commercial-upsamplers/hardware-vendors.md),
  [comparison-and-novelty.md](09-hqplayer-and-commercial-upsamplers/comparison-and-novelty.md)
- Not settled: the WTA formula; no blind test of any of these filters was found; most of the author's roughly
  28,000 posts on a second forum are unread. [examination.md](09-hqplayer-and-commercial-upsamplers/examination.md)

## 10 Numerics and real-time implementation ([level 1](10-numerics-realtime-implementation/README.md)) · examined
Timings shared the machine with other jobs: trust the ratios, not the absolute speeds.
- **Double-precision FFT convolution is accurate to about −310 dBFS,** against an integer-exact reference; the law
  holds for seven more kinds of input (pink noise, DC, square, clicks, worst case) and for a second FFT library. The
  million-tap point itself was not re-run in the second check. The proven worst-case bound was 6 dB too good: it is −207.9
  / −204.5 / −201.1 dBFS per sample at 2^21 / 2^22 / 2^23, with a bound on noise power of −269 dBFS, both proven for
  radix-2 FFTs only. → [fft-and-convolution-error.md](10-numerics-realtime-implementation/fft-and-convolution-error.md)
- **Single precision is not enough for the convolver** (the figures reproduce; it needs 37 to 39 mantissa bits).
  → [precision-budget.md](10-numerics-realtime-implementation/precision-budget.md)
- **Withdrawn: "a delta-sigma loop cannot be split across cores in time".** Segments started from zero state fail,
  but the input alone fixes the fractional part of the right starting state: started there, a 7th-order DSD256 loop
  stays within about 5 dB of its unbroken −210 dB for 7 % extra work with joins 93 ms apart. Our own result from one
  program, valid only when all noise-shaping zeros sit at DC; untested near overload, with spread zeros or with
  EC-class loops; no published use found for high-order loops (a 2nd-order one runs exactly in parallel on a GPU in a public program). → [parallel-modulators.md](10-numerics-realtime-implementation/parallel-modulators.md)
- **Withdrawn: "single precision in a modulator costs 74 dB".** The penalty depends on the loop's structure: 39 dB as
  an integrator chain, under 3 dB with one extended accumulator. The serial chain, not precision, is the obstacle to
  a GPU. → [modulator-computation.md](10-numerics-realtime-implementation/modulator-computation.md), [gpu-and-fpga.md](10-numerics-realtime-implementation/gpu-and-fpga.md)
- **An exact integer convolver costs 1.2 to 1.5 times the floating-point one, not 5 to 6 times:** a vectorised
  version takes 21 to 26 ns per output, checks at run time that nothing can overflow, and matched a direct 128-bit
  sum at every output checked. → [exact-and-extended-arithmetic.md](10-numerics-realtime-implementation/exact-and-extended-arithmetic.md)
- **A million-tap filter is limited by memory speed;** the best plan measured is 4 partitions with spectral
  replication, 15.8 ns per output, a second channel costing 8 % more.
  → [partitioned-convolution-engineering.md](10-numerics-realtime-implementation/partitioned-convolution-engineering.md),
  [benchmarks-measured-here.md](10-numerics-realtime-implementation/benchmarks-measured-here.md)
- **Summation order is worth about 50 dB in a direct sum** (small terms first; table not re-run in the second check).
  → [summation-and-dot-product-error.md](10-numerics-realtime-implementation/summation-and-dot-product-error.md)
- Not settled: no proven error constant for the FFTs libraries really run; the segment method beyond its one case.
  [examination.md](10-numerics-realtime-implementation/examination.md)

## 11 Level, headroom, EQ and convolution ([level 1](11-level-headroom-eq-convolution/README.md)) · examined
Library figures are from our library (1,267 tracks, 79 albums: a small sample, so they carry wide ranges).
- **The true-peak scanner holds up:** within 0.005 dB on 240 signals of exactly known peak; 48 tracks scanned again
  gave identical values, and SoX at 16x agrees within 0.07 dB. → [intersample-peaks-measured.md](11-level-headroom-eq-convolution/intersample-peaks-measured.md)
- **Overs are common:** 54 % of tracks go over full scale between samples (42 to 64 % at 95 % confidence), 14 % by
  more than 1 dB (4 to 24 %), the worst by 4.8 dB. Gain per track removes them for 0.44 dB on average, one gain per
  album for 1.37 dB; a fixed −3 dB still leaves 1 % over. → [intersample-peaks-measured.md](11-level-headroom-eq-convolution/intersample-peaks-measured.md)
- **The limit on intersample peaks is pinned down, and was nearly in print:** 20 kHz content at 44.1k can exceed
  its samples by +7.866 to +7.869 dB. The usual published bound is +16.7 dB; the tightest found is +7.92 dB (Wunder
  and Afrasiabi-Gorgani 2016, given as an upper bound only). New here: the signal that attains it, which makes the
  value exact at band limits such as 20 kHz at 48k or 21 kHz at 44.1k, a closed form, and the values at audio rates.
  The logarithmic growth is known since Bernstein (1948). → [intersample-peaks-theory.md](11-level-headroom-eq-convolution/intersample-peaks-theory.md)
- **Phase change costs headroom, mostly in the bass** (confirmed on a second sample of 320 tracks): a minimum-phase
  upsampling filter +0.3 dB in the median and +2.4 dB at the 99th percentile; an 80 Hz crossover +2.6 dB in the
  median and up to +6.3 dB, and separate DAC channels do not spare it.
  → [intersample-peaks-theory.md](11-level-headroom-eq-convolution/intersample-peaks-theory.md)
- **EQ at 705.6k needs 64-bit arithmetic or a careful form.** In 32 bits the direct form is erratic (−5 to +12 dB
  for a +6 dB bell between 25 and 35 Hz, 30 of 201 settings unstable), and the first version's "state-variable or
  coupled form is safe" was false (−67 and −97 dBFS on loud high-Q bass); two specific forms hold −117 dBFS. Every
  form is safe in 64 bits, and at that rate the plain design is within 0.021 dB of the analog curve at 20 kHz. → [iir-eq-design-and-numerics.md](11-level-headroom-eq-convolution/iir-eq-design-and-numerics.md)
- **Rare small overs are better clipped at the output rate than limited:** on 33 real masters the clip had less
  in-band error every time (median −79 against −60 dB); which is less audible is unknown.
  → [limiting-and-clipping.md](11-level-headroom-eq-convolution/limiting-and-clipping.md)
- **Withdrawn:** the minimum-overshoot interpolator (a straight-line transition already attains the limit) and the
  exactness of the two-rate limiter. **Standing idea:** scan each track's true peak through the user's whole chain;
  one public player already does it, so it is good but not new (oversampled peak detection itself is in a 1993 patent).
  → [open-questions-and-ideas.md](11-level-headroom-eq-convolution/open-questions-and-ideas.md)
- **Room correction: a flat one-third-octave curve does not prove a good one.** Full inversion leaves narrow
  resonances even at the microphone (Fielder), and a cancelled reflection holds only near it: up to 170 Hz if the
  listener moves 10 cm (one-reflection model). → [convolution-and-correction.md](11-level-headroom-eq-convolution/convolution-and-correction.md)
- **EQ features:** a graphic EQ must solve for its gains (under 1 dB of error, against up to 9 dB when sliders are copied into bells);
  linear-phase EQ in the bass rings 100 ms or more early; for a signal-driven dynamic EQ on finished music no listening test was found.
  → [graphic-and-linear-phase-eq.md](11-level-headroom-eq-convolution/graphic-and-linear-phase-eq.md), [dynamic-eq.md](11-level-headroom-eq-convolution/dynamic-eq.md)
- **Headphones and 3D sound:** correct a headphone broadly up to about 7 kHz and offer bass and treble trims, since ears and rigs differ by 3 to 5 dB
  above 8 kHz; virtual loudspeakers mostly do not beat plain stereo for music, so they and crosstalk cancellation are options, off by default.
  → [headphone-correction.md](11-level-headroom-eq-convolution/headphone-correction.md), [binaural-and-crosstalk.md](11-level-headroom-eq-convolution/binaural-and-crosstalk.md)
- Loudness normalisation, convolution and room correction, crossfeed and bass management, the order of the chain:
  [volume-loudness-normalisation.md](11-level-headroom-eq-convolution/volume-loudness-normalisation.md),
  [convolution-and-correction.md](11-level-headroom-eq-convolution/convolution-and-correction.md),
  [crossfeed-matrix-bass-management.md](11-level-headroom-eq-convolution/crossfeed-matrix-bass-management.md), [chain-order.md](11-level-headroom-eq-convolution/chain-order.md),
  [examination.md](11-level-headroom-eq-convolution/examination.md).

## 12 The recording side: decimation, ADCs, mastering converters, MQA ([level 1](12-decimation-adc-src-quality-mqa/README.md)) · examined
Every script was re-run and reproduces. Library counts are from our library.
- **Undecoded MQA folds ultrasonic content into the audio band, but not always:** on the five encodes of 2018
  measured here against their masters, folded content is only 14 dB down at 10 kHz; two encodes of 2016 and 2017
  fold like an ordinary gentle converter, and the render index does not predict which. One label only.
  MQA's own 2014 paper (AES 9178) says folded content should stay below the recording's noise; one of the 2018 files
  breaks that from about 10 kHz up, and the paper gives no filter or caution for the 88.2 to 44.1 kHz step.
  → [mqa.md](12-decimation-adc-src-quality-mqa/mqa.md)
- **MQA's patent and firmware agree** (WO2015/189533 prints the filters; the extracted render filters contain them).
  **An MQA file is found reliably by two marker hits, or one 40-bit hit with a plausible header:** 27 of 27 known
  files, no false alarm in 1,223 others; a bare 36-bit match would give false hits. 2 of 1,225 library files are MQA.
  → [mqa.md](12-decimation-adc-src-quality-mqa/mqa.md)
- **The best-known mastering converters fold too:** Weiss Saracon (deliberately, a review confirms), iZotope RX at
  its defaults and Pro Tools are only about −6 to −7 dB at 22.05 kHz (plots of a public test, read by program to
  ±0.1 to 0.3 dB). → [downsampling-and-mastering-src.md](12-decimation-adc-src-quality-mqa/downsampling-and-mastering-src.md)
- **A clean top band can be told from a folded one, in principle:** a converter that folds nothing leaves a notch
  in the last hertz below 22.05 kHz (no errors in simulation: 30 recordings, 13 converters); clipping after
  conversion fills it, so only its presence proves anything, and none of 136 occupied library files showed it.
  Which folding filter was used still cannot be told (13 to 33 % wrong). → [spectral-forensics.md](12-decimation-adc-src-quality-mqa/spectral-forensics.md)
- **Matching the upsampler to a known decimator only helps when the upsampler is short** (23 dB with linear
  interpolation under stated conditions; nothing in the audio band with long filters on both sides).
  → [round-trips-and-matched-inversion.md](12-decimation-adc-src-quality-mqa/round-trips-and-matched-inversion.md)
- **Library counts:** 22 of 235 high-rate files have nothing above 22 to 24 kHz; HDCD in 0 of 154; on 18 of 38
  checked discs the pre-emphasis flag is missing from the table of contents.
  → [spectral-forensics.md](12-decimation-adc-src-quality-mqa/spectral-forensics.md), [legacy-and-lossy-sources.md](12-decimation-adc-src-quality-mqa/legacy-and-lossy-sources.md)
- ADC decimation chains and which chip sits in which studio converter (users' reports), controlled aliasing from
  primary sources, lossy bandwidth and pre-echo measured on 15 encodes: [adc-and-decimation-chains.md](12-decimation-adc-src-quality-mqa/adc-and-decimation-chains.md),
  [controlled-aliasing-and-undersampling.md](12-decimation-adc-src-quality-mqa/controlled-aliasing-and-undersampling.md),
  [ideas-and-open-questions.md](12-decimation-adc-src-quality-mqa/ideas-and-open-questions.md).
- Not settled: why MQA encodes differ; how many full-band files are folded; whether any of it is audible (topic
  05); early-digital and tape sections are thin. [examination.md](12-decimation-adc-src-quality-mqa/examination.md)

## 13 The frontier: beyond a longer sinc ([level 1](13-frontier-optimal-reconstruction/README.md)) · examined
The arithmetic of the first version reproduced; what a second check changed is the interpretation.
- **None of the frontier methods (sampled-data H-infinity, Bayesian, neural) improves the 0 to 20 kHz output of a
  44.1 kHz file: a long filter is already exact there.** → [research-agenda.md](13-frontier-optimal-reconstruction/research-agenda.md)
- **"H-infinity reduces to Wiener" is a published result** (Meinsma and Mirkin 2010), not ours, and holds only with
  unlimited delay and a freely chosen output stage; with Yamamoto's fixed hold the two can differ, though in the
  published examples they agree from 4 samples of delay on. The first version's charge that the "YY filter" omits the
  ADC filter and loses 35 to 83 dB was unfair: the framework has a place for that filter, and the "loss" is a treble
  roll-off of −3.7 to −5.9 dB at 20 kHz. → [sampled-data-hinf-and-wiener.md](13-frontier-optimal-reconstruction/sampled-data-hinf-and-wiener.md)
- **The per-cell bound 10·log10(1 + α) on what any linear method can gain in the aliased band holds only for
  uncorrelated, stationary content and against droop-corrected pass-through;** a 1 ms burst with known timing gains up to 19 dB.
  → [model-based-reconstruction.md](13-frontier-optimal-reconstruction/model-based-reconstruction.md)
- **The blind alias tracker is weaker than first reported:** with a realistic ADC filter it reaches −35.5 dB, not
  −62 dB (−72 dB with an added amplitude law); two notes together gain 0 to 6 dB; glides, dense lines and weak
  treble in a 16-bit file gain nothing. It never made anything worse. Not found in print, which does not prove it
  new. → [model-based-reconstruction.md](13-frontier-optimal-reconstruction/model-based-reconstruction.md)
- **Look-ahead requantisation gains 0 to 0.9 dB at 24 bits,** under the 1.53 dB ceiling. A patented
  look-ahead shaper (US 10,892,774, 2021; Sony ships one in a headphone, probably this) lowers total noise only by
  shaping less; what it adds is a cap on the peak error, of use at short word lengths.
  The 7 to 9 dB published for 3- to 5-bit words (Goodwin 2003, repeated here) comes from the plain shaper overloading.
  → [frontier-quantisation.md](13-frontier-optimal-reconstruction/frontier-quantisation.md)
- **The ladder-aware shaper is a known principle, tested on a real 16-bit ladder DAC in 2017 with modest gains**
  (12 dB at 99 Hz, 3 dB at 999 Hz; topic 06); no test on a discrete audio ladder or at 20 to 24 bits is known.
  Its modelled gain on an R26-like ladder is at most 23 dB at full scale and nothing at −60 dBFS (the DAC's analog
  noise hides the rest), so the advice is: measure the DAC first, do not build it yet.
  → [frontier-quantisation.md](13-frontier-optimal-reconstruction/frontier-quantisation.md)
- Learned methods (updated, about twenty papers added, mostly from abstracts), adaptive filters, how to prove an
  improvement: [learned-reconstruction-and-super-resolution.md](13-frontier-optimal-reconstruction/learned-reconstruction-and-super-resolution.md),
  [adaptive-and-time-varying-reconstruction.md](13-frontier-optimal-reconstruction/adaptive-and-time-varying-reconstruction.md),
  [optimal-lti-designs-nobody-ships.md](13-frontier-optimal-reconstruction/optimal-lti-designs-nobody-ships.md),
  [evaluation-methodology.md](13-frontier-optimal-reconstruction/evaluation-methodology.md), [examination.md](13-frontier-optimal-reconstruction/examination.md).

## 14 Measurement and experiments ([level 1](14-measurement-and-experiments/README.md)) · examined
No device was touched; every analog result here is a prediction. A second check found 28 errors, several in the plan's
idea of what the engine can play.
- **Filter differences need a digital test:** the 12,207-tap filter and a million-tap one differ by about −264 dB or less below
  21 kHz (the first version's "−140 dBFS" had no source), far under any DAC's noise; on full-band music they differ in
  the 21 to 22.05 kHz band (estimated at −82 dBFS in the median track, topics 02 and 04). → [null-and-bit-exact.md](14-measurement-and-experiments/null-and-bit-exact.md)
- **The R26's own noise is known only to lie between −116.4 and about −121 dBFS** (a reviewer's graph gives the same
  figure weighted and unweighted, which white noise cannot do). A 24-bit shaped word's noise is invisible under it. → [instruments-and-floors.md](14-measurement-and-experiments/instruments-and-floors.md),
  [measuring-the-ladder.md](14-measurement-and-experiments/measuring-the-ladder.md)
- **A ladder's bit weights can be fitted from an ordinary capture** and the fit survives a second clock, misalignment
  and 20 dB more noise; but a wrong ladder structure can pass a noise test, so it must also be judged on a loud tone.
  → [measuring-the-ladder.md](14-measurement-and-experiments/measuring-the-ladder.md)
- **What the host cannot play:** files above 192 kHz. Words of 16 or 20 bits, flat triangular dither and an unchanged output are settings.
  → [experiment-plan.md](14-measurement-and-experiments/experiment-plan.md)
- **The ranked plan (eight experiments):** 1 the 12,207-tap filter against our million-tap one (files); 2 our convolver's rounding (files); 3 a blind
  filter test from pre-rendered 176.4k files (our ears); 4 to 6 output rate, the C19's clock lines, whether the distortion is
  static (a 192 kHz interface; our Volt 1 will do); 7 and 8 the response above 90 kHz and word length with shaper (a 768 kHz
  ADC, 499 euro). Dropped: true peaks through the filter and hot masters, because the speakers start at −16 dB and
  never reach the limiter (rests on leads from topic 11). → [experiment-plan.md](14-measurement-and-experiments/experiment-plan.md)
- **Listening tests:** the ordinary 95 % limit is invalid after stopping on a good run; an any-stopping limit replaces
  it. Each trial's order must come from a fresh fair coin, logged with the answer. A published table of ABX pass marks
  (Boley and Lester 2009) is one too low throughout: 95 % needs 9 of 10, 12 of 16, 15 of 20. → [listening-statistics.md](14-measurement-and-experiments/listening-statistics.md)
- **Not done yet:** the five analog experiments have no digital substitute and wait on our decision about an
  instrument. [examination.md](14-measurement-and-experiments/examination.md)

## 15 Extended-precision reconstruction ([level 1](15-extended-precision-reconstruction/README.md)) · examined
About a project whose public repository has since been deleted ("he" below is its author). What we have is 131 text fragments, 119 of them possibly paraphrased, and figures from a final scorecard; no code. All of it is second-hand. The "−990 dB" figure is our recollection and appears in no document.
- **His documented figures hold as arithmetic:** separate code here reproduces −327.5 dBFS (double precision, 19,777
  taps), −401.0 (66 × 88-bit exact integers) and −745.0 (128-bit); some thirty more figures are consistent with
  theory and none contradicts it. → [the-salvaged-ladder.md](15-extended-precision-reconstruction/the-salvaged-ladder.md)
- **His latest scorecard (33,554,433 taps at 16x) reads −665.30 dBFS in total,** and that total is exactly the
  rounding of the input and output samples: the filter's own design error on it is −900.56 dB, the stored
  coefficients −766 dB, the arithmetic −734 dB. A small build here (6,145 taps) gives −664.8. → [the-salvaged-ladder.md](15-extended-precision-reconstruction/the-salvaged-ladder.md)
- **"−990" is most likely the scorecard's −900.56 dB design term, misremembered** (unconfirmed; nothing rests on
  it). The first reading of this examination, a third word per sample, is withdrawn as the headline: it would land
  at −990.4 by rule, but no document shows such a run and the scorecard's own filter stops at −900.56.
  → [how-the-figure-arises.md](15-extended-precision-reconstruction/how-the-figure-arises.md), [what-990-db-is.md](15-extended-precision-reconstruction/what-990-db-is.md)
- **What the scorecard's numbers imply (inferred):** quadruple precision is ruled out for the samples (it would
  total about −699); two double-precision words or 109-bit fixed point fit. The 33.5 million taps buy band edge, not
  depth: the edge sits about 0.74 Hz below Nyquist at 21.8 s of delay, and 54,000 taps give the same depth at 98 %.
  A direct sum of that length is feasible as a diagnostic (about 2.3 hours on one core), so the scorecard does not
  prove a transform was used. → [the-salvaged-ladder.md](15-extended-precision-reconstruction/the-salvaged-ladder.md)
- **None of it bears on a recording:** the same exact filter reads −144.5 dB with dithered 24-bit samples and −96.3
  with 16-bit (−149.3 and −101.1 without dither), the same as his ordinary double-precision filter gives. The word
  length of the input sets the floor. → [what-it-means-for-our-chain.md](15-extended-precision-reconstruction/what-it-means-for-our-chain.md)
- **His filters stop near −330 dB because one window setting is used at every length,** not because of rounding of
  the taps; a filter centred on Nyquist needs half the taps of one that stops at Nyquist (confirmed: 3,841 against
  7,681 for −319 dB). → [what-precision-buys-a-filter.md](15-extended-precision-reconstruction/what-precision-buys-a-filter.md)
- **Costs:** an exact big-integer filter runs at 2.7 to 3.5 times real time for one channel here; an 84th-order
  shaper needs 212 bits when built as second-order sections. → [costs.md](15-extended-precision-reconstruction/costs.md),
  [extended-precision-algorithms.md](15-extended-precision-reconstruction/extended-precision-algorithms.md),
  [integer-and-transform-arithmetic.md](15-extended-precision-reconstruction/integer-and-transform-arithmetic.md)
- Not settled: the scorecard's formats, band edge and convolution method; whether his bit counts include the sign;
  his hardware costs.
  [examination.md](15-extended-precision-reconstruction/examination.md)
