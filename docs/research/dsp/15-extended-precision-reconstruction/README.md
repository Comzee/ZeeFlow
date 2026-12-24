# 15: Extended-precision reconstruction, and what a floor of hundreds of dB means

> **The "−990 dB" that prompted this topic is unconfirmed.** It is a recollection, in none of the documents. The project's scorecard shows **−665.30 dBFS** for the finished waveform and **−900.56 dB** for the filter design alone; the latter is most likely what was remembered. Nothing below depends on it.

## 1. What the salvaged project did, tested against our analysis

A project whose public repository has since been deleted built reconstruction filters and measured them against exact test waveforms ("he" below is its author). What we have is 131 text fragments, 119 of them possibly paraphrased, and figures from a final scorecard; no code. All of it is second-hand (`the-salvaged-ladder.md`; examined, see [examination.md](examination.md)).

- **He built** a one-stage polyphase interpolator, a Kaiser-windowed sinc with its cutoff exactly at Nyquist, in binary64 for a Raspberry Pi 4. Then an exact one: samples and taps cut into 22-bit digits, each digit pair an ordinary floating-point dot product whose sum is proven to stay an exact integer. We rebuilt a small version; it is sound and bit-exact.
- **He measured a ladder**, and we rebuilt each rung:

| arithmetic | taps at ×16 | he reports | rebuilt here |
|---|---|---|---|
| binary64 | 19,777 | −327.5 dBFS, worst case | −327.6 for five tones, −318.9 at worst |
| 66 × 88-bit exact integers | 23,841 | −401.0, worst case | −404.0 at worst; −398.3 if the sign counts as a bit |
| 128-bit diagnostic | 48,417 | −745.0, worst case | −747.4 at worst; −741.1 if the sign counts |
| **the final scorecard** | **33,554,433** | **−665.30, rms of 1,647 signals** | **−664.8, same structure with 6,145 taps** |

- **The scorecard says where the error comes from:** design −900.56, taps −766.44, sums −733.92, input words −668.19, output words −668.44. The last two alone make the total. They fit samples held in two binary64 words, about 107 bits, and exclude binary128 (inferred).
- **From −330 to −665** is therefore twice the word per sample. A filter as deep as −900 dB needs only 54,000 taps at 98 % of Nyquist; the other 33.5 million move the band edge to 0.74 Hz below Nyquist, at 21.8 s of delay. The scorecard itself calls the filter "ceremonial".
- **It says nothing about a recording.** With dithered 24-bit samples his binary64 filter and a −990 dB one both read **−144.5 dB**, with 16-bit **−96.3** (−149.3 and −101.1 without dither). The input word sets the total here, as it does on his scorecard. He concludes, as we do, that binary64 is the right choice for playback.
- **His worst case for binary64 agrees with ours:** −327.5 against −327.6 dBFS in a direct sum; by FFT, topic 10 has −310 rms.

His other claims, tested at small scale ([`the-salvaged-ladder.md`](the-salvaged-ladder.md), sections in brackets):

| claim | our result |
|---|---|
| a Nyquist-centred sinc needs half the taps and copies the input samples | confirmed: 3,841 taps give −319 dB where 7,681 are needed with the stop band at Nyquist, and 3,841 give only −166 (§3) |
| β = 36.03125, banks good to −325 to −331 dB | confirmed: that one β, used at every length, fixes about −331; his shorter filters could reach −340 with their own β. Taps computed in 80 bits and rounded once reproduce −330.26 and −325.36 within 0.3 dB. Built in plain double they would stop at −252 to −298 (§7) |
| every partial sum of 22-bit digit products is exact | confirmed: 2,048 products fit by counting, about 4,096 taps per phase by his coefficient-column bound, which just covers the −990 dB case (§8) |
| 55 signed bits for the waveform, 72 for the steepest slope at −330 dB | consistent: 54 to 55, and 71 to 74 for features of 1 to 2 kHz (§5) |
| some thirty further figures (delays, processor load, code changes, SoX) | all consistent with theory or each other; a few not checkable (§12) |
| displacements are −e/x′, −e′/x″, −e″/x‴ | confirmed to 1 part in 10^12 or better (§5) |
| music: −65 dB full band, −320 dB limited to 20 kHz | explained: the error is the energy between the filter's edge and Nyquist, less 14 dB. Precision does not enter: at the same edge the −990 dB design gains 2.5 dB for three times the taps (§6) |
| Kaiser has less pre-echo than equiripple at equal ripple | confirmed in kind: 15 to 35 dB on a smooth pulse, 2 to 4 dB near the edge (§9) |

