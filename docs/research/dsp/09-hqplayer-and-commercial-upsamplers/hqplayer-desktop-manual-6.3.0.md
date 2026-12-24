# The HQPlayer Desktop 6.3.0 manual (2 December 2026), read against this folder

**Summary.** The Desktop 6.3.0 manual (66 pages, read in full [hqp-man-6.3.0]) is the newest first-party text read, one
minor release past the 6.2.1 help page. **It names no new upsampling filter, dither, shaper or modulator
after 6.2.1**; every quality rating and every apodizing flag equals the 6.2.1 help page. What is new after 6.2.1 is in the
**cleanup filters** (18 kHz linear and minimum phase, 20 kHz minimum phase, a listed 40 kHz). It prints the modulator
"Generation" for the first time in a text we can open, and all 36 values confirm the second-hand table. It says of the "adaptive clean"
filters no more than the help page did. This file holds the filter table (descriptions shortened), the version differences, and every use of "adaptive".

Contents
1. What is new or renamed, release by release
2. What is new after 6.2.1
3. "Adaptive": six different things under one word
4. Other statements that sharpen the other pages
5. The filter table of 6.3.0, every entry

---

## 1. What is new or renamed, release by release

Compared mechanically: the names and columns by `scripts/manual_filter_table.pl` against the 6.2.1 help table, the older manuals by a word
diff of their text [hqp-man-5.7.3; hqp-man-old; hqp-help-6.2.1].

| 6.3.0 against | Filters | Modulators | Dithers, shapers, integrators, DSD noise filters, DSD→PCM conversions |
| --- | --- | --- | --- |
| Desktop 5.7.3 (58 filters, 30 modulators) | **13 new:** sinc-Lh, sinc-long-h; ext2-short, -medium, -long, -xl, -xla; ext2-hires-lp, -ip, -mp; aclean-gauss, -ext2, -xtr. **Gone:** poly-sinc-ext3 (ext2-xla takes its place). **Renamed:** poly-sinc-gauss is now poly-sinc-gauss-medium | **8 new:** ASDM5EC-fast and ASDM7EC-fast, each also 512+fs; AHM5EC4B, AHM7EC4B, AHM5EC8B, AHM7EC8B. **Gone:** AHM5EC5L, AHM7EC5L | same names |
| Desktop 5.16.2 (67 filters, 36 modulators; its title page says 5.16.0) | 3 new: the aclean filters | 2 new: AHM5EC4B, AHM7EC4B, in place of the 5L pair | same names |
| Embedded 6.2.1 help page (69 filters in its PCM table) | **none new** | **none new**, 36 in both | same names |

The 6.3.0 table has 70 filters plus "none" and the "*-2s" row. The one name beyond the 69 is closed-form-16M, which the 6.2.1 help
has too, but only in the SDM list; the Desktop manual prints one table for both modes. The manual writes
"poly-sinc-shrt" where the help writes "poly-sinc-short".

**Columns that differ from the 6.2.1 help** (every other cell is equal):

| Entries | 6.2.1 help | 6.3.0 manual | Other manuals |
| --- | --- | --- | --- |
| sinc-S, -M, -Mx, -MG, -MGa, -L, -Ls, -Lm, -Ll, -Lh: ratio | Integer | 2x up | Desktop 5.16.2 already said "2x up"; 5.7.3 said "Integer" |
| sinc-short, -medium, -long: ratio | Any | Any up | new since 5.16.2, which said "Any"; sinc-long-h keeps "Any" |
| poly-sinc-ext: ratio | Integer up | Integer | — |
| mqa/mp3: ratio | Integer up (PCM table) | "PCM: Integer up SDM: Any" | same rule, one table instead of two |
| xtr-short: focus; FFT, -hb: genre | Timbre; Classical, blank | Timbre, transients; Any, Any | taste, not function |

The description texts differ only in small wording. Two carry information: the 6.3.0 manual leaves out the help's
warning that starting poly-sinc-long for a 44.1k to 48k family change "can take huge amount of time", and it calls ext2's attenuation
"high" where the help says "very high".

## 2. What is new after 6.2.1

The manual describes these; the release notes give no more.

