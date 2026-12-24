# Tone: notes

Derivations, measurements and dead ends behind [tone.md](tone.md). Scripts are in [`host/engine/crates/dsp-tone/design`](../../host/engine/crates/dsp-tone/design); those that need the program use `target/release/examples/tone`.

## Sections that follow the analog curve

**The problem.** The usual design, the bilinear transform, squeezes the whole analog frequency axis into the band below half the sampling rate. Near the top the curve is wrong by decibels. Published remedies with one section per band reach 0.2 to 0.8 dB.

**The core.** A band has at most two poles and two zeros. Each root s of the analog curve goes to e^(sT). All the sharp features sit in the roots, so what is still missing is smooth.

**The fitted section (`analog`).** One more section per band supplies the rest:

    |analog|² / |core|²  ≈  (1 + p0 x + p1 x²) / (1 + p2 x + p3 x²),   x = sin²(ω/2)

This can always be turned back into a stable minimum-phase section if both polynomials stay positive. The fit is least squares, repeated four times with new weights. What was tried ([`section_variants.py`](../../host/engine/crates/dsp-tone/design/section_variants.py); 16,500 random bands at 11 rates, and bands placed between 20 and 40 kHz at 44.1 kHz; largest error in dB):

| Variant | to 20 kHz | bands at 20 to 40 kHz |
| --- | --- | --- |
| **as shipped** | **0.025** | **0.069** |
| a root is mapped up to 0.9 of half the rate only / 1.0 only / 1.15 only | 0.145 / 0.064 / 0.025 | 73 / 0.14 / 21 |
| one guard weight (0.03) / two (0.03, 0.15) / no guard points | 0.027 / 0.025 / 0.43 | 18 / 0.20 / 18 |
| 2 rounds / 12 rounds instead of 4 | 0.026 / 0.025 | 0.42 / 0.069 |
| 32 points instead of 64 | 0.023 | 0.10 |
| fit up to 0.48 / 0.5 of the rate instead of 0.4535 (peak at 10 kHz, Q 0.7) | 0.0045 / 0.017 instead of 0.0014 | |

So three limits for the roots and three guard weights are tried and the best fit is kept; a fit within 0.01 dB ends the search. Eight guard points between 20 kHz and half the rate keep the fit sane there. It ends at 20 kHz for a 44.1 kHz rate because fitting further costs accuracy below 20 kHz. A real root that decays by e^−30 within a sample is left out. Below 10⁻⁵ dB there is no second section, which is so for most bass bands.

**Where it fails.** A harder sweep, 60,000 random bands at 44.1 kHz with Q up to 10 and gains up to 18 dB: 118 are off by more than 0.01 dB, 44 by more than 0.03. All of the worst are shelves at 15 to 20 kHz with a Q of 2 to 8, off by up to 0.21 dB at 20 kHz. Above 20 kHz the error reaches 1.8 dB.

**The one filter (`exact`).** Here all roots are mapped, wherever they lie. The missing curve is known in closed form, root by root: |1 − e^(s−jω)| / |s − jω|. So no two nearly equal curves are divided. The logarithms of all bands are added, turned into one minimum-phase filter by the cepstrum (4096 points), cut to N taps with half a cosine over the last quarter, and scaled to 1 at 0 Hz. [`remainder_length.py`](../../host/engine/crates/dsp-tone/design/remainder_length.py), 90 bands:

| Taps | to 20 kHz, dB | to 22.05 kHz, dB |
| --- | --- | --- |
| 0 | 8.8 | 9.1 |
| 64 | 0.0086 | 0.18 |
| 128 | 0.0003 | 0.085 |
| **192** | **0.00007** | **0.056** |
| 384 | 0.000005 | 0.028 |

A digital filter has no slope at half its rate and an analog one does, so the last corner never fits. A grid of 16,384 points changed the result by less than 0.00000006 dB.

Both, 3000 random bands per rate (Q 0.3 to 10, ±18 dB), largest error to 20 kHz, median / 99 of 100 / worst:

