# HQPlayer measured by others

HQPlayer is sold without curves or coefficients, so what is known in numbers comes from people who recorded its output. One source
is systematic: the HQPlayer atlas by Sautium, which played test signals through every filter and nearly every modulator and
published the figures. Two reviewers add plots of single settings. Everything here is their work, class (b).

**Licence of the tables.** The figures marked "atlas" are from the *Sautium HQPlayer atlas*, dataset hqp-atlas v1, published
2026-11-19, https://sautium.net/hqplayer/atlas/, licensed CC BY 4.0. The columns were chosen and the words shortened for this page.

## 1. How the atlas was made, and its limits

- HQPlayer Desktop 6.1.0 (engine 6.2.3; the three "aclean" filters on engine 6.3.3 of version 6.2.1) played single-sample impulses, sweeps, tones, tone pairs and silence; its digital output was recorded, with no
  DAC in the path. Impulses were placed by correlation with the ideally upsampled source.
- Filters were measured with 32-bit output, without dither. Rounding to 32 bits hides everything deeper than about 165 dB, so
  "≥" means *at least*, not the real depth.
- "Non-zero length" runs from the first to the last output sample that is not zero after rounding: a lower bound of the filter's length.
- The recordings and the measuring tool are not public.

## 2. Filters, 44.1 kHz to 705.6 kHz (atlas)

−3 dB point in kHz; attenuation at 22.05 kHz and worst image in dB; length of the impulse response above −100 dB, and non-zero, in ms.

