# From DSD to DSD: notes

Where the constants of [`dsp-dsd-to-dsd`](../../host/engine/crates/dsp-dsd-to-dsd/src/lib.rs) come from, and what was tried and left out. The page to start with is [dsd-to-dsd.md](dsd-to-dsd.md).

Marks: **[measured]** measured on the code as it is; `cargo run --release -p dsp-dsd-to-dsd --example remake_table -- filters` (also `rates 64 256`, `loud`, `speed`) and `cargo run --release -p dsp-dsd-to-dsd --example joins -- 64` repeat it, run in `host/engine`, or the studies [`filters.py`](../../host/engine/crates/dsp-dsd-to-dsd/design/filters.py) and [`joins.py`](../../host/engine/crates/dsp-dsd-to-dsd/design/joins.py). **[earlier]** measured during development, not repeated on the final code.

In this file "of full scale" means of a stream of ones only; 0 dBFS is 6 dB lower.

## The filters

All filters were compared by the noise they leave from four models of a recording: fifth order with corners at 100 and 112 kHz, seventh at 60 and 81 kHz. The figures below are in that order, dB of the stream's own power [measured].

**Recursive.**

| | At 20 kHz | At 50 kHz | Overshoot | Noise left |
| --- | --- | --- | --- | --- |
| Butterworth 4, 50 kHz | −0.003 | −3.0 | 10.9 % | −41, −44, −29, −37 |
| **Butterworth 5, 50 kHz** (`early-50k`) | 0.000 | −3.0 | 12.8 | −45, −49, −31, −41 |
| Butterworth 7, 50 kHz | 0.000 | −3.0 | 15.5 | −51, −55, −34, −47 |
| Butterworth 7, 25 kHz | −0.187 | −42 | 15.4 | −87, −91, −73, −88 |
| **inverse Chebyshev 7, 100 dB, 25 kHz** (`early-25k`) | −0.160 | −49 | 16.4 | −89, −94, −78, −96 |
| inverse Chebyshev 7, 120 dB, 25 kHz | −0.173 | −45 | 15.9 | −88, −93, −76, −93 |
| inverse Chebyshev 8, 120 dB, 25 kHz | −0.103 | −55 | 17.2 | −91, −96, −82, −100 |
| **Butterworth 12, 25 kHz** (`early-25k-deep`) | −0.020 | −72 | 18.8 | −95, −100, −89, −107 |
| Butterworth 9, 30 kHz | −0.003 | −40 | 17.1 | −81, −86, −69, −86 |
| **inverse Chebyshev 9, 120 dB, 30 kHz** (`early-30k`) | −0.002 | −47 | 18.2 | −82, −87, −71, −89 |
| inverse Chebyshev 10, 120 dB, 30 kHz | −0.001 | −55 | 19.1 | −83, −88, −73, −92 |
| **Butterworth 16, 30 kHz** (`early-30k-deep`) | 0.000 | −71 | 20.3 | −84, −89, −76, −95 |

- 50 kHz: the fifth order is the one with a public reason, the SACD standard's measuring filter of 30 dB per octave. The sixth is the first with less than 0.001 dB of loss at 20 kHz and leaves 2 to 4 dB less noise; that is too alike to offer both.
- 25 and 30 kHz: an inverse Chebyshev filter has zeros in its stop band and so falls faster near its edge than a Butterworth filter of its order. 100 dB is better than 120 at the seventh order, because it falls faster where the noise is.
- They are used as impulse responses. In that form they are over (below 1e-16 of the peak) after 1,088 to 5,691 samples. The response is computed once with second-order sections made of trapezoidal integrators, which stay exact at corners a hundredth of the rate and below; the usual direct forms lose digits there.
- As running recursions they took 13 % of a core at DSD64 and 50 % at DSD256 [earlier], five to ten times a plain filter: each sample waits for the one before.

**Linear phase.**