| Rate | `analog` | `exact` |
| --- | --- | --- |
| 44.1 kHz | 8·10⁻⁵ / 0.007 / 0.19 | 2·10⁻⁷ / 2·10⁻⁵ / 1·10⁻⁴ |
| 48 kHz | 7·10⁻⁵ / 0.006 / 0.025 | 1·10⁻⁸ / 2·10⁻⁶ / 2·10⁻⁵ |
| 96 kHz | 1·10⁻⁵ / 0.005 / 0.006 | 2·10⁻¹⁰ / 3·10⁻⁸ / 3·10⁻⁸ |
| 705.6 kHz | 2·10⁻⁸ / 0.0004 / 0.0004 | 4·10⁻¹³ / 2·10⁻⁹ / 2·10⁻⁹ |

**All-pass.** It has no level to match, only phase, and one section cannot follow the analog phase far up. The bilinear form is exact in phase at its frequency; dividing Q by ω/sin ω also makes its group delay exact there. What remains to 20 kHz at 44.1 kHz, Q 0.707: 0.5° for 80 Hz, 6.4° for 1 kHz, 49° for 8 kHz; at 705.6 kHz 0.02° for 1 kHz and 0.12° for 8 kHz. [`allpass_and_numerics.py`](../../host/engine/crates/dsp-tone/design/allpass_and_numerics.py).

**RIAA.** Largest error 20 Hz to 20 kHz: 0.004 dB at 44.1 kHz, 0.003 at 192 kHz, 0.0002 at 768 kHz. The advice to equalise vinyl at 192 kHz or more is right for a plain bilinear design (13.5 dB off at 44.1 kHz), not in general.

