# How reviewers measure DACs and upsamplers, and where each method is weak

1. Published SINAD tables compare DACs at 1 kHz and full scale. They say almost nothing about an upsampler.
2. Bandwidth, weighting, output level, load and notch mode move a SINAD figure by up to 15 dB on one device [goldensound-trust].
3. Nobody read for this topic publishes output-rate comparisons on a ladder with fixed filter and level. Our experiment A1 would be new.
4. A plotted FFT floor is not a noise level; it depends on FFT length and window.
5. Only L7Audiolab gives independent data on our DAC, and its graphs were read by eye.

**Contents:** 1 Who does what · 2 Settings that move a figure · 3 Weak points for upsamplers · 4 What to copy

## 1. Who does what

| Reviewer | Equipment | Strength | Weakness for our questions |
|---|---|---|---|
| Audio Science Review | Audio Precision, normally at 48k, 22.4 kHz bandwidth (as GoldenSound reports it; the site itself was not readable) | the same dashboard for every device | ranked by one 1 kHz figure; its settings must be read from the screen shots |
| L7Audiolab | APx555 | full settings panel shown; OS against NOS, several low-pass filters | text brief, no raw data [l7-r26] |
| GoldenSound | APx555, 20 kHz filter | full reports with all settings; explains his own method's traps | normally at the device's own output level, so figures do not line up with sites that normalise to 4 V |
| Stereophile (Atkinson) | Audio Precision SYS2722 since 2008 [atkinson2008] | decades of the same tests: −90 dBFS waveforms, J-test, 19+20 kHz, filter response with white noise | graphs only |
| Archimago | RME ADI-2 Pro, Cosmos ADC and APU | states the limits of his instruments and tests them [archi-adclimits]; runs blind tests | one unit of each device |

## 2. Settings that move a figure

From GoldenSound's demonstration on one amplifier, unchanged throughout [goldensound-trust] (b): run-to-run scatter was about ±1 dB, and changing only analyser
settings moved SINAD from about 110 to 125 dB. The settings are bandwidth (20, 22.4 kHz or more), weighting, the analyser's
notch path on or off, and its generator (analog or DAC). For DACs add output level, USB grounding, sample rate, the
filter selected and the jitter setting of the DAC's clock recovery.

A comparison is valid when all of these are equal and stated. In practice that means one person, one session, one file.

## 3. Weak points for upsamplers

- **The upsampler is never isolated.** A review compares "DAC with player A" and "DAC with player B". Filter, level, dither and rate all change. Our plan changes one at a time.
- **20 kHz bandwidth hides the main effect.** Images are above it. Their in-band consequence shows only in 19+20 kHz and multitone tests.
- **A test tone cannot show a long filter's merit.** Below its passband edge every good filter passes a tone identically (topic 02).
- **Undithered tones** make a player's correct 24-bit dither look like a loss, or hide truncation behind coherent codes.
- **A null reported as one number** is dominated by the worst band. A −60 dB null may be entirely above 21 kHz (topic 13, `evaluation-methodology.md` §2).

## 4. What to copy

L7's settings panel, GoldenSound's full report, Atkinson's constancy over years, Archimago's habit of measuring the instrument first. Our own runs keep
the capture files, so any figure can be recomputed.