- *`gentle`*: 161 taps, Kaiser window for 80 dB, −3 dB at 50 kHz. The shortest of the lengths 97, 129, 161, 193 within 0.03 dB to 20 kHz. A 60 dB window leaves 1 to 3 dB less noise and lets 20 dB more through at 200 kHz and above.
- *`gentle-deep`*: 321 taps, beta 14. Of the lengths tried the first with less than 0.001 dB of loss at 20 kHz and more than 120 dB at 100 kHz. The middle, 55.73 kHz, is found by halving until −3.01 dB stands at 50 kHz.
- *The least noise any 161 taps can leave* with the same three points at 0, 20 and 50 kHz (solved as a quadratic programme): 1 to 6 dB less than `gentle`, with a hump of +2 dB at 30 kHz. Left out.
- *`band`, `wall`*: 160 dB. The power of a one-bit stream is 1, so what remains outside is below any 24-bit converter's floor by 15 dB. With 200 dB they have 1,799 and 4,443 taps instead of about 1,460 and 3,570, and no figure of the page changes.
- *`average`*: no weight is negative, so it cannot overshoot. Kaiser window of beta 10.25 and 49 taps: −3.01 dB at 50 kHz. A stronger taper with more taps changes nothing below 50 kHz and lowers only the far end.
- *`average-long`*: cos⁴, 80 samples from zero to zero: more than 40 dB at 100 kHz.
- *`matched`*: see [from-dsd-notes.md](from-dsd-notes.md). Beside these it leaves about the noise of `early-30k` with ringing between that of `gentle-deep` and `band`.

**Combs.** N plain averages of R samples in a row have, near 0 Hz, the gain `1 − N(R² − 1)ω²/24`. Three weights `−a, 1 + 2a, −a`, spaced R samples, have `1 + aR²ω²`. So `a = N/24 · (1 − 1/R²)` makes the second derivative vanish: 6 × 16 goes from −1.10 to −0.11 dB at 20 kHz. Six of 16, corrected, lies nearest to −3 dB at 50 kHz (50.3 kHz) of all tried; 5 × 16 without correction loses less than 1 dB at 20 kHz.
In hardware a comb is made of running sums in whole numbers, which may overflow without harm (Hogenauer). Also tried, exact in 64 bits [earlier]. As a list of 91 weights and 3 more it is the same filter in the convolver, and faster.

**Where the noise goes.** Models spread the noise smoothly. Real streams put much of it into tones near half the rate, which every filter here removes. So the real figures, on the page, are up to 11 dB lower than the models'; the order of the filters is the same [earlier].

## Changing the rate

1. Noise filter and width filter, one list of weights, at the source's rate.
2. Downwards by a whole number: keep every k-th.
3. Otherwise: values between samples by the polynomial through the 16 nearest, one set of 16 weights for every position that occurs.

**Why 16 points are enough.** The width filter stops at 200 kHz at most for DSD64, a fourteenth of the rate. The worst error over 160 positions at 132 kHz: 8 points −145 dB, 12 −213, 16 −281, 20 −304 [earlier]. At 200 kHz with 16 points about −223. It would be a poor interpolator for a signal that fills its band.

**Width.** No frequencies are published for "narrow", "XFi" and "wide". Ours lie an octave apart on the 50 and 100 kHz of the SACD standard, with 25 kHz added: flat to there, gone (180 dB) an octave above. Also tried: 22 to 38, 40 to 68 and 80 to 132 kHz; not included. At equal rates there is none, because it would only change the chosen filter. They count from the lower of the two rates, so that nothing folds back on the way down.

**Checked** [measured]: sines at 1, 19 kHz and near the edge, nine pairs of rates, four filters: right in level and time within 3e-9 for linear phase. For the `early` ones, whose delay is no whole sample, output is placed to the nearest sample of the source.