**The running form.** Delta form, rounding noise against 32-digit arithmetic, 20 Hz, Q 8, +12 dB: −296 dBFS at 44.1 kHz, −280 at 768 kHz, −276 at 49.152 MHz. The usual direct form: −231, −199, −179. We also built the state-variable form of A. Simper ([PDF](https://www.cytomic.com/files/dsp/SvfLinearTrapOptimised.pdf), 2011). Its noise is as low and it stands being retuned at every sample, but it costs nearly twice as much (55 against 29 ns for ten bands). Left out, because here nothing is retuned that way.

## The matrix and its headroom

Order: pipes, cross-feed, loudness; then levels, distances and corrections. The first three can also run at the source rate, the others belong at the output rate.

**In step.** Every pipe gets the delay of the slowest one, so a linear-phase filter in one channel does not shift it against another. Delays the user asked for are not evened out. Switching the filters off keeps routing, gain and delay.

**Where the loudest tone is looked for.** At every frequency: for each output, the sum over the inputs of the size of the summed pipes. Looked at are

1. the frequency of every resonance, so that no band is too narrow to be found;
2. without long filters, a grid of 48 points per octave from 0.5 Hz, narrowed in around every maximum within 3 dB of the highest. A plain grid of 24 per octave misses up to 1.2 dB of a peak with Q 10 and +12 dB;
3. with a filter of more than 4096 taps, every bin of a transform of twice its length. A room response has peaks a few hertz wide everywhere;
4. 0 Hz and half the rate.

Cross-feed adds the most it can gain for any phase between the channels: nothing for the known kind, 0.6 to 0.9 dB for `middle=kept`. All outputs are turned down alike, so the balance stays. Below 0.001 dB nothing is touched, and a plain copy stays a copy bit for bit. More than 60 dB is refused: it is a typing error.

**What the trim does not promise.** It is for steady tones. A signal made on purpose can reach the sum of all |taps|, some decibels more; music comes nowhere near either. The limiter behind it is there for the rest.

**The bypass trap.** `gain 12dB` in front of a filter that lowers everything by 12 dB is a valid setup. Switch the filters off for a comparison and the bare gain is 12 dB over. So while they are off, that much more is taken off.

## FIR filters and the limit on pre-ringing

The level comes straight from the sections, so nothing is approximated. The phase of a minimum-phase section is known in closed form; taking it all away gives linear phase.

**The soft limit.** Pre-ringing lasts as long as the filter's own ringing. A narrow bass filter rings early for a long time, a broad treble filter hardly at all, and both sit in one chain. So the phase is transformed to a time axis (the odd part of the complex cepstrum), where a feature that rings for t seconds lies near t. A window keeps the part below the limit; only that part becomes linear, the rest stays minimum phase. The level cannot change. Three windows on seven filters with limits of 1, 5 and 20 ms ([`prering_study.py`](../../host/engine/crates/dsp-tone/design/prering_study.py)), energy earlier than the limit, worst case: raised cosine from 0 on −59.7 dB (used; typically −70 to −145), flat for the first half −47.2 dB, flat for the first 90 % −43.5 dB. A strong limit, not a wall.

**The strict limit.** The bands become linear one after the other as long as what would sound before the limit, all of them together, is less than 10⁻⁴ of the main tap (0.0009 dB at most at any frequency). A band that does not fit stays minimum phase. Then the rest is cut off.

The four bands of the example in [tone.md](tone.md), 44.1 kHz:

| | Taps | Before the main tap | Energy earlier than 5 ms | Group delay at 45 / 120 / 2500 Hz, ms | Off by, dB |
| --- | --- | --- | --- | --- | --- |
| `fir=minimum` | 12,888 | 0 | none | −27.4 / 2.7 / −0.04 | 0.00002 |
| `fir=linear` | 44,977 | 510 ms | −37 dB | 0 / 0 / 0 | 0.00002 |
| `prering=5ms` | 13,380 | 11 ms | −82 dB | −27.3 / 2.5 / 0 | 0.00002 |
| `prering=5ms strict=yes` | 12,964 | 1.8 ms | none | as minimum in the bass, 0 above | 0.00002 |
| linear, cut at 5 ms | 441 | 5 ms | none | 0 / 0 / 0 | **7.1** |

The last row is what "limit the length" means without further thought.

**Lengths.** The transform covers 23 time constants of the slowest pole on either side (a fall to 10⁻¹⁰), twice that where the largest transform, 2²³, allows. Ends that hold less than 3·10⁻⁸ of the absolute sum are cut. A filter that needs more is refused with a message. The longest tried, 20 Hz, Q 10, +6 dB at 768 kHz: 5.2 million taps, 1.7 s, 0.8 GB.

**A linear-phase notch** cannot be exact: its level has a sharp corner at the bottom, and such a curve needs an endless filter. 1.4 % beside the notch it is off by 0.015 dB at 44.1 kHz. Use `phase=minimum` for notches; 50 Hz at Q 10 would ring 320 ms ahead (above −100 dB).

**Bands or one filter?** For ten bands one filter costs about a quarter at 44.1 kHz and half at 705.6 kHz. It depends on how low and narrow the bands are, not only on their number.

## Moving an impulse response

The spectrum is cut or extended. The bins stay on the same frequencies, so nothing is interpolated.

**`gentle`.** Going up with `expand`, the level and the delay are read between 0.88 and 0.98 of the old edge; below that the curve may still slope, above it many files fall off. A pulse with that level and delay takes over between 0.93 and 1, nudged in time so that both meet in phase. At the new top the last 7 % are led to a real value without a slope, which every sampled filter has there: phase first, then level. Doing both at once left a dip of 4.5 dB just below the edge when the delay was not a whole number of samples.

**`sharp`.** Nothing is bent below the old edge. `expand` goes on from the value at the very last bin with the delay of the largest tap. The phase left at the new top is turned away over the last few bins. Before and after the response there is a guard of 512 samples of the slower rate that fades by the integral of t⁶(1−t)⁶. A guard of 256 samples with half a cosine over its last quarter left −74 dB above 23.5 kHz (44.1 to 48 kHz); this one −171 dB.

An invented room (6000 samples of decaying noise), error re the main tap:

| | Error to 92 % of the edge | At the edge | Above it, cut | Energy before time zero, cut / `expand` |
| --- | --- | --- | --- | --- |
| `gentle` | −121 to −134 dB | bent | −117 dB and less | −60 / −40 to −66 dB |
| `sharp` | −189 to −196 dB | −16 dB with `expand` | −51 dB, 1 % above | −36 / −33 to −46 dB |

`sharp` with `expand` stands and falls with one value, the last bin. A file made with a DAC's or a resampler's filter is almost silent there, and everything above then stays almost silent. That is why `gentle` is the default.

**Timing between channels** is kept: their phase difference is right within 10⁻⁶ radian to 20 kHz.

## Filter files

Read are Room EQ Wizard's "Generic" export, AutoEq, and the names of Equalizer APO. Where the public descriptions are silent:

- `LSC 10.8 dB`, a slope in dB per octave: S = slope / 12. A second-order shelf falls by 12 dB per octave at most, and the cookbook calls its steepest shelf without overshoot S = 1.
- `LS 6dB`, `LS 12dB`: hardware types without a public definition. Refused, with the advice to export as "Generic".
- A notch without Q: 30, and a note to the user.
- `1,928` can mean 1.928 or 1928. Refused.
- AutoEq fits its bands with bilinear sections. On the analog curve they differ in the top octave at 44.1 and 48 kHz. Neither is wrong: `curve=bilinear` gives AutoEq's.

## Delays

Rounding to whole samples shifts by half a sample at most: 11 µs at 44.1 kHz, 1.42 µs at 352.8 kHz. Up to 1.5 µs (0.5 mm of air) is left as it is, so from 352.8 kHz up every delay is a pure copy. Below, a windowed sinc of 97 taps does the rest, flat within 0.003 dB to 20 kHz. For native DSD whole bits are moved, never changed (`delay::DsdDelay`); the pattern before the music is 0x69.

## Loudness

**The default.** What is missing from music mixed at 80 phon and played softer is nearly proportional to the drop in level (at 20 Hz 5.3, 10.5, 15.7, 20.9 dB for 10 to 40 dB). So the gain of the shelves follows the volume on a straight line in dB; frequency and Q stand still. Low shelf 110 Hz, Q 0.4, +22 dB; high shelf 10 kHz, Q 0.7, +6 dB; full at −50 dB, none at −10 dB. Error against ISO 226, 20 Hz to 12.5 kHz: 0.27, 0.53, 0.77, 1.03 dB rms at 10, 20, 30, 40 dB down, 2.0 dB at worst. Mixing in one fixed shelf instead of designing a new one bent the curve by up to 3.1 dB.

**No clicks.** A new volume designs new sections (about 30 µs each) and fades over to them in 50 ms, longer than their own response; the new ones start from the state of the old. A 50 Hz tone with the knob turned from −10 to −50 dB in 0.13 s leaves this above 1 kHz: straight fade −60 dBFS, cubic −99, quintic −131 (used).

Tried and left out: retuning one filter at every sample for 10 ms. For a jump of 40 dB it left −24 to −26 dB re the tone above 1 kHz; the fade between two filters left −87 dB.

**The trap when the volume rises.** The boost of a low volume needs 50 ms to leave, 100 ms if another change was under way. The volume may not get ahead of it. At every moment the filters that play belong to a volume V: boost + V is below full scale for V and everything softer. `safe_volume_db()` gives this V, and the louder of both while a fade runs. A 30 Hz tone at full scale, −50 dB to 0 dB at once: loudest moment +18.7 dBFS without the rule, 0.00 with it. A setup whose boost at `from` is larger than the volume there takes away is refused. Boost and volume both run in straight lines, so checking the two ends is enough.

## Cross-feed

**The known kind.** Relations, corner frequencies and presets are those of libbs2b, taken as analog corners and carried over by the sections above, so the curve is the same at every rate within 0.005 dB below 20 kHz. libbs2b itself [falls back to its 44.1 kHz coefficients above 384 kHz](../research/dsp/11-level-headroom-eq-convolution/crossfeed-matrix-bass-management.md) without a word.

**`middle=kept`.** Let D = left − right and LP a first-order low-pass. The left ear gets left − x·LP(D), the right one right + x·LP(D). For equal channels D is 0 and nothing happens, exactly. For one side alone the ratio of the ears in the bass is x / (1 − x); asked for r, x = r / (1 + r). The sum of both ears never changes. The price: with the channels in quadrature a tone can gain up to 0.9 dB, and one-sided sounds keep their treble in full, where the known kind lowers it by 1.8 dB.

## Correction of a measurement

Steps: mean of the points in 96 cells per octave; smoothing by a local straight-line fit, which bends neither slopes nor ends; minus the target; level matched around 1 kHz, so that the loudness stays; limits on boost and cut; back to 0 dB within the octave above the band. Defaults: 20 Hz to 20 kHz, +6 and −12 dB, 1/12 octave.

`measured` also undoes the measured phase; delay and polarity are taken out first, since they are not errors.

Checked with two invented converters, the second one independently in Python ([`correction_check.py`](../../host/engine/crates/dsp-tone/design/correction_check.py)): 2.03 dB of error became 0.003 dB with fine smoothing, 0.03 dB with the default (which rounds off the 1.5 dB resonance a little), 0.3 dB at a third of an octave. With `phase=measured` the phase is a pure delay within 0.02°.

A second method, a bounded inverse through the measured points without smoothing, left the same error on a device with a 14 dB dip (1.2 dB rms, all of it the boost limit at work), with and without ±1 dB of noise. It is `smooth=0`.

The transform holds eight periods of the lowest frequency. With `linear` and `measured` half of them lie before time zero, and ends that hold less than 3·10⁻⁵ of the absolute sum are cut.

`minimum` starts at time zero. The curve has corners (the end of the corrected band, a limit that sets in), and corners ring softly for longer than the transform holds, so the end wraps around to the front. An earlier version kept this as 251,788 taps "before time zero" at 705.6 kHz, all below −163 dB, and with them 0.36 s of delay. Now it counts as what it is, the end, and 10⁻⁴ of the absolute sum is cut there. Example: a room with peaks of +9 dB at 43 Hz and +6 dB at 71 Hz and a dip of 18 dB at 98 Hz, corrected from 20 to 300 Hz without boost, 705.6 kHz:

| | Taps | Before time zero | Off the wanted curve |
| --- | --- | --- | --- |
| before | 512,855 | 251,788 | 0.026 dB |
| **now** | 262,070 | 0 | 0.026 dB |
| transform four times as long | 833,387 | 0 | 0.004 dB |

The highest gain, from which the trim comes, is read from a transform of four times the filter's length. Twice the length missed 0.025 dB of a narrow peak in this example.

## Safety while running

- Samples that are not a number, infinite or above 10⁶ (+120 dBFS) become silence on entry.
- States smaller than 10⁻²⁰⁰ are set to zero, or they would fade into numbers that many processors handle slowly. States above 10²⁰⁰ are cleared. Every 64 samples from the reset, so block sizes do not matter.
- Raw coefficients: stable on paper is not enough. A pole at 1 − 10⁻¹³ passes the test and rings for months. Refused are sections that need more than 2²² samples per factor e (95 s at 44.1 kHz, 5.5 s at 768 kHz).
- `register` reads all files of a setup once and builds every stream from that copy. Read again at each stream, an edited file would act at the next track: a removed 9 dB boost gives back its 9 dB of trim at the volume of the moment, without a word.
- Filters on and off: a fade of 10 ms. A tone shows no larger step between samples than without the switch.
- Nothing allocates while music runs, on a change of volume or on a reset (a test counts).
- The same setup gives the same filters bit for bit: the design uses the transform without vector instructions.

## Speed

Long filters run in [`dsp-convolver`](resampling.md) with blocks of at most 0.2 s, because what the user switches is heard that much later. Table: [tone.md](tone.md#cost).

Before that we had a convolver without any wait of its own: 64 taps directly, then blocks of 64, 512, 4096 and 8192. It took 59 ns per sample for 65,536 taps and 150 for 524,288, with single calls of 1.5 ms. A host that must answer at once finds that in [the adjustable convolver](convolver.md) as graded blocks.

## Open questions

- Two setups cannot be faded into each other while music plays; a new one counts from the next stream.
- `trim=auto` turns everything down for one narrow peak. The alternative is `trim=off` with a limiter behind it, which then works at that peak only.
- US patents 4,490,843 (Bose, 1984) and 9,391,579 (DTS, 2016) concern loudness controls that follow the *music*. This one follows the volume knob. We made no legal search.