| Filter | Phase | −3 dB | At 22.05 kHz | Images | Above −100 dB | Non-zero |
| --- | --- | --- | --- | --- | --- | --- |
| asrc | linear | 21.816 | 6.0 | 125.1 | 2.4 | 2.9 |
| asymfir | intermediate | 20.779 | 41.2 | 147.2 | 2.4 | 3.4 |
| closed-form | linear | 22.051 | 1.2 | 70.3–71.7 | 371.5 | 464.4 |
| closed-form-fast | linear | 22.050–22.051 | 0.0–2.5 | 70.2–72.8 | 185.8 | 371.5 |
| closed-form-m | linear | 22.050 | 1.2 | 82.3–83.7 | 1114.5 | 1857.6 |
| fft | linear | 20.567 | 43.4 | ≥170.4 | 2.1 | 2.8 |
| fir | linear | 20.779 | 41.2 | 160.5 | 2.3 | 3.0 |
| iir | minimum | 20.282 | 120.2 | 120.1 | 8.5 | 17.3 |
| iir2 | minimum | 20.472 | 120.6 | 120.0 | 5.1 | 9.7 |
| minphasefir | minimum | 20.779 | 41.3 | 155.4 | 2.2 | 2.9 |
| minringfir-lp | linear | 21.237 | 13.0 | 47.0 | 1.1 | 1.1 |
| minringfir-mp | minimum | 21.237 | 13.0 | 47.0 | 1.1 | 1.1 |
| poly-sinc-aclean-ext2 | linear | 19.034 | ≥175.7 | ≥167.8 | 2.6 | 3.5 |
| poly-sinc-aclean-gauss | linear | 19.097 | 118.5 | ≥168.0 | 2.0 | 3.2 |
| poly-sinc-aclean-xtr | linear | 19.173 | ≥169.2 | ≥168.1 | 2.6 | 3.5 |
| poly-sinc-ext | linear | 20.794 | 47.2 | 113.7 | 2.4 | 2.7 |
| poly-sinc-ext2 | linear | 20.898 | ≥169.4 | ≥165.4 | 7.0 | 10.2 |
| poly-sinc-ext2-hires-ip | intermediate | 18.350 | ≥171.0 | ≥165.8 | 3.8 | 7.1 |
| poly-sinc-ext2-hires-lp | linear | 18.350 | ≥172.0 | ≥166.1 | 3.7 | 5.1 |
| poly-sinc-ext2-hires-mp | minimum | 18.350 | ≥172.2 | ≥166.6 | 3.7 | 4.8 |
| poly-sinc-ext2-long | linear | 20.385 | ≥169.5 | ≥165.5 | 7.0 | 10.2 |
| poly-sinc-ext2-medium | linear | 20.283 | ≥170.7 | ≥165.5 | 4.0 | 5.5 |
| poly-sinc-ext2-short | linear | 20.564 | 21.2 | ≥169.6 | 2.1 | 2.7 |
| poly-sinc-ext2-xl | linear | 21.778 | ≥154.8 | ≥164.7 | 44.9 | 78.4 |
| poly-sinc-ext2-xla | linear | 20.497 | ≥162.3 | ≥165.4 | 45.4 | 78.4 |
| poly-sinc-gauss-halfband | linear | 21.914 | 6.0 | ≥165.7 | 4.3 | 7.1 |
| poly-sinc-gauss-halfband-s | linear | 21.849 | 6.0 | 150.4 | 3.0 | 4.3 |
| poly-sinc-gauss-hires-ip | intermediate | 18.369 | ≥170.8 | ≥167.0 | 2.7 | 4.4 |
| poly-sinc-gauss-hires-lp | linear | 18.369 | ≥170.2 | ≥167.6 | 2.6 | 4.1 |
| poly-sinc-gauss-hires-mp | minimum | 18.369 | ≥171.0 | ≥167.1 | 2.6 | 3.6 |
| poly-sinc-gauss-long | linear | 20.392 | ≥165.6 | ≥165.6 | 4.9 | 8.0 |
| poly-sinc-gauss-medium | linear | 20.340 | 125.7 | ≥165.8 | 3.5 | 5.6 |
| poly-sinc-gauss-short | linear | 20.679 | 25.6 | 124.8 | 1.8 | 2.8 |
| poly-sinc-gauss-xl | linear | 21.779 | ≥155.9 | ≥164.6 | 32.1 | 59.5 |
| poly-sinc-gauss-xla | linear | 20.498 | ≥160.7 | ≥165.6 | 32.3 | 59.5 |
| poly-sinc-hb | linear | 21.908 | 6.0 | ≥166.0 | 4.0 | 5.6 |
| poly-sinc-hb-l | linear | 21.909 | 6.0 | ≥166.4 | 4.0 | 5.6 |
| poly-sinc-hb-m | linear | 21.804 | 6.0 | 158.2 | 2.3 | 2.9 |
| poly-sinc-hb-s | linear | 21.598 | 6.0 | 47.6 | 1.3 | 1.4 |
| poly-sinc-hb-xs | linear | 21.322 | 6.0 | 24.9 | 0.8 | 0.8 |
| poly-sinc-long-ip | intermediate | 20.338 | ≥167.7 | ≥165.8 | 3.4 | 5.7 |
| poly-sinc-long-lp | linear | 20.338 | ≥174.8 | ≥166.9 | 3.3 | 4.6 |
| poly-sinc-long-mp | minimum | 20.338 | ≥171.5 | ≥167.8 | 3.3 | 4.2 |
| poly-sinc-lp | linear | 20.717 | 29.9 | ≥168.6 | 1.9 | 2.6 |
| poly-sinc-mp | minimum | 20.717 | 29.9 | ≥169.4 | 1.9 | 2.4 |
| poly-sinc-mqa-mp3-lp | linear | 18.425 | 66.2 | 112.0 | 1.0 | 1.1 |
| poly-sinc-mqa-mp3-mp | minimum | 18.425 | 66.2 | 112.0 | 0.9 | 1.1 |
| poly-sinc-short-lp | linear | 20.004 | 26.6 | 102.2 | 1.2 | 1.6 |
| poly-sinc-short-mp | minimum | 20.004 | 26.6 | 102.2 | 1.2 | 1.5 |
| poly-sinc-xtr-lp | linear | 21.722 | 34.0 | ≥164.7 | 7.7 | 11.7 |
| poly-sinc-xtr-mp | minimum | 21.722 | 34.0 | ≥165.6 | 8.3 | 10.9 |
| poly-sinc-xtr-short-lp | linear | 20.565 | 145.5 | ≥166.3 | 3.6 | 5.2 |
| poly-sinc-xtr-short-mp | minimum | 20.565 | 145.4 | ≥165.8 | 3.8 | 4.9 |
| polynomial-1 | linear | 15.886 | 6.0 | 7.3 | 0.0 | 0.0 |
| polynomial-2 | linear | 17.820 | 6.1 | 8.3 | 0.1 | 0.1 |
| sinc-medium | linear | 22.041 | 13.0 | 121.1 | 87.5 | 92.9 |
| sinc-short | linear | 22.013 | 13.0 | 97.3 | 22.8 | 23.2 |
| sinc-L | linear | 22.050 | 13.0 | ≥162.5 | 1126.0 | 2971.8 |
| sinc-Lh | linear | 22.049 | 6.0 | ≥164.0 | 266.4 | 370.6 |
| sinc-Ll | linear | 22.049 | 13.0 | ≥161.8 | 819.6 | 1486.0 |
| sinc-Lm | linear | 22.048 | 13.0 | ≥144.6 | 303.6 | 371.5 |
| sinc-Ls | linear | 22.041 | 13.0 | 121.1 | 87.4 | 92.9 |
| sinc-M, sinc-Mx | linear | 21.024 | ≥147.9 | ≥165.5 | 320.4 | 1158.8 |

What the table shows:

- **Three kinds of band edge.** Half-band types are 6 dB down at 22.05 kHz; filters of the apodizing kind are at full depth there; a few
  (poly-sinc-lp, -xtr, -ext) sit between. The −3 dB points run from 18.4 kHz (the types for high-rate sources) to 22.05 kHz; only the two polynomial types are lower.
- **Length spans more than three orders of magnitude,** from about a millisecond to three seconds (the two polynomial types are shorter still), while the depth of the images is out of the test's reach for most.
- sinc-M and sinc-Mx gave the same samples at every rate pair tried with 705.6 or 768 kHz output.
- Every filter was flat below its edge within the printed precision, apart from the slow ones.

