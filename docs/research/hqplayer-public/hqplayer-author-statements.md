# The HQPlayer author's design views

Jussi Laako, the only developer of HQPlayer, has explained his choices in forum posts for more than ten years, usually as "Miska" or
"jussi_laako". This page sums up what he said about filters, modulators and DACs, with a few short quotes. All of it is class (c), a
designer's statement; section 6 says which statements have been tested. The dates link to the posts on the Roon Community forum.

## 1. Aims for a filter

- Short in time and good in frequency at once: "as short as possible in time domain while being as good as possible in frequency domain", with
  very high attenuation ([2023-02-12][p1]). Because time and frequency are tied to each other, he stays "somewhere in the middle" himself and offers the whole range ([2020-10-29][p2]).
- At 44.1 kHz the response should already be well down at 21.5 kHz and reach full depth by 22.05 kHz, so that no image passes, but not so
  steeply that it rings for long ([2024-04-18][p3]).
- Depth: more than 192 dB for the ordinary types and more than 240 dB for the extreme ones, because high-rate modulators can carry it ([2017-05-23][p4]).
- The conversion should run in one step to the final rate, not in a cascade; this is how the types without "-2s" in their name work ([2017-10-23][p5]).

## 2. The recording comes first

- His main argument for apodizing filters is the recording's own converter. A popular ADC chip reaches its full alias attenuation, 85 dB, only at about
  18 kHz when it delivers 44.1 kHz, so the band from there to 22.05 kHz holds a rising share of folded sound ([2025-04-05][p6]). An apodizing filter changes the "fingerprint" that the ADC's
  filter left, and cleans up part of its errors ([2023-02-16][p7]).
- Filters that keep the original samples, such as half-band types, always let some images through ([2024-04-18][p3]). With filters that are not apodizing, more depends on how each album was made ([2017-11-21][p8]).
- Topic 12 checks the premise against datasheets ([adc-and-decimation-chains.md](../dsp/12-decimation-adc-src-quality-mqa/adc-and-decimation-chains.md)) and topic 04 the
  effect of such a filter ([apodizing.md](../dsp/04-phase-time-domain-apodizing/apodizing.md)).

## 3. Length, ringing and phase

- A filter rings only when the music reaches its transition band, and it rings at that frequency; a longer filter rings longer ([2021-03-20][p9]).
- "number of taps is very irrelevant number" ([2017-01-10][p10]). Length affects only the width of the transition band ([2023-02-16][p7]), and has no relation to whether a filter is apodizing ([2021-05-25][p11]).
- A very long filter run over one track alone cuts off transients near the start and the end, unless silence is added: a filter of one second needs half a second at each end ([2021-05-25][p11]).
- Minimum phase has no ringing before the event but changes the phase; if in doubt the advice is linear phase ([2022-09-06][p12]). For studio rock, transients tend to matter more than space; for a
  symphony recorded with one pair of microphones it is the other way round ([2021-02-08][p13]).

## 4. Modulators and DSD

- DSD is "much more native for modern converters than PCM", because nearly all of them are delta-sigma types inside ([2025-12-07][p14]). Quality then depends "pretty much 50/50" on the modulator and on the
  analogue filter ([2021-09-08][p15]).
- The advice on modulators follows the DAC: fifth order for ESS chips and others with a gentle analogue filter, seventh elsewhere ([2022-02-13][p16]; the manual says the same).
- HQPlayer's modulators have about 160 dB signal to noise at DSD64 ([2021-09-09][p17]), and what they leave is random noise, without tones tied to the music ([2025-12-12][p18]).
- For PCM output at 44.1 or 48 kHz the manual recommends plain TPDF dither; none of its noise shapers is meant for these rates.

## 5. DACs and listening

- Most DAC chips raise the rate only to 352.8 or 384 kHz with a real filter and repeat samples from there on; the software runs its filter up to the final rate ([2025-12-07][p14]).
- A DAC without oversampling fed at 44.1 kHz loses treble, passes images and can misplace a transient by up to one sample; fed at a high rate, such as 1.5 MHz, its simple analogue filter is just enough ([2023-07-13][p19]).
- He listens "90% through headphones", most of all when developing algorithms ([2023-01-28][p20]), and holds that some audible differences do not show in common measurements ([2025-01-07][p21]).
- DAC corrections, added to HQPlayer in 2024, undo errors of a given DAC model, worked out from measurements of its output. He thinks they level out the differences between DACs without removing them ([interview, 2026-11-11][p22]).

## 6. Which statements have been tested

| Statement | Status |
| --- | --- |
| Filters reach 192 to more than 240 dB | at least 165 dB confirmed by the atlas, whose floor that is; beyond that untested (b) |
| About 160 dB signal to noise at DSD64 | the atlas reads −149 to −167 dB for most one-bit types at DSD128 and DSD256; DSD64 was not measured (b) |
| sinc-M equals sinc-Mx at 16 times the rate | identical samples in the atlas (b) |
| The newer modulators are better | their idle noise in band is higher, not lower (b); other properties have no public test |
| Removing the top of the band corrects the recording | the mechanism is established (a); no blind test shows that it is heard |
| A filter rings only when music excites its band edge | established theory (a), [ringing-and-gibbs.md](../dsp/04-phase-time-domain-apodizing/ringing-and-gibbs.md) |

No post by Laako was found that reports a blind test of these filters or modulators.

[p1]: https://community.roonlabs.com/t/t/244185/59
[p2]: https://community.roonlabs.com/t/t/44057/2606
[p3]: https://community.roonlabs.com/t/t/261032/247
[p4]: https://community.roonlabs.com/t/t/25687/18
[p5]: https://community.roonlabs.com/t/t/25687/66
[p6]: https://community.roonlabs.com/t/t/296839/9
[p7]: https://community.roonlabs.com/t/t/244185/69
[p8]: https://community.roonlabs.com/t/t/25687/72
[p9]: https://community.roonlabs.com/t/t/6061/1267
[p10]: https://community.roonlabs.com/t/t/6074/276
[p11]: https://community.roonlabs.com/t/t/147212/14
[p12]: https://community.roonlabs.com/t/t/6061/2894
[p13]: https://community.roonlabs.com/t/t/6061/1142
[p14]: https://community.roonlabs.com/t/t/311401/20
[p15]: https://community.roonlabs.com/t/t/171119/17
[p16]: https://community.roonlabs.com/t/t/160210/676
[p17]: https://community.roonlabs.com/t/t/171119/38
[p18]: https://community.roonlabs.com/t/t/311401/41
[p19]: https://community.roonlabs.com/t/t/247142/5
[p20]: https://community.roonlabs.com/t/t/199027/47
[p21]: https://community.roonlabs.com/t/t/289922/92
[p22]: https://audiophilestyle.com/ca/bits-and-bytes/interview-jussi-laako-on-hqplayer-dac-correction-you-may-need-this-r1457/