**Also tried: one large filter in the frequency domain.** Transform a block of input, multiply, copy the bins into a transform of the output's length, transform back. One engine for all ratios, 147:160 included, −189 dB of images. It costs 15 % of a core from DSD64 to DSD1024, 3.8 % to DSD256 of the other family, where the interpolation takes 4.9 and 5.6 [earlier], so not included.

## A second modulation

**Noise floor** [measured], DSD64, both `seven-pair`: silence −132 dB in the recording, −128.5 made again at DSD64, −132.0 at DSD256. From DSD256 to DSD256: −162.7 and −159.5. So at equal rates and equal modulators the new noise adds 3 dB, as two equal, unrelated noises must.

**Volume** [earlier], fifth-order stand-ins, dB against the music, source −105.5:

| | 0 dB | −20 dB | −40 dB |
| --- | --- | --- | --- |
| at DSD64 | −102.5 | −85.5 | −66.0 |
| at DSD256 | −105.5 | −105.5 | −104.9 |

**Stability.** The noise a filter leaves hardly shakes the new modulator. It raises the peaks: `average` to 1.04 to 1.08 for a sine of 1.0, `gentle` to 1.01 to 1.02, `matched` and the deeper ones to 1.000 [measured]. That is the whole loss of headroom in the table `loud`. Two simpler modulators showed the same [earlier]. A strong tone at 60 kHz also takes headroom when a wide filter lets it pass [earlier].

**The limit of 50 %.** Taken literally it touches recordings made exactly at 0 dBFS, because the remaining noise adds to the peak. A limiter set there acted in 239 to 579 of 690 blocks at 50 %, in none at 56 % [earlier]. Our modulators take 1.0 as 50 % and have 1.6 dB or more above it.

**Random bits.** A signal that jumps from +0.5 to −0.5 at every bit made a bare loop fall over 530 times in a second. The same bits through any of the filters: never [earlier].

## Fades

`3u² − 2u³` over 5 ms. A steady level of full scale, faded, leaves above 2 kHz / 10 kHz [measured]:

| | 1 ms | 2 ms | 5 ms | 10 ms | 20 ms |
| --- | --- | --- | --- | --- | --- |
| straight line | −32 / −46 | −38 / −52 | −46 / −60 | −52 / −66 | −58 / −72 |
| `3u² − 2u³` | −46 / −75 | −59 / −86 | **−74 / −102** | −86 / −113 | −98 / −125 |

Fades work on the bits before the noise filter, so their own curve is filtered too. Volume works at the output rate.

We also tried 6 ms with the last 6 ms held back as bits, so that a stop announced after the last packet still faded: largest step from sample to sample 3.6e-5 in the audio band, 1.3e-2 for a hard step of 0.8. `Remodulator` leaves it to the player, which knows when a stream ends. The filters in the registry hold back 5 ms of finished samples and do it themselves.

## Joining two bit streams

Let `d` be the difference of two streams with the same music. Stepping from one to the other at sample n leaves the audio-band part of `d` up to n, and nothing after. Let S be the running sum of `d`, and U the running sum of S. For low frequencies the trace is, term by term, S(n) less the mean of S, then ω times U(n) less the mean of U, and so on.

1. **S is always even**, because `d` is −2, 0 or 2. Its mean depends on everything before. The best instant of 0.2 s, dB of full scale [measured]:

   | mean of S away from an even number by | 0 | 0.25 | 0.5 | 1 |
   | --- | --- | --- | --- | --- |
   | silence | −112 | −49.5 | −43.3 | −37.1 |
   | music | −110 | −49.5 | −43.3 | −37.1 |

   Waiting does not help.
