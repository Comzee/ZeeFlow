# What this suggests for our chain

**In five lines.** Keep binary64 in the audio path. Take two things from this subject: exactness, meaning a convolver whose output is one defined set of bits on every machine, which costs 1.2 to 1.5 times binary64 and already exists in topic 10; and extended precision offline, in filter design and
in test references. A −990 dB convolution would be possible in real time; with 24-bit input it would leave the error against the original waveform unchanged. We would not build it. Five experiments follow in order of value. If a shaper is ever aimed below −250 dB, build it as a cascade of second-order sections, not with a wider word.

Contents: 1 is exact convolution the sound use? · 2 what exactness does not give · 3 ranked experiments · 4 set aside

## 1. Is exact convolution the sound engineering use? Yes, for testing first

What an integer convolver gives that no float path can:

- **One right answer.** Output = Σ h_int · x_int, rounded by a stated rule. Any implementation (AVX2, NEON, GPU, another FFT size, another block partition) must give the same bits, so a test is a hash comparison and not a tolerance.
- **Proof instead of margin.** Topic 10's convolver has 11 bits of proven headroom at its worst-case input. The guaranteed bound for a binary64 FFT is only −201 to −208 dBFS for a single sample, though the measured error is −310.
- **A clean fault detector.** A flipped bit, a race or a block-edge mistake shows as a non-zero difference. Under a tolerance of −300 dB small faults can hide.
- **Low cost:** 21-26 ns per output against 16-22.

What it needs: taps rounded to a stated number of fraction bits (44 to 48 keep a million-tap response to −240 and −264 dB, dsp-10 §4), integer input (24-bit files are; a volume step must be multiplied into the taps, come after, or widen the integer input, because rounding it back to 24 bits first would add a second −144.5 dB), and a stated rounding to the shaper's input format.

The salvaged project's digit method (`integer-and-transform-arithmetic.md` §3) reaches the same goal for short filters with plain dot products, and is the simpler code: with 24-bit input and 48-bit taps in 3 digits of 16 bits it is three binary64 dot products per output (inferred; the bound allows Σ|digit| up to 2^30 per phase).

## 2. What exactness does not give

What it changes lies near −310 dBFS, far below the noise of any DAC, so it cannot be measured at the output. It does not make the output equal to HQPlayer's or to another player's, whose own taps and order differ. And the reproducibility ends at the first non-integer stage: a noise shaper in floating point after the convolver has to follow the bit-exact rules of the engineering notes Part D
(fixed order, no contraction, no fast-math) for the 24-bit output to be reproducible as well.

## 3. Ranked experiments

| # | experiment | why | test and pass mark |
|---|---|---|---|
| 1 | **Use the exact convolver as the reference in the engine's tests.** Run binary64 and three-prime NTT on the same integer taps and recorded 24-bit input | turns "accurate to −310 dB" into a check that runs on every change | difference at or below C·u·√(log₂K)·rms(y) with C ≤ 1.1, on every block, no exceptions |
| 2 | **Count output differences after the shaper:** binary64 against exact convolver, same shaper and dither seed | gives the honest figure for what exactness changes in our 24-bit output. Expect a tiny fraction of samples to round differently, after which a recursive shaper takes another path of equal noise | equal noise spectra to the accuracy of the estimate; report the first differing sample |
| 3 | **Design all filters at 165 bits or more and round once**, storing the tap bits and a hash | removes design noise, makes filters reproducible across machines and library versions | the same hash from two machines; response within 1 dB of the length law down to the tap-rounding floor |
| 4 | **Replace accumulating phases by integers** wherever a ratio or a test tone is generated | −133 dB null after an hour is the largest arithmetic error found in this topic | exact return after the ratio's period; a null that does not move with time |
| 5 | **Spend the taps on the edge:** the same length at −200 to −220 dB instead of deeper | the transition band is where real music has its error (−65 dB in his data) | error on real excerpts at full bandwidth against a longer reference, by filter (with topic 02) |

Experiment 2 also answers the question this topic began with, in the only form that matters to a listener: how many output words change. The salvaged project's own version of it found no differing 24-bit codes between two binary64 filters, and eight 32-bit codes between binary64 and exact arithmetic (P36, P69). Theory gives the size to expect: one code in about 1.4·10^7 at 32 bits, so his eight fit some 10^8 compared words; at 24 bits, before any shaper, one in several 10^9 (computed here, `scripts/fragments_check.py`).

## 4. Set aside

A double-double or wider audio path; shapers aimed below about −200 dB, whose floor lies under the input's own noise by 55 dB or more already; 80-bit x87 anywhere in the path; a −990 dB filter for playback; ExBLAS or superaccumulators in the engine (integers do the same job with less); AVX-512 IFMA code while the target CPU lacks it.
