# 14: Measurement and experiments

An upsampler's effects fall into three groups. Some can be checked exactly inside the computer, by subtracting one version from another. Some appear only at the DAC's
analog output and need a recording device there. A few can only be judged by ear, in a blind test. This topic says which claim belongs to which group, what each tool can
see, and which experiments are worth doing on our chain, in order. It designs experiments; it ran none.

**State: examined, 2026-12-21** ([examination.md](examination.md)). The arithmetic held; several inputs did not: the DAC's noise, the band of our shaper's noise, and what the host can play. Numbers marked "computed" come from `scripts/`.
The analog results it predicts are predictions.

## The ten things to know

1. **Most filter claims can only be tested digitally.** The 12,207-tap filter and a million-tap one differ below 21 kHz by far less than any DAC resolves (topic 02). The R26's noise is near −116 dBFS. No instrument at the DAC's output can show that
   difference, and it lies far below any measured hearing threshold. They do differ from 21.02 to 22.05 kHz, on purpose. → [null-and-bit-exact.md](null-and-bit-exact.md) §1-2
2. **Five questions have no digital answer:** output rate, receiver clock, cause of the DAC's distortion, response above 90 kHz, word length on the ladder. They happen after the last digital word. → [experiment-plan.md](experiment-plan.md) §2
3. **Three of those five need only an ordinary 192 kHz interface, and a Volt 1 will do,** one channel at a time. They look for lines and code patterns, which a longer capture lifts out of the noise. The other two need a 768 kHz ADC (499 euro at the shop read). → [instruments-and-floors.md](instruments-and-floors.md) §5
4. **The R26's true noise is known only as a range,** −116.4 to about −121 dBFS in 20 kHz. Its published figure is the same with and without A-weighting, which plain noise cannot do. → same, §3
5. **Our shaper's noise at 24 bits cannot be seen at the R26's output.** It lies in the ultrasonic band, well under the DAC's own there. At 16 bits it stands well above it. → same, §3
6. **The host can run every test planned here.** Word length, dither, filter and output rate are settings. It takes no file above 192 kHz, and no experiment needs one. → [experiment-plan.md](experiment-plan.md) §3
7. **The words at our receiver need no capture:** both ends are our own code, each checked on its own, with TCP between them. A procedure is kept for debugging. → same, D1
8. **The ladder's errors can be fitted from an ordinary loud capture,** even with two separate clocks (computed). The fit tells a fixed error, which a table can correct, from a dynamic one, which nothing upstream can.
   A wrong structure can pass a noise file, so judge it on a loud tone. → [measuring-the-ladder.md](measuring-the-ladder.md) §4
9. **SINAD at 1 kHz is the wrong figure for an upsampler.** It hardly changes with output rate. The 19+20 kHz pair, a multitone and a 10 kHz tone show it. A plotted noise floor is not a noise level either: it moves 3 dB with each doubling of the FFT.
   → [standards-and-metrics.md](standards-and-metrics.md) §3, §9; [fft-measurement-practice.md](fft-measurement-practice.md) §1
10. **"Not heard" needs a number, and the number depends on how the test stopped.** 20 right of 40 allows a difference heard on 28 % of trials if 40 was fixed in advance, 45 % if one could stop at any time (computed). → [listening-statistics.md](listening-statistics.md) §3-4

## Settled, contested, open

**Settled**
- FFT scaling, window bandwidths, jitter sidebands, null limits: standard theory, re-checked.
- Our convolver cannot wrap around: its transform is always twice the kernel's padded length (read in the code).
- One amplifier's SINAD can read from 110 to 125 dB by analyser settings alone (shown by GoldenSound). → [reviewer-practice.md](reviewer-practice.md)

**Contested**
- Whether one-number difference metrics (PK metric, df-metric) follow what people hear. No listening validation was found for either.

**Open, and only a capture answers it**
- What the R26 does at 352.8k and 705.6k, and above 90 kHz.
- Whether its −95 dB distortion is fixed, and whether it sits in the ladder or the output stage.
- Whether it reclocks what our receiver sends.

**Open, and only a listener answers it**
- Whether any reconstruction-filter difference is audible in this system.

## What this means for our chain, in order

1. **Null the 12,207-tap filter against our million-tap filter on our own convolver (F2).** Files only. Success would cut latency from 743 to 8.7 ms. Waits until that filter is wanted.
2. **Measure our convolver's rounding (F1).** Seconds of processor time; expected to pass.
3. **Listen blind (L1),** starting with the largest difference. It needs no change of the host: each variant is a pre-rendered 176.4k file. If sample-and-hold against the million-tap filter is not heard, stop.
4. **With an analog capture,** run A1, A3 and A5 in one session on the Volt 1, A1 first. The R26's treble error is dynamic, and only the 19+20 kHz pair shows whether a high rate shrinks it. Buy the dearer ADC only if A4 or A2 is wanted.
5. **Expect little from ladder correction.** The model's 23 dB is for full scale. At a usual volume of −16 dB, music would gain a few dB at most, and nothing in the treble.
6. **Leave the 24-bit shaper as it is.** Topics 06 and 08 agree, and A2 would most likely confirm it.

Dropped for now: headroom and limiter tests, DSD output, library census, probes of a running HQPlayer. Reasons: [experiment-plan.md](experiment-plan.md) §8.

## Deep docs

| Doc | Holds | Read it when |
|---|---|---|
| [experiment-plan.md](experiment-plan.md) | eight ranked experiments with claim, procedure, pass and fail, smallest version; what needs an analog capture; what the host can play; where every topic's proposal went | deciding what to do next |
| [instruments-and-floors.md](instruments-and-floors.md) | instruments compared, their noise against the R26, ways below their floor, the choice | buying or borrowing |
| [measuring-the-ladder.md](measuring-the-ladder.md) | predictions for the R26, the bit-weight fit and its stress test, response, folding, clock lines | preparing A1 to A5 |
| [fft-measurement-practice.md](fft-measurement-practice.md) | scaling, windows, averaging, capture length, settings, mistakes | analysing a capture |
| [standards-and-metrics.md](standards-and-metrics.md) | units, AES17-type tests, intermodulation, multitone, linearity, jitter tests, which metric answers what | choosing or reading a figure |
| [null-and-bit-exact.md](null-and-bit-exact.md) | digital and analog nulls, DeltaWave and others, proving a path bit-exact | comparing two versions |
| [listening-statistics.md](listening-statistics.md) | stopping rules, what a null rules out, ordered tests | before L1 |
| [reviewer-practice.md](reviewer-practice.md) | how the review sites measure, and the weak points | reading a published figure |
| [examination.md](examination.md) | what a second check found wrong, the stress test, what is not settled | judging how far to trust this topic |

Also: [sources.md](sources.md), [still to read](../still-to-read.md), and `scripts/` (test-file generator and the computations).
