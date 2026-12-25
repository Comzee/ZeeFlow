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

Round and tight are a windowed sinc, middle at 19.35 kHz for a CD (31.9 kHz at 88.2 kHz, in proportion above), 80 samples to each side (40). The Kaiser windows of beta 30 and 22 are the choice; a third, Gaussian, came out like `bell-clean` and was left out. Attenuation of a tone at 21.6 / 20.6 / 19.6 / 18.6 kHz, against what the Sautium atlas measured for the filters of this purpose:

| | ours | published |
| --- | --- | --- |
| round | −147 / −48 / −10.4 / −0.52 dB | −124 / −36 / −8.2 / −0.9 |
| tight | −210 / −64 / −11.3 / −0.28 | −174 or less / −56 / −9.9 / −0.2 |

A folded tone at 21.6 kHz in a CD that was doubled in rate: −0.15 dB with the plain design, −212 dB with the edge set by the scan. (The first design moved its edge lower by itself when more than half of all windows had counts. With the counter used here that measure does not exist; we dropped it.)

## Three measured falls

At 44.1 kHz, a common −6 dB point near 19.4 kHz tells little about the sound either side. Two filters can leave the same −36 dB at 20.6 kHz yet differ by 37 dB at 21.6 kHz. The following figures are our responses to the folded tones in the [Sautium atlas](https://sautium.net/hqplayer/atlas/adc-residues/).

| Filter | 21.6 / 20.6 / 19.6 / 18.6 kHz, dB | 18 / 19 / 20 kHz, dB | Length above −100 dB |
| --- | --- | --- | --- |
| bell | −86.92 / −35.66 / −8.79 / −0.69 | −0.054 / −2.33 / −16.84 | 2.04 ms |
| wide | −123.80 / −35.72 / −8.21 / −0.86 | −0.04 / −2.77 / −15.06 | 2.55 ms |
| steep | −196.79 / −56.33 / −9.85 / −0.23 | 0.00 / −1.61 / −22.21 | 2.51 ms |

**Centres.** Fit a symmetric fall to the published levels and crossings. A sinc at frequency c has a step there. A window even about time zero smooths it to half amplitude at c when the opposite edge contributes negligibly. The centres 19.404 and 31.9725 kHz are 0.44 and 0.3625 of 44.1 and 88.2 kHz. The two families agree when frequencies are expressed in samples of the file. At twice the source rate the offsets in Hz are about 4.024 times as large. For example the steep −100 dB offset gives (38.547 − 31.9725)/(21.038 − 19.404) = 4.024. The radius of 80 or 40 samples is that of round and tight, including any zero end taps. Reflection gives linear phase. The centre lies at 1.814 or 0.454 ms. The convolver has the same tap count and cost estimate as round and tight.

**Bell.** For a Gaussian in frequency with deviation σ, the frequency at loss D dB is c − σ Φ⁻¹(10^(−D/20)), where Φ is the normal distribution function. Fit a straight line to 0.1, 3, 100 dB and the Nyquist losses of 118.5 or 147.8 dB. The intercepts are 19.40399 and 31.97294 kHz and the slopes give σ = 0.56082 and 2.26123 kHz. In time the window is exp(−(2πσt)²/2) for t in seconds.

**Wide and steep.** At time t in original samples, put u = t/radius, with radius 80 at the base rate and 80 × 2/4.024 at the higher rates. Multiply a Kaiser window by an even polynomial in x = 10u². The factor 10 keeps the powers near unity in the main part of the window. For each polynomial term the change from half amplitude at offset f is the integral of that term times the window and 2f sinc(2ft) over positive t, with f in cycles per sample. A sum on an eightfold grid makes the unknown coefficients a linear least-squares fit.

Use the −0.1, −3 and −100 dB frequencies at both rates, the 18 to 20 kHz levels and the folded tones above. Penalise leakage from 2.64 to 7 kHz beyond the centre (target amplitude error 2 × 10⁻¹⁰, about −194 dB), and allow the envelope to approach the published durations at −60, −100, −140 and about −180 dB. Search beta from 22 to just under 31 by eighths. For wide, a plain Kaiser missed 20 kHz by 4.09 dB. At beta 28 the first four coefficients in ascending order are 1, −0.95333162, −0.01696604 and −0.00141390. For steep, beta 23.625 gives 1, 0.02649632 and 0.00199420. Additional powers improved the weighted error little. The coefficients describe our fit. The public measurements do not identify a unique window.

Frequencies and levels used for the fits come from Sautium, [HQPlayer atlas v1](https://sautium.net/hqplayer/concepts/aclean-filters/), 2026, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). We converted the units and fitted and measured our own responses. The [tests](../../host/engine/crates/dsp-source-care/tests/boundaries.rs) bracket the crossings by 15 Hz on the 44.1 kHz scale, just above the 13.5 Hz largest discrepancy there.

## Declipping

This is `declip`. The two others have [pages](adaptive-declip.md) of [their own](rebuild-peaks.md).

**Finding.** Three or more samples equal within two steps of 16 bits, entered or left by a jump of 24 steps or more, at 0.7 of the loudest so far or higher. A smooth top cannot look so: when three samples of a parabola lie within a tolerance *s* of the first, the next is at most 6 *s* lower, with 16-bit dither on all of them 9 *s*; the rule asks for 12. After three such runs the level is believed to be a ceiling, and single samples on it count as well. The scan counts runs
only at such levels: in noise three samples are equal by chance now and then, but not three times at one level. A stray run lower down does not end the belief; the first sample over the ceiling does, because nothing passes a ceiling. Else a quiet, cut beginning would leave a mark on the louder music after it. Flats over 2.9 ms and jumps from one extreme to the other are left alone: square waves.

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
| jump, in tolerances | 4, 8, **12**, 16 | 8.4 | 5.4 | 3, 0, **0**, 0; a dithered sine at 384 kHz: 1133 samples changed with 8, none with 12 |
| runs that prove a ceiling | 1, **3**, 6 | 8.7, **8.4**, 6.0 | 5.4, **5.4**, 5.3 | 0 |
| frame, samples | 1024, **2048**, 4096 | 8.2, **8.4**, 8.6 | 5.2, **5.4**, 5.5 | 0 |
| rounds | 1, 2, **3**, 5 | 6.4, 8.4, **8.4**, 8.4 | 4.8, 5.3, **5.4**, 5.4 | 0 |

**Whole files.** The twelve test tracks that were never clipped pass bit for bit. In music rounded to steps of 8 bits at 384 kHz, 5 of 1,536,000 samples changed.

**Not always better.** In 60 studied cases it was never worse. In sixteen of our own later ones two, the same music with and without dither, came out 0.2 dB worse: 263 samples cut in 20 s, at drum-like hits that no prediction follows.

**A local method, left out.** It fitted one sine wave through the neighbours of gaps of 16 samples at most. On a pure tone of 1 kHz it won 27 dB, on mixtures 0.01 to 0.3 dB, and on our eight files between 0 and 0.4.

**A limiter whose curve is known** can be undone exactly (error under 10⁻¹²): knee, ceiling, release. Nobody knows these for a finished master, so it was left out. The same for a converter whose distortion was measured: a cubic can be inverted within 10⁻¹⁴, if you have the converter on your bench.

## Reliable pairs

One clipped partial can leave pairs of reliable samples and no triples. For consecutive values x = A cos θ and y = A cos(θ + ω), expanding the cosine gives

(x − y)² = A² sin² ω + (2 cos ω − 2) xy.

Regress (x − y)² on xy with a free intercept. Add two to the slope to get a = 2 cos ω. Starting with one reliable pair, run z[n] = a z[n−1] − z[n−2] both ways. Require a nonzero variance and |a| < 2. Ignore zero padding at the ends. There must be at least three exact contacts with the largest magnitude, as many contacts as the ordinary proof of a ceiling, and at least 32 uncut pairs, one per coefficient of the general predictor. This leaves short ambiguous fragments alone.

Clip the prediction again. It must match **every** observed value within the existing tolerance of 2.01/32768 and at least one predicted crest must clear the ceiling by more than that. Keep all reliable values unchanged. Keep the original signs at the contacts and bound the recovered heights between one and two times the ceiling. On failure try the ordinary flat-top detector and predictor. A failed Cholesky factorisation must restore the input because the solve clears the unknown samples before it starts.

Quarter-second sine waves at 40, 440, 997, 5000, 10000 and 19000 Hz, peak 1, clipped at 0.8, ten rates from 44.1 to 768 kHz. In 59 of 60 cases the error fell by over 160 dB. The 10 kHz tone at 48 kHz lacked enough information and stayed as it was. No uncut sample changed. This accuracy depends on an exact sinusoid. The local fit above had no such whole-frame test.

## Limited masters

A limiter turns the level down smoothly. What it leaves is a crowd: many stretches of 10 ms whose peak lies within 0.1 dB of one level, few just below. If peaks thin out at a steady rate per dB, those that went over the ceiling exceeded it by one over that rate on average. `PeakLift` raises 64 samples on either side of each such peak by 0.7 of that, 2 dB at most. With the full average two of 18 cases got worse.

**The trap.** A drum machine and a steady tone also put all peaks at one level. There every peak is the same; a limiter presses *different* ones to it. So the sample 0.73 ms before the peak must vary relative to the peak: 0.2 to 0.3 in limited music, 0.002 or less in loops; the limit is 0.1. Its sign is left out: the upper and lower peaks of a saw differ in nothing else, and with it a saw was called limited. A slow sweep passes this test too, hence the power check below.

## Sweeps

A sine has mean square half its squared peak. Across 10 ms stretches of a five-second sweep from 50 to 18,050 Hz the shape changes continuously while that ratio stays close to 0.5. Allow ±0.05 for incomplete periods and sampled peaks, and require at least nine stretches in ten at the crowded level to agree. With it that sweep gives no estimate at 44.1, 48, 88.2 and 96 kHz. The limited music test still registers. A limited pure tone can escape detection. Disregard the end bins of the level histogram because they pool all levels beyond the scale.

## Nearest peak

The maximum of identical descending cosine lobes comes from the nearest centre. With a radius L of 64 samples times the rate multiple, keep the age of the last contact and a queue of the next contacts in the lookahead. At most L + 1 indices can be present including the sample leaving now. Read one precomputed gain for the smaller distance, capped at L. A direct maximum over all neighbours agrees bit for bit, including a thousand adjacent contacts. A broken or nonpositive ceiling or a nonfinite lift gives delayed bypass. Clamp a supplied rise to the same 0 to 2 dB as the scan.

## Edge repair

**What cannot be done.** The best linear correction for a converter that is known *exactly* comes 0.5 to 1.6 dB nearer to the true top octave than doing nothing (`repair_study.py bound`). Folded and true sound share their frequencies. "Correction" is removal.

**What is done.** At each incident the band above 19 kHz is closed, fully from 21.2 kHz, for 8 ms on either side with slopes of 4 ms: longer than the ringing of the steepest converter studied. Energy above 21.2 kHz falls by 45 to 108 dB there; 1.6 to 63 % of all samples change, the others stay bit for bit; what goes is 33 to 87 dB below the music. By distance to an ideal recording the top is *worse* after it, for instance −5.7 instead of −17.5 dB. A steep filter that folds nothing would lose music for nothing, so `Report::folded_edge` proposes the repair only without the notch.

## Levels and displays

- Loudness is kept in steps of 10 ms. With 100 ms, the coarsest the gates need, two EBU cases (13, 14) read up to 0.46 dB low. The statistics sit in steps of 0.01 LU, so memory is fixed and an album is the sum of its tracks. A second implementation agreed within 0.0002 LU on six files. The high-pass the standard prints for 48 kHz lets the treble through 0.043 dB louder than it came; that belongs to the curve, so the filter has the same gain at every rate. From 32 kHz up the curve is within 0.01 dB of the printed one at 50 Hz to 3 kHz; at lower rates the shelf bends a little, by up to 0.03 dB at 22.05 kHz and 0.2 dB at 8 kHz.
- True peak: 64 taps, four points a sample, then uphill on a grid of 64. A plain grid of four may read 0.7 dB low at the edge. A second implementation, a plain grid of eight, was within 0.002 dB on music and 0.09 dB on white noise, where the edges of the two filters differ.
- "True peak RMS" is in public descriptions without a definition. Ours is the RMS of the loudest 50 ms.
- Meters: hold 1.5 s, then 20 dB in 1.7 s; RMS over 0.3 s. Spectrogram: 4096 samples at the base rate, a column every quarter. Black is 10 dB under the rounding noise of the word length in one bin.
- "Empty" needs a fall of 20 dB within 1 kHz; with a looser limit an MP3 of quiet piano was called Clean.

## Meter boundaries

The loudest 50 ms can straddle two blocks or end at the last sample. So the window slides. At 48 kHz a full-scale run of 2400 samples reads 0 dB wherever it lies, where fixed windows would read −3.01 dB if it were split equally between two. A run of 200 samples at the end of a longer file reads 10 log₁₀(200/2400) = −10.792 dB.

For a window of N samples, add the first k squared values of this block to the suffix beginning at k in the preceding one. As k grows the new squares overwrite only the part of the old suffix table no longer needed. At N, sum backwards in place to prepare the next table. This takes two additions per sample on average for the running sums and one to combine them. There is no cancellation when a large square leaves the window. Divide by the shorter of the file and the window. Until the first complete window the sum can only grow.

Loudness uses one running sum per channel. Combine in channel order at each 10 ms boundary and clear states below 10⁻²⁰⁰ there. The square of that amplitude rounds to zero in a double. This puts both rounding and decay on the sample clock. For the spectrogram, interior bins have a mirror, DC and Nyquist do not. Halve the amplitude at those two bins, a factor of one quarter in power. A constant 1 and alternating ±1 each read 0 dBFS in their own bin.

## Counter inputs

An edge must be positive and at most Nyquist. The analysis scales the 384 taps by the ratio of Nyquist to the edge. Bound this ratio at 2048, the next power of two covering even 49.152 MHz input with an old 22.05 kHz edge. This keeps the hop positive and prevents an invalid edge allocating an unbounded filter. Bad custom edges are ignored. For simultaneous indications, sum channels at each edge, then select the busiest edge. Summing over edges too could count the same transient twice. Keep the existing single-channel maximum for track advice.

## Spectrum memory

A 65,536-point transform at 44.1 kHz resolves 0.673 Hz per bin for the 12 Hz notch. Only the base-rate classifier uses that test. At higher rates it looks for broad cliffs. Even the narrow 0.967 to 0.983 band at a 24 kHz edge spans 384 Hz, over 32 bins at 768 kHz with the same transform. Using 65,536 points at every rate makes the first estimate available in 85 ms there. The cost is a wider bin of 11.72 Hz and less averaging time per frame. A stereo scan at 768 kHz holds about 7125 KiB of heap, including the sliding RMS and transform scratch space. Add the spectra in frame order, then channel order inside a frame, for the same sum at all callback sizes.

## Safety

NaN, infinity and anything over +120 dBFS is read as silence before it reaches a filter. One absurd sample spoils a whole transform block: 10⁶ leaves errors of about 10⁻¹⁰ on its neighbours, 10³⁰⁰ would wipe them out. Nothing allocates while music runs; the scan's memory does not grow. Tests check both, and any block sizes, a clean reset and recovery.

## Open questions

- Everything here was tuned on made music. The counter's rule of ten first.
- For an upsampled file the notch at the old edge is not examined; there edge repair must be asked for by hand.
- The analysis knows nothing of DSD. Convert first.
- Loudness knows 5.0 and 5.1; other layouts count every channel as a front one.
- The manual says there is no harm in a filter that closes early for files that do not need it (p. 8). Measured, it takes 1 to 2 kHz off the top of a clean file.
- Patents we came across, no legal search: US 6,337,645 (Pflaumer, priority 1999) on filters near half the rate, more than 20 years old.