One question shows whether any such figure bears on audio: **"What does it read when the same input is rounded to 24 bits first?"** The questions that tell such experiments apart are in [`how-the-figure-arises.md`](how-the-figure-arises.md) §9. What bears on topics 02, 03, 05, 10 and 12 is collected in [`the-salvaged-ladder.md`](the-salvaged-ladder.md) §11, among it one correction for topic 02.

## 2. What the topic is

Every sum in a digital filter is rounded, and the size of that rounding is a floor below which the output is noise. Ordinary double precision puts the floor near −320 dB, far below any recording or DAC. Software can go further by using several machine words per number, or by using integers that are never rounded at all.
This topic explains how that is done, what it costs, which experiments can produce a number such as −990 dB, and whether an upsampling player gains from it. In short: the arithmetic is real and runs in real time; with 24-bit input the error against the original waveform stays at −144.5 dB with or without it; and the useful by-product is exact, reproducible computation.

## 3. The ten things to know

1. **−990 dB is 2^−164.4, about 50 decimal digits.** No standard format sits there. Binary64 ends near −319 dB, double-double −638, binary128 −680, triple-double −957, quad-double −1276. Numbers of 165 to 169 bits, the usual result of asking a library for "50 digits", do. These are worst cases for full-scale numbers: three words per sample read −993 dBFS rms on signals at −14 dBFS. → [`what-990-db-is.md`](what-990-db-is.md) §2
2. **Long filters barely move the floor.** An FFT convolution needs 165.4 to 165.9 bits for −990 dB at any practical length, a direct sum in index order up to 172; a *proven* −990 dB needs about 180. → [`what-990-db-is.md`](what-990-db-is.md) §4-5
3. **A plotted noise floor is lower than the error.** Triple-double arithmetic, −960 dB rms, shows −990.6 dB per bin in a 4,096-point spectrum. One result also has several honest figures: his reads −665.30 dBFS and −651.27 dB relative to the signal. → [`how-the-figure-arises.md`](how-the-figure-arises.md) §5
4. **Some −990 dB figures come from the test, not from the arithmetic.** Binary64 gives −980 dBFS in a null test if the signal is at −670; a round trip is perfect even for sample-and-hold, whose real error is −6 dB; `10·log10(1e-99)` is exactly −990. → [`how-the-figure-arises.md`](how-the-figure-arises.md) §3-6
5. **The input word decides, not the output word.** 24-bit TPDF words leave −144.5 dB against the waveform; judged only against the ideal interpolation of those words, every filter stops between −169 and −193, set by its band edge and not by its precision. A shaped 24-bit output, by contrast, can go below −990 in band. → [`how-the-figure-arises.md`](how-the-figure-arises.md) §2, §7
6. **A −990 dB filter needs 3.3 times the taps of a −310 dB one** at the same edge: 12,205 against 3,693 for 20 to 24.1 kHz at 705.6 kHz. → [`what-precision-buys-a-filter.md`](what-precision-buys-a-filter.md) §2
7. **Integers beat multiword floats here,** because samples are only 24 bits. 24-bit input times 3-limb taps: −1114 dB at 20 times the cost of a binary64 tap. Triple-double sums: −955 dB at 32 times. → [`integer-and-transform-arithmetic.md`](integer-and-transform-arithmetic.md) §1, [`costs.md`](costs.md) §1
8. **Exact −990 dB-class filtering can run in real time.** One GMP multiplication per phase gives a 12,337-tap ×16 filter, exact at 168 bits and correctly rounded, 2.7 to 3.5 times faster than real time for one channel on one quiet core; a seven-prime transform should reach about 25 (estimate). → [`integer-and-transform-arithmetic.md`](integer-and-transform-arithmetic.md) §5, §7
9. **Compilers undo this work silently.** With `-ffast-math` our quad-double kernel fell from −1299 to −310 dB without a warning. → [`extended-precision-algorithms.md`](extended-precision-algorithms.md) §7
10. **Extended precision has real uses in audio, all outside the signal path:** designing deep filters (double-precision design methods fail near 150-185 dB), references for tests, and integer phases in place of accumulating floats, which drift to −133 dB in an hour. → [`what-precision-buys-a-filter.md`](what-precision-buys-a-filter.md) §4