| New after 6.2.1 | The manual's words [hqp-man-6.3.0 §8] |
| --- | --- |
| cleanup **18k lp** | "useful for cleaning up RedBook and higher resolution content with distorted and noisy highest frequencies. It will place a very sharp roll-off (brickwall) linear phase filter at 18 kHz" |
| cleanup **18k mp** | "Minimum phase version of the 18 kHz filter, with no pre-ringing" |
| cleanup **20k mp** | "Minimum phase version of the 20 kHz filter, with no pre-ringing" |
| cleanup **40k** | "a slow roll-off filter for removing high frequency disturbances unrelated to the music, while keeping optimal transient response" (the same words as 30k). No release note mentions it, so its release is unknown |
| linear-phase conversion limits for parametric EQ | "maximum allowed amount of pre-ringing in time", or a "p" argument per section, "l" or "m" |
| DAC correction transport | see §4; 6.3.0's note: "Improved DAC correction interfacing with the DAC" [sig-changelog] |

The other cleanup options are 20k lp ("sharp roll-off linear phase filter at 20 kHz"), 30k, 50k ("a very slow roll-off filter for
cleaning out for example excessive noise shaping from certain ADCs and DSD to PCM conversions"), 2x, 4x and 8x ("Places steep cut-off
at 2x of the base rate"): ten in all, as the product page counts. The 5.16.2 manual had only the 20 kHz switch, "functional only
for 2x and higher source rates".

## 3. "Adaptive": six different things under one word

| Where | Exact words [hqp-man-6.3.0] | Sense |
| --- | --- | --- |
| aclean filters, §4.6 | "Single stage adaptive cleanup Gaussian polyphase sinc filter. Designed specifically for maximal ADC error correction and distortion reduction. Recommended for 1x and Nx." (-ext2: "Extended 2 polyphase sinc filter"; -xtr: "Extreme polyphase sinc filter") | **not said**. The manual does not say what they adapt to; the designer says "the source content" |
| sinc-S, -L, -Ls, -Lm, -Ll, -Lh, sinc-short, -medium, -long, -long-h, §4.6 | "sinc-filter with adaptive number of taps. Number of taps is 4096 x conversion ratio" | **the conversion ratio**; written out in the text itself |
| DSD→PCM sinc-S, §4.4 | "Linear-phase adaptive length sharp roll-off and high attenuation single pass conversion algorithm. Number of taps is 65536" | **the ratio**, by name only: a length is given as one number |
| DSD5, DSD5EC, §4.5 | "Rate adaptive fifth order one-bit delta-sigma modulator" | **the output rate** |
| ASDM5, ASDM7 and their EC forms, AMSDM7, §4.5 | "DSD* modulators are fixed configuration ones while ASDM* modulators are adaptive in various ways based on source signal" | **the signal**; how is not said. The only "adaptive" that the manual ties to the signal |
| Adaptive gain mode, §2.8 | "Apply adaptive gain settings during playback based on metadata or library analysis data" | **a fixed gain per track or album**, from tags or the library scan |
| Adaptive output rate, §4.2 | "makes automatic output rate selection pick sampling rates based on two different rules; grayed selects default or lower rate based on filter and DAC capabilities, while checked selects rate that is multiple of the same base sampling rate as the source" | **the choice of output rate** |

Read as evidence on the aclean question: where the author means the signal, he writes "based on source signal"; for the aclean
filters he writes nothing of the kind, in 6.2.1 or 6.3.0. That is a hint, not proof.

## 4. Other statements that sharpen the other pages

- **EC** is again only "with extended compensation". No explanation anywhere.
- **Generations:** see `hqplayer-modulators-shapers-and-pipeline.md` §2.2. New wording for AHMxEC4B: "Utilizes 1024x and higher output rates for
  improved performance with most bit-perfect D/A conversions".
- **DAC correction** (§7): the corrections "are specific to a DAC model and output rate". New limit (§4): "Due to the way
  ASIO drivers work, a full direct DAC communication is not possible with ASIO drivers, this limits DAC correction functionality. On
  Windows, using WASAPI backend is recommended when DAC correction is desired".
- **DAC bits** (§4.4), now a table: Holo Cyan 2, Spring, Spring 2, Spring 3 and May 20; **Denafrips 19** (20 up to 5.16.2); LAiV Harmony DAC
  and µDAC 18. The rule is unchanged: LNS15, NS9 or NS5 with a high output rate "linearity errors inherent to all R2R DACs can be corrected".
- **Apodizing counter** (§2.6): it counts "detected errors that originate from the recording ADC or mastering tools"; "This detection is not
  absolute, but can be used as guidance to decide when non-apodizing filter shouldn't be used. There is no harm in using apodizing filter for
  content that doesn't need one. But there is harm using non-apodizing filter for content that would need one". It advises the listener; the manual never says it
  switches a filter. "Only suitable for highest technical quality source materials" now has a definition: "material where Apod counter stays below 10
  for the duration of entire track" (§4.6, since 5.16).
- **Level:** "Maximum modulation depth is monitored and when necessary limited to 50% to retain best possible output fidelity" (§2.14);
  "Limiting sensitivity depends on selected filter and upsampling ratio" (§2.5). The fixed-volume box is "roughly -3 dB" checked and "roughly -6 dB"
  grayed. DirectSDM sets PCM to a "fixed -3 dBFS value" (§4.5); the 6.2.1 help says −3.5 dB. The two first-party texts disagree.
- **Skip cleanup filter** (§4.5, new since 5.16.2): cleanup filters are then "not applied to DSD sources, when output mode is SDM".
- **CUDA** now asks for 4 GB of graphics memory (2 GB up to 5.16.2). "Use LP cores" is new, "mainly useful on Apple M6 type CPUs".

## 5. The filter table of 6.3.0, every entry

[hqp-man-6.3.0 §4.6]. The descriptions are shortened into our own words; the other columns are the manual's. **[S]** = for SDM output
the filter runs in two stages through at least 16x. **[Q]** = the manual advises it only for material of the highest technical quality.
**[M]** = also suited to MP3 and MQA material. Q = quality of 5. "1x" means source rates below 50 kHz. The manual adds that the
"poly-sinc" variants are the author's main recommendation. Measured corners: the master table, `hqplayer-filters-catalogue.md` §3.

| Filter | Description | Focus | Q | Genre | Ratio | Apod |
| --- | --- | --- | --- | --- | --- | --- |
| none | no rate conversion; only the word length changes | — | 1 | — | 1:1 | N |
| IIR | very steep, analogue-like; no pre-ringing, long post-ringing, a little passband ripple, medium attenuation; time domain | — | 2 | Pop, rock, jazz, blues | Integer | Y |
| IIR2 | steep, analogue-like; no pre-ringing, long post-ringing, no passband ripple, medium attenuation; time domain | — | 4 | Pop, rock, jazz, blues | Integer | Y |
| FIR | the ordinary filter found in hardware; average pre- and post-ringing; time domain | — | 3 | Classical | Integer | Y |
| asymFIR | FIR with shorter pre- and longer post-ringing; changes phase less than minimum phase | — | 3 | Jazz, blues | Integer | Y |
| minphaseFIR | minimum phase FIR; no pre-ringing, fairly long post-ringing | — | 3 | Pop, rock, electronic | Integer | Y |
| FFT | steep "brickwall" applied in the frequency domain; efficient, long impulse response, length set by the user | — | 4 | Any depending on length | 2x | Y |
| poly-sinc-lp | linear phase polyphase sinc; most common ratios; some pre-ringing | Space | 4 | Classical | Any | ½ |
| poly-sinc-mp | minimum phase version; no pre-ringing | Transients | 4 | Jazz, blues | Any | ½ |
| poly-sinc-shrt-lp | less ringing than poly-sinc, slower roll-off | Space, transients | 3 | Jazz, blues, electronic | Any | ½ |
| poly-sinc-shrt-mp | minimum phase version, shorter post-ringing than poly-sinc-mp; best transients | Transients | 3 | Pop, rock | Any | ½ |
| poly-sinc-long-lp | more ringing than poly-sinc, faster roll-off | Space | 4 | Classical | Any | Y |
| poly-sinc-long-ip | intermediate phase version: small pre-ringing, longer post-ringing | Space, transients | 4 | Jazz, blues, electronic | Any | Y |
| poly-sinc-long-mp | minimum phase version: longer post-ringing than poly-sinc-mp, faster roll-off | Transients | 4 | Pop, rock | Any | Y |
| poly-sinc-hb | linear phase half-band, steep, high attenuation. [Q] | — | 4 | Any | Any | N |
| poly-sinc-hb-xs | extremely short half-band, slow roll-off, low attenuation. [Q] | — | 2 | Pop, rock | Any | N |
| poly-sinc-hb-s | short half-band, slow roll-off, average attenuation. [Q] | — | 3 | Pop, rock | Any | N |
| poly-sinc-hb-m | medium half-band, average roll-off, medium attenuation. [Q] | — | 3 | Any | Any | N |
| poly-sinc-hb-l | long half-band, fast roll-off, high attenuation. [Q] | — | 4 | Classical, jazz, blues | Any | N |
| poly-sinc-ext | sharper roll-off and somewhat less attenuation than poly-sinc at about the same length | — | 3 | — | Integer | ½ |
| poly-sinc-ext2 | sharp, high attenuation, fully cut by Nyquist; "Optimal frequency response and harmonic structure" (said of the ext2 group). [S] | Timbre | 5 | Any | Any | Y |
| poly-sinc-ext2-short | slow roll-off, high attenuation. [S] | Timbre | 4 | Pop, rock | Integer up | ½ |
| poly-sinc-ext2-medium | fast roll-off, high attenuation, fully cut by Nyquist. [S] | Timbre | 4 | Any | Any | Y |
| poly-sinc-ext2-long | very fast roll-off, very high attenuation, fully cut by Nyquist. [S] | Timbre | 5 | Any | Any | Y |
| poly-sinc-ext2-xla | very steep, 8 times longer than ext2-long. [S] | Timbre | 5 | Classical | Any | Y |
| poly-sinc-ext2-xl | the non-apodizing 8 times longer version of ext2-long. [Q] [S] | Timbre | 5 | Classical | Any | N |
| poly-sinc-ext2-hires-lp | for hi-res content, linear phase, very high attenuation. [M] | Timbre | 5 | Any | Any | Y |
| poly-sinc-ext2-hires-ip | the same, intermediate phase. [M] | Timbre | 5 | Any | Any | Y |
| poly-sinc-ext2-hires-mp | the same, minimum phase. [M] | Timbre | 5 | Any | Any | Y |
| poly-sinc-mqa/mp3-lp | cleans up the high-frequency noise of MQA or MP3; also for PCM of 88.2 kHz and above; very short ringing, early slow roll-off | Transients | 4 | Classical, jazz, blues | PCM: Integer up SDM: Any | Y |
| poly-sinc-mqa/mp3-mp | minimum phase version | Transients | 4 | Pop, rock | PCM: Integer up SDM: Any | Y |
| poly-sinc-xtr-lp | linear phase, "extreme roll-off and attenuation" | Timbre | 5 | Classical | Any | ½ |
| poly-sinc-xtr-mp | the same, minimum phase | Timbre | 5 | Jazz, blues | Any | ½ |
| poly-sinc-xtr-short-lp | short version of xtr-lp | Timbre, transients | 5 | Electronic, jazz, blues, pop, rock | Any | Y |
| poly-sinc-xtr-short-mp | short version of xtr-mp | Timbre, transients | 5 | Pop, rock | Any | Y |
| poly-sinc-gauss-short | short Gaussian; "Optimal time-frequency response" (said of the gauss group). [S] | Transients | 3 | Electronic, jazz, blues, pop, rock | Integer up | ½ |
| poly-sinc-gauss-medium | Gaussian polyphase sinc. [S] | Transients, timbre | 4 | Any | Any | Y |
| poly-sinc-gauss-long | long Gaussian, extremely high attenuation. [S] | Transients, timbre, space | 5 | Any | Any | Y |
| poly-sinc-gauss-xla | extra long, apodizing, extremely high attenuation. [S] | Transients, timbre, space | 5 | Classical, jazz, blues | Any | Y |
| poly-sinc-gauss-xl | extra long, extremely high attenuation. [S] | Transients, timbre, space | 5 | Classical, jazz, blues | Any | N |
| poly-sinc-gauss-hires-lp | for hi-res content, linear phase, extremely high attenuation. [M] | Transients, timbre, space | 5 | Any | Any | Y |
| poly-sinc-gauss-hires-ip | the same, intermediate phase. [M] | Transients, timbre, space | 5 | Any | Any | Y |
| poly-sinc-gauss-hires-mp | the same, minimum phase. [M] | Transients, timbre, space | 5 | Any | Any | Y |
| poly-sinc-gauss-halfband | Gaussian half-band, slightly leaky around Nyquist, extremely high attenuation. [Q] | Transients, timbre, space | 4 | Any | Any | N |
| poly-sinc-gauss-halfband-s | short version, leaky around Nyquist, high attenuation. [Q] | Transients, timbre, space | 3 | Any | Any | N |
| poly-sinc-aclean-gauss | single stage "adaptive cleanup", Gaussian; for ADC error correction and distortion reduction; for 1x and Nx | Transients, timbre, space | 5 | Any | Any up | Y |
| poly-sinc-aclean-ext2 | the same, Extended 2 | Timbre, space | 5 | Classical, jazz, blues | Any up | Y |
| poly-sinc-aclean-xtr | the same, Extreme | — | 5 | — | Any up | Y |
| ASRC | somewhat like FIR, converts any rate to any other asynchronously; heavy, not recommended | — | 2 | — | Any | N |
| polynomial-1 | polynomial interpolation, no apparent ringing, slow roll-off in the top octave, poor image rejection; not recommended | — | 1 | — | Integer up | N |
| polynomial-2 | better image rejection, one cycle of ringing; not recommended | — | 1 | — | Integer up | N |
| minringFIR-lp | linear phase, minimises ringing; between the polynomials and poly-sinc-short in performance and ringing | Transients | 2 | — | Integer up | N |
| minringFIR-mp | minimum phase version | Transients | 2 | — | Integer up | N |
| closed-form | closed form interpolation, "high number of taps" | — | 3 | — | 2x up | N |
| closed-form-fast | lower CPU load and precision, about 24-bit PCM | — | 2 | — | 2x up | N |
| closed-form-M | one million taps | — | 3 | — | 2x up | N |
| closed-form-16M | 16 million taps | — | 3 | — | 2x up | N |
| sinc-S | 4096 taps x conversion ratio; very sharp, high attenuation; variant of ext2-xla | Space, timbre | 4 | Any | 2x up | Y |
| sinc-M | one million taps; very sharp, high attenuation; variant of ext2-xla | Space, timbre | 4 | Classical, jazz, blues | 2x up | Y |
| sinc-Mx | sinc-M at constant time: 65536 x conversion ratio, a million taps at 16x; variant of ext2-xla | Space, timbre | 4 | Classical, jazz, blues | 2x up | Y |
| sinc-MG | Gaussian at constant time, 65536 x conversion ratio; extremely high attenuation; variant of gauss-xl | Transients, timbre, space | 4 | Classical, jazz, blues | 2x up | N |
| sinc-MGa | the apodizing version; variant of gauss-xla | Transients, timbre, space | 4 | Classical, jazz, blues | 2x up | Y |
| sinc-L | 131070 taps x conversion ratio; extremely sharp, average attenuation | — | 3 | Classical | 2x up | N |
| sinc-Ls | 4096 x conversion ratio, average attenuation | — | 2 | Any | 2x up | N |
| sinc-Lm | 16384 x conversion ratio, average attenuation | — | 2 | Classical, jazz, blues | 2x up | N |
| sinc-Ll | 65536 x conversion ratio, average attenuation | — | 3 | Classical | 2x up | N |
| sinc-Lh | 16384 x conversion ratio, high attenuation; said to be much better than sinc-L at 1/8 of the load | — | 4 | Classical, jazz, blues | 2x up | N |
| sinc-short | short, length follows the ratio, average attenuation. [S] | — | 2 | Any | Any up | N |
| sinc-medium | length follows the ratio, average attenuation. [S] | — | 2 | Classical, jazz, blues | Any up | N |
| sinc-long | long, length follows the ratio, average attenuation. [S] | — | 3 | Classical | Any up | N |
| sinc-long-h | long, length follows the ratio, high attenuation. [S] | — | 4 | Classical, jazz, blues | Any | N |
| \*-2s | two stages: at least 8x with the chosen filter, then a filter made for already oversampled material; less CPU load for the same quality | — | — | — | Same as the base filter | as base |