## 3. Modulators (atlas)

"Idle" is the noise from 20 Hz to 20 kHz of the bit stream while silence plays, in dB relative to a full-scale PCM sine, at DSD256
from 44.1 kHz unless stated. HQPlayer writes full-scale PCM at 50 % modulation.

| Modulator | Generation | Idle dB | A-weighted | THD+N, tone at −60 dBFS | Highest stable tone, dBFS | Noise under a 0 dBFS tone pair | Noise passes −120 dB/Hz at, kHz |
| --- | --- | --- | --- | --- | --- | --- | --- |
| DSD5 | 1 | −156.9 | −159.2 | −89.9 | −1 | −152.4 | 153 |
| DSD5v2 | 2 | −136.6 | −141.1 | −71.9 | −1 | −131.9 | 158 |
| DSD5v2 256+fs | 2 | −183.3 | −188.2 | −119.0 | −1 | −179.3 | 144 |
| DSD7 | 2 | −154.1 | −158.3 | −92.1 | −1 | unstable (both channels) | 151 |
| DSD7 256+fs | 2 | −189.4 | −197.5 | ≤ −126.0 | −1 | ≤ −184.9 | 155 |
| ASDM5 | 3 | −156.9 | −159.2 | −90.9 | −1 | −152.4 | 153 |
| ASDM7 | 3 | −166.7 | −170.0 | −104.1 | −1 | −163.8 | 147 |
| AMSDM7 512+fs | 3 | −163.3 | −167.0 | −101.0 | −1 | −160.2 | 73 |
| DSD5EC | 4 | −153.9 | −156.3 | −90.8 | −1 | −149.4 | 148 |
| ASDM5EC | 4 | −153.1 | −155.5 | −90.4 | −1 | −108.0 | 146 |
| ASDM7EC | 4 | −163.7 | −167.1 | −101.9 | −1 | −114.7 | 143 |
| AMSDM7EC 512+fs | 4 | −160.2 | −163.6 | −98.1 | −1 | −98.0 | 71 |
| ASDM5ECv2 / v3 | 5 / 6 | −153.4 / −153.3 | −155.7 | −90.5 | −1 | −112.7 / −109.8 | 144 / 143 |
| ASDM7ECv2 / v3 | 5 / 6 | −163.7 | −167.1 / −167.0 | −102.0 / −101.9 | −1 | −114.0 / −109.7 | 143 / 142 |
| ASDM5EC-ul/light/fast/super | 7 | −135.2 (DSD128 −118.9; DSD512 −139.4) | −137.9 | — | −1 | — | — |
| ASDM7EC-ul/light/fast/super | 7 | −156.0 (DSD128 −149.2; DSD512 −161.1) | −159.2 | — | −1 | — | — |
| ASDM5EC-… 512+fs | 7 | −157.5 (DSD512 −173.3) | −163.9 | — | — | — | — |
| ASDM7EC-… 512+fs | 7 | −191.1 (DSD512 −222.7) | −199.1 | — | −1 | ≤ −188.5 | — |

The AHM modulators need DSD1024 or more and could not be recorded.

What the table shows, without a guess at the reasons:

- **Seventh order is about 10 dB quieter in band than fifth,** except where the tuning differs. All these figures are far below any DAC.
- **The newer generations are not quieter at idle.** The "EC" types read 3 to 4 dB higher than their predecessors, and the seventh generation
  higher again at DSD256: by 7.7 dB in seventh order, by 18 dB in fifth. The maker calls them better; the atlas has no test with music or through a DAC that would show how.
- **The "256+fs" and "512+fs" types trade bandwidth for depth:** at DSD512 a seventh-order one reaches −222.7 dB instead of −161.1.
- **All were stable with tones up to −1 dBFS.** A pair of tones at 0 dBFS upset the plain DSD7.
- The four members of the newest group (-ul, -light, -fast, -super) agree within 0.1 dB at idle and differ in processor load.
- Two plays of the same file did not give the same bits with any of the modulators compared.

## 4. Reviewers

- **Archimago** measured HQPlayer 3.25 through a DAC in 2019 and 4.13.1 digitally in 2022: filter spectra, the PCM noise shapers and dithers side by
  side, and the fifth and seventh order modulators [archimago-2019; archimago-2022]. Of sinc-M he writes that it "literally stops right at 21kHz".
- **GoldenSound** compared HQPlayer with Chord's M Scaler in 2022: with LNS15 its digital noise floor lies up to 220 dB below the test's white noise, against a flat 130 dB or so for the
  M Scaler, with the noise moved out past 140 kHz [goldensound-mscaler]. The review adds that a real DAC's own noise hides much of this.
- **Audio Science Review, Stereophile, Hi-Fi News** measure DACs, not software; no HQPlayer filter study by them was found.

## 5. What has not been measured yet

- Filters deeper than 165 dB, DSD to PCM conversion, or any AHM modulator.
- Any of these settings against each other in a blind test.