2. **So the mean is measured**, for 1 ms under a Hann window, and the copy gets a bump with the missing area, 10 ms long and at most −88 dB of full scale high at DSD64. Its shape: [below](#a-quieter-correction).
3. **U moves in steps of two as well**, and its mean is as much an accident. If it is 1 away, theory says −68.8 dB, and −71 to −72 is found [measured]. A version that stopped at step 2 had its worst joins at −69.
4. **So the bump is made larger** by 2 divided by the samples in 2 ms. S then rests 0.00035 beside the even number, which costs −106 dB, and U drifts past an even number every 2 ms.

| U moves one step in | median / worst level, dB | longest wait, ms |
| --- | --- | --- |
| never | −78 / −69 | 31 |
| 30 ms | −90 / −70 | 30 |
| 10 ms | −95 / −87 | 13 |
| 5 ms | −97 / −90 | 10 |
| **2 ms** | −98 / −94 | 6 |
| 1 ms | −98 / −92 | 8 |
| 0.5 ms | −95 / −91 | 9 |

(30 pairs of streams, 8 searches each, music at 0.45 [measured].)

**Finding the instant.** Four damped resonators at the Gauss-Legendre points between 0 and 20 kHz follow the trace. How fast they forget hardly matters from 300 to 5,000 Hz (worst real trace −86 to −88 dB behind instants they put below −90); 15 kHz is worse, −84. 2 kHz fills them within 1 ms. The limit starts at −100 dB and rises 30 dB in 30 ms, so the step always comes. Rising in 1 ms gives −69 at worst, in 100 ms −97 with waits a half to two thirds longer.
Out of silence both streams start from nothing, the mean is known, and the step must come before the first note: there the limit rises 30 times faster, and the 3 ms of delay are kept for it.

**Joins one by one** [earlier], 0 to 20 kHz, dB of full scale, sources of order 4, 5 and 7, copies of order 5 and 7, without the bump, 40 of each kind and pair:

| | DSD64: median, worst | DSD256: worst |
| --- | --- | --- |
| silence to copy | −97 to −100, −90 | −118 |
| copy to original | −96 to −99, −88 | −99 |
| original to copy | −94 to −100, −87 | −99 |
| copy to silence | −98 to −101, −93 | −99 |
| any instant, copy to original | −45, −29 | −42 |
| plain cut, silent original | −71 to −86, −62 | −87 |

The table on the page is ours, with whole tracks through the finished path, real modulators, and with the bump, which is most of what is left there.

**The silence byte.** What a start or stop leaves is set by the first moments of the byte. `01101001` has none of order 0, 1 and 2. Among the 70 bytes with four ones only it and its inverse have that [measured]:

| 69 | 66 | 5A | 65 | 55 | 33 | 0F |
| --- | --- | --- | --- | --- | --- | --- |
| −95.6 dB | −74.1 | −68.0 | −47.4 | −41.4 | −35.4 | −29.4 |

The SACD standard asks only for four ones in each byte.

**The copy** uses `band`: flat over all that can be heard, and little noise. Its filter hands out output after at most 4,096 samples, and the delay of the path grows if a filter and a modulator together need more than 3 ms.

**A stream that is ending without an original beside it** is a simpler case: [`end_dsd`](chain-changes.md) reads the missing fraction from the bits of the silence and feeds the bump to the running modulator. `Remodulator::end` calls it, after 2,048 samples of silence for modulators that look ahead.

### A quieter correction

The bump is heard as itself, so for its area and its 10 ms it should be low. It is flat, with a cosine edge of a tenth of its length at each end. With N samples, R = N/10 of them in each edge and weights (1 − cos(π(k + ½)/R))/2, k from 0 to R − 1, each edge sums to R/2, so for an area A the height is A/(N − R). A raised cosine over the whole length would be 2A/N high, 5.1 dB more.

Loudest moment below 17 kHz of 24 starts and stops at DSD64 with `seven-follow`, the bump included, dB against 0 dBFS, median / worst [measured]:

| | start | stop |
| --- | --- | --- |
| raised cosine | −81 / −79 | −86 / −80 |
| **flat with cosine edges** | −86 / −84 | −91 / −85 |

### Stops announced early

`stop_after` takes the bytes left until the end and may be called at any time, also right after `play`. The path plays on untouched until `notice()` bytes are left and starts the last join there, inside a block if need be. So a stop announced at `play` gives the same bytes as one announced at the last moment. A pause brings a planned stop forward.

A track that is shorter than two fades of 5 ms, 3,528 bytes at DSD64, gets half its bits for the rise and half for the fall. A byte has eight bits, so B bytes give 4 B bits to each, also for an odd B. The two fades add up to 1, so half the area of the track is left: with the byte `11101110`, whose mean is ½, tracks of 1, 100, 800 and 1,500 bytes give 2, 200, 1,600 and 3,000 bit periods [measured]. A very short fade keeps less of the noise out of the audio band.

### Copy in blocks

The copy takes its input 128 bytes at a time, which is the input buffer of `Remodulator`. The 3 ms of delay leave the time for it. The buffer is emptied early when the next byte of output is needed, and before a fade or a bump starts, so nothing moves in time; the step between the streams is still decided bit by bit. Fed byte by byte the copy costs a quarter more, 273 % of a core instead of 219 at DSD2048 [measured]. Between the joins the path exchanges whole slices with its delay line.

### A copy of discs that are too loud

A modulator that falls over loses its sum: the difference to the original then jumps by any amount, and so do the joins. With a sine of +3.1 to +5.8 dB they were at −37 to −3 dBFS at the start, and at the end the instant came so late that the track was cut at full level.

So the sum of the modulator's error is kept beside it. At the first overload a loop of second order goes on from that sum, within the same byte: `y = sign(u + s1 + w s2)`, `s1` the running sum of the error, `s2` the running sum of `s1`. DSD64, 440 Hz, largest `s2` / error below 15 kHz in dB against 0 dBFS, for peaks at this share of full modulation, and for a steady level there [measured]:

| w | 50 % | 84 % | 94 % | 98 % | 98 % steady |
| --- | --- | --- | --- | --- | --- |
| 2 | 8 / −77 | 17 / −66 | 45 / −62 | 113 / −54 | 85 / −33 |
| 1 | 3 / −82 | 7 / −78 | 14 / −73 | 34 / −58 | 81 / −33 |
| **0.5** | 2 / −80 | 5 / −79 | 11 / −75 | 30 / −59 | 41 / −40 |
| 0.25 | 2 / −75 | 4 / −75 | 10 / −73 | 28 / −59 | 29 / −46 |
| 0.1 | 5 / −67 | 4 / −69 | 9 / −69 | 28 / −59 | 27 / −47 |

`s2` is held within ±64, a half more than 98 % needs. Without that bound it winds up while a level at 100 % lasts, and the loop hangs at that end of the range for a while after it: a stream of zero bytes ended with +13 dB instead of −25.

The change itself, `seven-follow` / `seven-pair` with sines of 60 Hz to 3 kHz at 0 dBFS, loudest moment below 20 kHz, median / worst of 16 [measured]: with the sum handed over −60 / −52 for both, which is the noise of the simple loop; with the loop started from nought −32 / −25 and −31 / −25. Handing over the sum less its running mean, which differs from nought in a loop of higher order, changed nothing and is not done.

The noise of that loop is above that of the modulators here, so it runs only when it has to, until the end of the join.

**Tried and dropped** [measured]. Fading the raw bits through a small one-bit loop that forgets its past: it locks onto the original bit for bit, which is elegant, but leaves −27 to −38 dB while music fades. Feeding raw bits to a real loop: at a gain of 0.75 the fourth and fifth order fall over 5 and 299 times in 30 ms, at 0.98 435 and 1,447 times.

## Left out

- Three filters that are twins of ones we have.
- Words for DoP, and a reader for them: the sender packs DoP and [`dsp-from-dsd`](from-dsd.md) reads it.
- A half-sample delay: it would need new bits. A whole sample at DSD64 is 0.12 mm of air.
- Two simple limiters. One looked ahead and gave −38 dB of distortion for 50 Hz at 2 dB over; the other acted at once and could shift the balance between channels. The one from [Level](level.md) is used.