## 4. Settled, contested, open

**Settled.** The rounding floors of each format and their growth with length (theory, dsp-10's measurements and ours agree). Error-free transformations and their bounds. Binary64 suffices for the convolution of recorded audio. Exact convolution is affordable.

**Contested.** Whether 64- to 256-bit processing is audible, as some vendors suggest. We found no measurement that supports it, and with 24-bit input the source's own noise covers the difference by more than 150 dB. A shaped 24-bit *output* can hold a far lower floor in band (−1040 dBFS, confirmed by two programs and theory, at −39 dBFS rms of ultrasonic noise), so vendors' −500 to −800 dB figures are possible, but only a noise-free input would use it. Listening claims were not examined here.

**Open.** The number formats and band edge behind the scorecard, and whether any run read −990 dB (needs his files or his answer). The speed of a seven-prime convolver (not built). How often exact and binary64 convolution differ in our own 24-bit output after the shaper (not measured).

## 5. What this means for our chain, in order

1. Use topic 10's exact integer convolver as the reference in the engine's tests; consider it for playback only for its reproducibility.
2. Measure how many 24-bit output words change between binary64 and exact convolution. That is the honest size of the whole subject for us.
3. Design filters at 165 bits or more, round once, store the taps with a hash.
4. Use integer phase counters wherever a ratio or tone runs for long.
5. Spend taps on a later band edge, not on a deeper stop band. A −990 dB playback mode costs 3 times the taps and delay of a −310 dB one and gains nothing measurable.

Pass marks for each: [`what-it-means-for-our-chain.md`](what-it-means-for-our-chain.md) §3.

## 6. The deep docs

| file | contents | for whom |
|---|---|---|
| [the-salvaged-ladder.md](the-salvaged-ladder.md) | the fragments and the scorecard, every figure tested, the scorecard term by term, comparison with topics 02 and 10, **for other topics** | anyone who wants the evidence; readers of topics 02-05, 10, 12 |
| [how-the-figure-arises.md](how-the-figure-arises.md) | seven ways to print −990 dB, each run; what the remembered figure may be; the questions to ask | anyone judging a "−XXX dB" claim |
| [what-990-db-is.md](what-990-db-is.md) | the number, floors by format, growth with length, guaranteed against typical | test and reference authors |
| [extended-precision-algorithms.md](extended-precision-algorithms.md) | error-free transformations, expansions, compensated and exact sums, MPFR, what breaks them | implementers |
| [integer-and-transform-arithmetic.md](integer-and-transform-arithmetic.md) | carry chains, IFMA, exact digits, multi-prime transforms, Kronecker substitution | implementers of an exact convolver |
| [costs.md](costs.md) | measured and published speed of each arithmetic | anyone sizing one |
| [what-precision-buys-a-filter.md](what-precision-buys-a-filter.md) | the chain of floors, taps, where double is not enough | filter designers |
| [what-it-means-for-our-chain.md](what-it-means-for-our-chain.md) | exactness as the useful product; ranked experiments | whoever plans the host |
| [examination.md](examination.md) | what a second check found wrong, changed and could not settle | checkers |
| [sources.md](sources.md), [still to read](../still-to-read.md), `scripts/` | sources and read level; what could not be reached; every program with its output | checkers |

Evidence: "computed here" means a program in `scripts/` with its `.out` file. Statements about the salvaged project are a designer's claims read through second-hand fragments.
