# Source care: notes

Derivations, studies and dead ends behind [source-care.md](source-care.md). Scripts: [`host/engine/crates/dsp-source-care/design`](../../host/engine/crates/dsp-source-care/design). They run `target/release/examples/source_care`; `run_all.sh` repeats every study, `run_sweeps.sh` the sweeps of the constants. The test music is made from seeds by `corpus.py`: drums, bass, piano-like notes, strings, speech-like syllables, made at 176.4 kHz with content beyond 40 kHz, so that there is something to fold.

## The counter

**What is counted.** Not the converter, which cannot be seen, but its consequence: a sudden sound with energy right up to the edge. There folding shows, the ringing of a steep filter, and the splinters of clipping. It is also what a filter that is still open at the edge passes on into images. Does the count foretell a real difference? 30 files doubled in rate by a half-band filter, loudest image above 22.05 kHz (`detector_study.py predict`):

| Files | half-band filter | filter that closes early |
| --- | --- | --- |
| 15 with counts (48 to 164) | −42 to −79 dB | −135 dB or lower |
| 10 of the same music without counts | −69 to −126 dB | −135 dB or lower |
| 5 of slow strings, no counts from any converter | −106 to −137 dB | −137 dB |

**How it looks.** Complex band-passes of 384 taps at twice the edge frequency (8.7 ms) look every 32 samples: one just below the edge (21.62 to 22.04 kHz), one well below (17.4 to 19.6 kHz, which every converter passes), and for an edge inside the file one just above. With 384 taps the edge band is 100 dB deaf below 21.25 kHz. The power is compared with its mean over the 70 ms before, so steady sounds cancel out.

**The limits.** `sweep.py` rebuilds the program with one constant changed. *Hits*: six 40 s tracks through a half-band converter. *Clean*: the same through two converters that leave the top empty. *Noise*: twelve minutes of white, violet and 16-bit noise. *Bright*: 158 bursts of noise flat to 44 kHz, the hardest case there is, through a converter that closes from 20 to 22 kHz.

| Constant | tried, **chosen** | hits | clean | noise | bright |
| --- | --- | --- | --- | --- | --- |
| rise over the 70 ms before, dB | 8 | 723 | 0 | 849 | 10 |
| | 10 | 552 | 0 | 28 | 10 |
| | **12** | 460 | 0 | 1 | 10 |
| | 14 | 397 | 0 | 0 | 10 |
| | 18 | 345 | 0 | 0 | 10 |
| band just below the edge (centre, half-width in parts of the edge) | 0.980, 0.0195 | 476 | 303 | 0 | 157 |
| | **0.990, 0.0095** | 460 | 0 | 1 | 10 |
| | 0.993, 0.0065 | 448 | 0 | 4 | 0 |
| level under the sound's peak, dB | −90 | 491 | 0 | 1 | 34 |
| | **−80** | 460 | 0 | 1 | 10 |
| | −70 | 423 | 0 | 1 | 1 |
| top against the band well below, dB | −26 / **−20** / −14 | 460 | 0 | 1 | 34 / 10 / 5 |
| floor, dBFS | −115 / **−105** / −95 | 460 / 460 / 476 | 0 | 1 / 1 / 0 | 10 |

The rise matters most: under 12 dB steady noise begins to count, over it soft cymbals are lost. The floor stands 6 dB over what 16-bit dither leaves in this band (−111 dBFS). An incident lasts until the level is within 6 dB of what it was before, or 0.3 s, so one cymbal is one count.

**Hits and false alarms.** Counts per 40 s track, three tracks each:

| Music | five converters that fold | steep, full to 21.5 kHz, folds nothing | three that leave the top empty |
| --- | --- | --- | --- |
| rock | 145 to 162 | 154 to 166 | 0 |
| electronic | 134 to 154 | 134 to 152 | 0 |
| jazz | 75 to 110 | 63 to 93 | 0 |
| piano | 37 to 121 | 23 to 49 | 0 |
| speech | 34 to 51 | 36 to 49 | 0 |
| strings | 0 | 0 | 0 |

A steep mastering filter that folds nothing counts too: its full band also makes images. The class tells the two apart, by the notch. What happens to the counts afterwards:

