# Rebuild peaks: notes

The long version of [rebuild-peaks.md](rebuild-peaks.md): what the problem is, which ways we compared, how the finder and the curve fit work, what we tried and left. Everything was measured on [made music](../../host/engine/crates/dsp-rebuild-peaks/design/kinds.py): partials and shaped noise from seeds. Real music has rooms, microphones, many more layers and more than one tool in its history; notes there repeat less exactly, which makes the finer spectra weaker, and arrangements are denser, which hides more of the error.

## The problem

y = f(x), f a hard or soft clipper, perhaps a filter behind it. Three questions, each harder than the one behind it: was anything done at all, which samples were touched and how, what was there. The first decides whether the process does good or harm; most of the code answers it.

For a hard clipper the third has one answer once a model of the music is chosen. Let u be a frame of windowed music, Gaussian with mean zero and a covariance that depends on distance only, so given by a spectrum v. Let P be its inverse, k the samples that were kept, m the missing ones with their signs s and the ceiling c:

    p(m | k)  ∝  exp(−½ mᵀ P_mm m − mᵀ P_mk k)   for s·m ≥ c, and 0 elsewhere

With v given that is a normal distribution cut off by a box. **The estimate with the least expected squared error is its mean**, not its highest point. The highest point is a convex problem too (`declip` solves it for a prediction filter), but it sits on the ceiling for every sample whose unbounded guess is below, while the music never lies *on* the ceiling. With the same model the mean is 1.2 dB nearer on average, up to 2.7 on electronic, drums and rock ([below](#the-solver)). The larger part of the gain over `declip` comes from the model: a spectrum with single partials, and the uncertainty of the answer counted in when it is estimated.

**How good can it get?** The row `told` below gives the method the spectrum of the undamaged frame. It is a bound for this family in practice, not in theory: a better model than "Gaussian with a spectrum" could pass it.

## Which way to rebuild

A study in Python, seed 1: twelve kinds of music cut by 3 and 6 dB, the second and a half of each where most was cut; every method was told which samples and at what level. Mean error at the cut samples:

| Way | dB | |
| --- | --- | --- |
| the file | −15.7 | |
| predict | −23.9 | a prediction filter of order 32, most probable values, frames of 2048; what `declip` does. Good where one voice has a formant shape, poor on chords: 32 coefficients cannot hold twenty partials |
| sparse | −22.8 | A-SPADE, few sines in a frame, consistent with the ceiling. Better than prediction on dense music, worse where partials glide |
| low rank | −17.3 | singular spectrum analysis, 24 of 128 directions, made consistent 40 times. The clipped frame is almost as low in rank as the true one |
| fine | −29.6 | this crate, its spectrum with single partials |
| smooth | −26.1 | this crate, its smooth spectrum: better on drums, rock, speech and bass |
| **chosen** | **−29.7** | this crate as it runs: within 1.5 dB of the better of its two models everywhere, 0.3 on average |
| told | −36.1 | the same, told the true spectrum |

## The solver

[`frame.rs`](../../host/engine/crates/dsp-rebuild-peaks/src/frame.rs). Frames of 4096 samples (93 ms), a sine window, a hop of 1024. Twice for each frame, starting from the overlap with the last one:

1. The expected power of every bin: of the present answer, plus its uncertainty (the covariance of the answer, summed along its diagonals and transformed). Without the second part the spectrum forgets what is missing and the peaks shrink.
2. The precision 1/v: 0.8 of a view smoothed over three bins, 0.2 of an all-pole envelope of order 32. The smooth model takes 0.05 and 0.95.
3. The mean under the bounds, by expectation propagation: each bound becomes a pseudo-observation with a mean and a variance such that the first two moments of that one sample are right. Groups of up to 256 samples are inverted exactly; more groups are joined by conjugate gradients with the groups' inverses as preconditioner.

One setting changed at a time, the fine model alone, eight kinds cut by 6 dB, 16 bits, seed 3 ([`knobs.py`](../../host/engine/crates/dsp-rebuild-peaks/design/knobs.py) prints all kinds). Error at the cut samples, mean; the file is at −13.4 dB:

| Setting | dB | Share of a core | |
| --- | --- | --- | --- |
| **as it is** | **−25.3** | 10 % | |
| most probable values, not the mean | −24.1 | 11 | worse on every kind, by 0.1 to 2.7 dB |
| frame 1024 / 2048 / 8192, hop a quarter | −22.4 / −24.1 / −24.6 | 13 / 13 / 11 | 1024: drums +0.9 dB better, chords 12 worse |
| hop 2048 / 512 | −24.4 / −26.0 | 8 / 27 | 0.7 dB for nearly three times the work |
| rounds 1 / 3 / 6 | −24.6 / −25.2 / −25.2 | 8 / 16 / 21 | the start from the frame before does the rest |
| only the fine view / half envelope / 0.95 | −25.1 / −25.0 / −21.7 | 14 / 12 / 13 | the envelope helps speech |
| fine view over 1 bin / 7 bins | −24.0 / −24.2 | 11 / 10 | |
| scale of the spectrum 1 / 0.5 | −25.3 / −25.2 | 10 / 10 | makes no difference that counts; 0.7 was chosen on bass |
| first guess: none / half / one and a half times the arch | −24.9 / −25.5 / −24.5 | 13 / 12 / 13 | bass −16.2 / −19.3 / −21.2, against −23.6 |
| largest rise 1.5 / 3 | −23.2 / −25.3 | 13 / 14 | 3 gains nothing and is louder when wrong |
| work for a frame 1 / 2 / 8 · 10⁶ | −24.1 / −24.3 / −25.9 | 6 / 8 / 14 | |

Single long gaps move these means: piano alone lies between −23 and −36 dB, whichever way one of its chords falls. Differences under 0.5 dB mean nothing.

## Choosing the model

[`choice.rs`](../../host/engine/crates/dsp-rebuild-peaks/src/choice.rs). For each frame it looks for up to six tops in the middle that were not cut, as long as the cuts of this frame are, hides them, and lets both models restore them while the cut ones stay at their guess. The errors are remembered with a factor of 0.8 a frame. Trust in the smooth model is 1/(1 + (e_smooth/e_fine)²), taken as 0 or 1 beyond 0.2 and 0.8, and in between both run and are mixed.

It has a bias: tops that were *not* cut are lower than those that were, and with drums there are few of them. In the [study](#which-way-to-rebuild) that costs 0.3 dB on average against always knowing the better of the two, 1.5 at most (speech), and it saves up to 13 where the fine one is right.

## Finding

[`tops.rs`](../../host/engine/crates/dsp-rebuild-peaks/src/tops.rs).

**Straight tops.** A parabola that leaves its chord by *d* over a span falls by at most 3*d* over half a span more. A cut top stays on its chord and falls much further. A stretch counts as straight if it leaves the chord by less than an eighth of the fall outside, at spans of 3 to 257 samples. That covers 97 to 100 % of the damage for hard clipping, also behind a low-pass, an equaliser, a DC blocker, and when it was done at four times the rate.

**A ceiling** is a level where samples crowd: at least five times as many within a width as in the band below, hardly any above, and 55 % of the excursions that reach it straight. One-sided ones need eight times.

**Levelling.** An equaliser tilts the tops. The gentlest filter that brings them to one level is a least-squares problem: y + Σ aⱼ·lowⱼ(y) = ±c on the straight tops, lowⱼ one-pole low-passes at 0.3, 10, 60, 300, 1200, 4000 and 10000 Hz, each aⱼ held at zero with a weight, tops that do not fit weighted down. The pole at 0.3 Hz stands for the integral that undoes a DC blocker, so its state runs through the whole track.

**Two ceilings.** Music that was cut, equalised and then clipped at full scale has an exact ceiling with a few tops and a tilted one with most of them. The first version stopped at the exact one. That was found on a new seed after everything looked finished: −14 dB where the seeds used for the design had −25. If more than an eighth of the straight samples lie outside the exact ceiling the search goes on, and both are kept.

**Made so.** It is part of the sound if the music lies at the ceiling more than half of the time (median over blocks of 46 ms), or more than 22 % with a spread under a quarter, or if a half wave that reaches it spends more than 60 % of its length there; or if more than 85 % of everything above 0.4 of the top is straight. A sine cut by 6 dB is at 66 % and 76 %: steady tones are lost here, on purpose.

**No tolerance where the file shows none.** A ceiling has a width, because a dither or a filter spreads it. But a clipper leaves the same value from the first to the last sample it cut, and a dither does not. So if nine of ten samples between the first and the last with the largest value have exactly that value, and most tops near the level reach it, that value is the ceiling, above zero and below by itself, and only samples at it were cut. Lower ones beside a top were kept, even one step below. With fewer than twelve samples inside, which a dither can make equal by chance, nine of ten samples within three steps of the largest must have its value instead. Without this one or two kept samples in a file of eight seconds, up to 17 steps under the ceiling, were moved by up to 0.009 of full scale (0.022 at 96 kHz).

**Trust.** Each window with a proven ceiling adds one, each where it was made so takes two (one when it is a close call), within ±6. A window needs at least 1, one that itself looks made needs 2. A held vowel may lie at the ceiling for a second; a synthesizer that rings out looks like music for a second; the count tells them apart.

## Rounded tops

[`curve.rs`](../../host/engine/crates/dsp-rebuild-peaks/src/curve.rs). A clipper without memory bends every sample by the same function. Its inverse is y + Σ cⱼ φⱼ(|y|)·sign y with cⱼ ≥ 0, φⱼ convex above zero: powers from seven knots, and walls (atanh) from four, for curves that end in a horizontal line. What is likely about c:

    log p(y | c) = Σ_frames,bins −|Y + Σ cⱼ Φⱼ|² / v   −½ log v   +   Σ_samples log(1 + Σ cⱼ φⱼ')   −  price · c

The first part is the whitened energy: distortion fills the valleys of a spectrum, and there 1/v is large. The second is the volume that an expanding curve opens; without it the best curve is always none. For a given v it is convex with one answer (non-negative least squares by Newton's method); v is renewed four times, and each step goes on as long as the likelihood rises. It runs on the 36 loudest frames of 2048 and the 112 loudest of 512 samples in the window; the better wins.

- **The price** (2000 for lifting the middle by its own size) came last. A voice alone has sharp peaks, and a curve that sharpens them further wins volume although no valley gets emptier: that made false repairs on some clean voices. With the price only slight ones were left, and the tables of true curves hardly changed.
- **Flat stretches earn no volume**: else a hard-clipped top is explained by an infinitely steep wall.
- **Believed when**: at least 40 units of likelihood; at least 4 % (0.35 dB) at 0.95 of the top; enough for each sample that it lifts; the valleys not much fuller than before; not white noise. Under 150 units, or if the lower half is bent too, three windows must agree. These limits stand where windows of clean and of clipped music separated, not where a theory puts them.
- **A slight, broad curve begins nothing.** One that lifts by under 8 % (0.7 dB) at 0.95 of the top, and at 0.8 by more than a fifth of that, may carry on a repair that a stronger window began, but proves nothing by itself. Found late, on 360 clean pieces of voice and speech with new seeds: 12 of them were lifted by up to 0.65 dB, by curves of 4 to 6.7 % at 0.95, and at 0.8 by 0.38 to 0.65 of that; some of it at the edge of hearing (−12 dB to masking, up to 10 % of the time). The knee of a real clipper has under 0.13 there. With the rule none is changed, nor any of 350 voices on further seeds at 44.1, 48 and 96 kHz (`compare.py clean SEED` runs such pieces). The price: curves soft all the way at 3 dB give −27.7 dB in place of −28.1; a voice through the cubic one loses the most, −27 in place of −33. The tables of rounded and cut peaks are the same to the last digit. Without the second half of the rule, a voice rounded by 3 dB would have stayed audible.
- **Made so**: 20 % of the loud samples repeat the one before; or the curve lifts 40 % of them by over 1 dB; or 36 % of the loud samples lie in the highest fifth. Clipped music has at most 34 %, saturated instruments 37 to 80.
- **What is lost**: +3 dB on drums and rock, smooth curves on bass and dense music. There the evidence is thin because the music has no valleys, and the damage is mostly masked.

| 44.1 kHz, seed 31, mean of 12 | file | this |
| --- | --- | --- |
| tanh +3 / +6 | −18.1 / −14.2 | −25.1 / −24.3 |
| cubic (x − x³/6.75) +3 / +6 | −21.8 / −17.0 | −28.0 / −20.1 |
| x/(1+x⁴)^¼ +3 / +6 | −21.0 / −16.0 | −30.1 / −27.4 |

## The stream

[`stream.rs`](../../host/engine/crates/dsp-rebuild-peaks/src/stream.rs). One hop is 1024 samples at the base rate (44.1 or 48 kHz), a segment 24 hops, a window three segments with the one that is decided in the middle. The search is spread over 5 hops, each curve fit over 9, so that no call does everything. At the end of the music the engine pushes the last 1.7 s out in blocks of 40 ms, for the same reason. Delay: 74 hops, 75,776 samples; one hop more above 96 kHz. Curves fade into each other over 2048 samples.

**Higher rates.** The spectrum above 20 kHz helps nobody find a peak, and a gap of 20 samples at 44.1 kHz is one of 320 at 705.6. So the analysis takes every *k*-th sample. The rebuilding works at 88.2 or 96 kHz with frames twice as long when a frame has no more than 150 cut samples, else at the base rate with the samples between interpolated: in long gaps the solver at 96 kHz was worse than the coarse one, because its groups cover half the time. Above 96 kHz the samples between are interpolated (48 taps). Taking every *k*-th sample without a low-pass folds the top of a 192 kHz file into the analysis; the ceiling survives that, a filter would destroy it.

**One call for many samples** gives the same bits as many calls: blocks are gathered to hops.

## False repairs

[`compare.py clean`](../../host/engine/crates/dsp-rebuild-peaks/design/compare.py) and [`made_flat.py`](../../host/engine/crates/dsp-rebuild-peaks/design/made_flat.py). An instrument alone in the file that was driven into a clipper stays the open case: [figures](rebuild-peaks.md#what-it-leaves-alone). What was found on the way, each with the rule that ended it:

| Sound | What happened | Rule |
| --- | --- | --- |
| guitar through a valve curve | repaired while a chord rang out | doubt is carried on |
| guitar behind a loudspeaker | the curve was real, but the player's | evidence for each lifted sample; the lower half bent |
| a voice with sharp peaks | a curve that sharpened them | the price; a slight curve begins nothing |
| square melody that rings out, 96 kHz | first window: a wall in front of the top, peaks doubled | everything loud is a step; no clipper has such a wall |
| sample and hold, 96 kHz | ten steps near one level by chance | one-sided ceilings need a crowd of eight |
| a curve that was withdrawn | louder samples than it was made for were still lifted | a cleared curve adds nothing |

## Tried and dropped

| Idea | What came out |
| --- | --- |
| most probable values in place of the mean | 1.2 dB worse |
| prediction, sparse, low rank | 6 to 12 dB worse on average: [table](#which-way-to-rebuild) |
| a third model with frames of 2048 and a fine spectrum | drums and rock 0.5 to 1.6 dB better, electronic the same, a third solver to run |
| rebuilding at 96 kHz whatever the gaps | worse in long gaps |
| raising the limit for "made so" to 60 % of the time | repairs one more voice, and three more oscillators of 240 |

## Repeat it

From `host/engine`: `cargo build --release -p dsp-rebuild-peaks -p dsp-source-care --examples`, then in `crates/dsp-rebuild-peaks/design` (numpy, scipy; ffmpeg for the coded ones; one thread each):

| Figures | Command | Time |
| --- | --- | --- |
| cut flat, rounded | `python3 compare.py music all hard+16,knee+16 1,3,6 31` | 5 min |
| other curves | `python3 compare.py music all tanh+16,cubic+16,p4+16 3,6 31 44100 4` | 5 min |
| filtered after cutting | `python3 compare.py music all hard+lp20+16,hard+eq+16,hard+dc+16,over4+16 3,6 31 44100 4` | 5 min |
| MP3 and AAC | `python3 compare.py music all hard+16+mp3_320,hard+16+aac_256 3,6 31 44100 4` | 3 min |
| other rates | `python3 compare.py music all hard+16,knee+16 3,6 31 96000 4` | 5 min |
| steady tones | `python3 compare.py tones hard+16` | 1 min |
| nothing wrong | `python3 compare.py clean "" 96000`, with a seed in place of `""` clean music of that seed | 1 min |
| sounds made flat | `python3 made_flat.py` | 5 min |

## Other rates

Seed 31; error at the damaged samples and noise-to-mask, in dB: file, `declip`, this.

| | Pieces | Error | Noise-to-mask |
| --- | --- | --- | --- |
| 32 kHz, cut +6 | 6 | −13.4, −22.3, −30.1 | 0, −10, −18 |
| 32 kHz, rounded +6 | 6 | −15.2, −15.2, −35.1 | −4, −4, −20 |
| 48 kHz, cut +3 | 12 | −17.7, −25.3, −31.6 | −11, −19, −24 |
| 48 kHz, cut +6 | 12 | −12.9, −19.8, −26.8 | −2, −10, −15 |
| 96 kHz, cut +3 | 12 | −17.1, −25.7, −31.8 | −11, −20, −25 |
| 96 kHz, cut +6 | 12 | −13.0, −20.4, −28.2 | −2, −10, −16 |
| 96 kHz, rounded +3 | 12 | −19.9, −19.9, −36.4 | −14, −14, −25 |
| 96 kHz, rounded +6 | 12 | −15.0, −15.0, −29.2 | −6, −6, −19 |
| 192 kHz, cut +6 | 6 | −13.1, −20.5, −28.3 | −2, −12, −18 |
| 192 kHz, rounded +6 | 6 | −15.0, −15.0, −29.1 | −7, −7, −19 |