| Then | rock, electronic, jazz, piano, strings, speech |
| --- | --- |
| clean converter, 16 bits, plain or shaped dither | 0, 0, 0, 0, 0, 0 |
| clean, clipped by 3 dB / by 6 dB | 35, 26, 97, 53, 45, 49 / 82, 80, 273, 223, 332, 170 |
| clean, soft-clipped by 6 dB | 67, 69, 181, 2, 0, 1 |
| clean, limited by 6 dB with look-ahead | 0, 0, 0, 0, 0, 0 |
| clean, MP3 at 128 or 320 kbit/s, Vorbis | 0, 0, 0, 0, 0, 0 |
| clean, AAC at 256 kbit/s (ffmpeg's encoder) | 6, 8, 1, 0, 0, 1 |
| folding, 16 bits | 154, 144, 98, 54, 0, 36 |
| folding, then MP3 | 0, 0, 0, 0, 0, 0 |
| folding, then AAC | 152, 143, 94, 57, 0, 33 |
| folding, then doubled in rate | 132, 135, 82, 11, 0, 35 |

**Higher rates.** The counter watches half the file's rate and the lower edges of both families. At an inner edge the band above must be 20 dB emptier, else the music simply goes on. So it finds old faults in upsampled files. A file at 88.2 kHz with real content is counted at 44.1 kHz in the same way. Such an edge lies above 20 kHz; the report names it.

A gentle upsampler leaves images of a 44.1 kHz file up to 24 kHz, so 48 kHz is named as the origin only if the band is still full just under 24 kHz.

**A second detector, left out.** It took one spectrum per 93 ms and flagged any window with energy or a line in the top 7 %. Checked on 20 s each of our own signals, against the one above:

| | the counter | the window detector, of 429 |
| --- | --- | --- |
| drums, half-band converter | 41 | 209 |
| dull cymbals, half-band converter | 38 | 1, no advice |
| plucked strings, half-band converter | 36 | 0, no advice |
| the same three, clean converter | 0 | 0 |
| a quiet steady tone at 21 kHz | 0 | 428 |
| a synthesizer's saw, a square wave | 0, 1 | 428, 428 |

It misses soft music and calls every steady high tone a fault. What it does better: a steady whistle that folded down is seen. That one cannot be told from a real tone, `cos(2π(fs − f)n/fs)` equals `cos(2πfn/fs)`, so we leave it to the spectrogram.

**Notch and noise.** Steady noise at the top fills any notch. So "Open" is said only if the counter also passed ten, else "Unknown"; without this rule a clean, quiet 16-bit recording was called Open.

## Clean-up filters

- **18.4 kHz.** The first frequency on which something folds is 18.52 kHz for a stop band at 0.58 of 44.1 kHz (CS5381) and 18.40 kHz for 0.5827 (AK5397). Closed at 18.2 kHz the filter would ring twice as long and gain nothing on those.
- **150 dB.** Kaiser's formula falls a few dB short at these lengths. Designed for 150 dB the worst of all reached −141; designed for 160 every one reaches −150, below the noise of 24 bits.
- **The soft ones** must not ring and not dull the treble. A pure Gaussian centred at 30 kHz loses 2.7 dB at 20 kHz, a sharp filter rings for 2 ms. So it is an ideal low-pass blurred by a Gaussian of standard deviation (centre − 20 kHz) / 2.273: 0.1 dB is lost at 20 kHz, a step overshoots by 5 to 8 %. `soft40` at 88.2 kHz has little room and is only 3.9 dB down at the end.
- **The slopes** come from a second version that read "slow" differently: flat far beyond 20 kHz, then really closed. Radius 6.5 rates per width with a Kaiser window of beta 20 gives −189 dB; 5 and 16 gave −133, 4 and 12 −118. Both readings are useful, so both are here.
- **The sharp ones of the second version** were 6 dB down at 20 kHz itself and at 48 kHz for "2x". Ours are flat to those points. The rest is a tie.
- **"At 2x of the base rate"** cannot mean a cut at 88.2 kHz: it would do nothing on a 176.4 kHz file. We read it as "what a file at twice the base rate can hold".
- **Minimum phase** comes from the cepstrum. The transform is 64 times the filter's length; 4 times costs 13 dB of stop band, 16 is enough. At DSD rates a filter made at 352.8 kHz is spread out with zeros and a short second one removes the images.

## Clean edges

A windowed sinc, middle at 19.35 kHz for a CD (31.9 kHz at 88.2 kHz, in proportion above), 80 samples to each side (40). The Kaiser windows of beta 30 and 22 are the choice; a third, Gaussian, came out like `bell-clean` and was left out. Attenuation of a tone at 21.6 / 20.6 / 19.6 / 18.6 kHz, against what the Sautium atlas measured for the filters of this purpose:

| | ours | published |
| --- | --- | --- |
| round | −147 / −48 / −10.4 / −0.52 dB | −124 / −36 / −8.2 / −0.9 |
| tight | −210 / −64 / −11.3 / −0.28 | −174 or less / −56 / −9.9 / −0.2 |

A folded tone at 21.6 kHz in a CD that was doubled in rate: −0.15 dB with the plain design, −212 dB with the edge set by the scan. (The first design moved its edge lower by itself when more than half of all windows had counts. With the counter used here that measure does not exist; we dropped it.)

## Declipping

**Finding.** Three or more samples equal within two steps of 16 bits, entered or left by a jump of sixteen steps or more, at 0.7 of the loudest so far or higher. A smooth top cannot look so: within a tolerance *s* of its highest point a parabola has its next sample at most 4 *s* lower, and the rule asks for 8. After three such runs the level is believed to be a ceiling, and single samples on it count as well. Flats over 2.9 ms and jumps from one extreme to the other are left alone: square waves.

**Rebuilding.** Error on the cut samples, dB, 4 s of each kind, 3 / 6 dB over (`declip_study.py`):

| | before | prediction, order 32 | order 64 | A-SPADE |
| --- | --- | --- | --- | --- |
| rock | −17.8 / −14.3 | −19.1 / −16.6 | −19.7 / −16.5 | −19.9 / −18.3 |
| electronic | −18.6 / −13.3 | −18.8 / −13.8 | −18.9 / −14.1 | −20.9 / −17.6 |
| jazz | −19.0 / −15.0 | −28.9 / −20.5 | −27.1 / −20.5 | −28.3 / −23.0 |
| piano | −18.2 / −15.8 | −28.3 / −23.8 | −30.4 / −26.8 | −30.4 / −26.5 |
| strings | −18.4 / −14.5 | −27.9 / −21.3 | −29.5 / −21.0 | −28.9 / −25.7 |
| speech | −17.2 / −11.5 | −28.9 / −16.6 | −27.5 / −15.2 | −25.4 / −13.7 |

[A-SPADE](https://arxiv.org/abs/1506.01830), a sparse method, is 2 to 4 dB better on heavy clipping of busy music and takes 4 to 50 times as long. For an offline tool it would be the next thing to build. A rebuilt value below the ceiling is put on it and the others are solved again; no peak goes over twice the ceiling.

| Constant | tried, **chosen** | gain at +3 dB | at +6 dB | false finds in 12 clean tracks |
| --- | --- | --- | --- | --- |
| equal samples in a run | 2, **3**, 4 | 5.7, **8.4**, 7.5 | 4.8, **5.4**, 5.3 | 137, **0**, 0 |
| jump, in tolerances | 4, **8**, 16 | 8.4 | 5.4 | 3, **0**, 0 |
| runs that prove a ceiling | 1, **3**, 6 | 8.7, **8.4**, 6.0 | 5.4, **5.4**, 5.3 | 0 |
| frame, samples | 1024, **2048**, 4096 | 8.2, **8.4**, 8.6 | 5.2, **5.4**, 5.5 | 0 |
| rounds | 1, 2, **3**, 5 | 6.4, 8.4, **8.4**, 8.4 | 4.8, 5.3, **5.4**, 5.4 | 0 |

**Not always better.** In 60 studied cases it was never worse. In sixteen of our own later ones two, the same music with and without dither, came out 0.2 dB worse: 263 samples cut in 20 s, at drum-like hits that no prediction follows.

**A second method, left out.** It fitted one sine wave through the neighbours of gaps of 16 samples at most. On a pure tone of 1 kHz it won 27 dB, on mixtures 0.01 to 0.3 dB, and on our eight files between 0 and 0.4.

**A limiter whose curve is known** can be undone exactly (error under 10⁻¹²): knee, ceiling, release. Nobody knows these for a finished master, so it was left out. The same for a converter whose distortion was measured: a cubic can be inverted within 10⁻¹⁴, if you have the converter on your bench.

## Limited masters

A limiter turns the level down smoothly. What it leaves is a crowd: many stretches of 10 ms whose peak lies within 0.1 dB of one level, few just below. If peaks thin out at a steady rate per dB, those that went over the ceiling exceeded it by one over that rate on average. `PeakLift` raises 64 samples on either side of each such peak by 0.7 of that, 2 dB at most. With the full average two of 18 cases got worse.

**The trap.** A drum machine and a steady tone also put all peaks at one level. There every peak is the same; a limiter presses *different* ones to it. So the sample 0.73 ms before the peak must vary relative to the peak: 0.2 to 0.3 in limited music, 0.002 or less in loops; the limit is 0.1. Its sign is left out: the upper and lower peaks of a saw differ in nothing else, and with it a saw was called limited. A slow sweep still is.

## Edge repair

**What cannot be done.** The best linear correction for a converter that is known *exactly* comes 0.5 to 1.6 dB nearer to the true top octave than doing nothing (`repair_study.py bound`). Folded and true sound share their frequencies. "Correction" is removal.

**What is done.** At each incident the band above 19 kHz is closed, fully from 21.2 kHz, for 8 ms on either side with slopes of 4 ms: longer than the ringing of the steepest converter studied. Energy above 21.2 kHz falls by 45 to 108 dB there; 1.6 to 63 % of all samples change, the others stay bit for bit; what goes is 33 to 87 dB below the music. By distance to an ideal recording the top is *worse* after it, for instance −5.7 instead of −17.5 dB. A steep filter that folds nothing would lose music for nothing, so `Report::folded_edge` proposes the repair only without the notch.

## Levels and displays

- Loudness is kept in steps of 10 ms. With 100 ms, the coarsest the gates need, two EBU cases (13, 14) read up to 0.46 dB low. The statistics sit in steps of 0.01 LU, so memory is fixed and an album is the sum of its tracks. A second implementation agreed within 0.0002 LU on six files.
- True peak: 64 taps, four points a sample, then uphill on a grid of 64. A plain grid of four may read 0.7 dB low at the edge. A second implementation, a plain grid of eight, was within 0.002 dB on music and 0.09 dB on white noise, where the edges of the two filters differ.
- "True peak RMS" is in public descriptions without a definition. Ours is the RMS of the loudest 50 ms.
- Meters: hold 1.5 s, then 20 dB in 1.7 s; RMS over 0.3 s. Spectrogram: 4096 samples at the base rate, a column every quarter. Black is 10 dB under the rounding noise of the word length in one bin.
- "Empty" needs a fall of 20 dB within 1 kHz; with a looser limit an MP3 of quiet piano was called Clean.

## Safety

NaN, infinity and anything over +120 dBFS is read as silence before it reaches a filter. One absurd sample spoils a whole transform block: 10⁶ leaves errors of about 10⁻¹⁰ on its neighbours, 10³⁰⁰ would wipe them out. Nothing allocates while music runs; the scan's memory does not grow. Tests check both, and any block sizes, a clean reset and recovery.

## Open questions

- Everything here was tuned on made music. The counter's rule of ten first.
- For an upsampled file the notch at the old edge is not examined; there edge repair must be asked for by hand.
- The analysis knows nothing of DSD. Convert first.
- Loudness knows 5.0 and 5.1; other layouts count every channel as a front one.
- The manual says there is no harm in a filter that closes early for files that do not need it (p. 8). Measured, it takes 1 to 2 kHz off the top of a clean file.
- Patents we came across, no legal search: US 6,337,645 (Pflaumer, priority 1999) on filters near half the rate, more than 20 years old.
