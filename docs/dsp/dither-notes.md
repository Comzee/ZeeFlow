# Dither and noise shaping: notes

What we found out beyond [dither.md](dither.md). All levels in dB against flat triangular dither of the same word length unless a line says dBFS. Scripts are in [`host/engine/crates/dsp-dither/design`](../../host/engine/crates/dsp-dither/design).

## The shelf routine

`shelf(order N, edge, gain)` is a Chebyshev type II high-pass turned into second-order sections.

**Analogue prototype.** Stop-band edge at w = tan(π · edge / rate), angles t = π(2k + 1)/2N for k = 0 … N − 1:

    zeros   s = ± j w cos t
    poles   s = w (− sinh(mu) sin t ± j cosh(mu) cos t)

mu > 0 is the one free number. The ratio of the gain far above the edge to the ripple below it is cosh(N mu).

**One pair** is (s² + Z) / (s² + A s + B) with

    Z = (w cos t)²,    A = 2 w sinh(mu) sin t,    B = (w sinh(mu) sin t)² + (w cosh(mu) cos t)²

Put s = (z − 1)/(z + 1), multiply by (z + 1)², and divide numerator and denominator each by its own leading coefficient:

    numerator     1 − 2 (1 − Z)/(1 + Z) z⁻¹ + z⁻²
    denominator   1 − 2 (1 − B)/(1 + A + B) z⁻¹ + (1 − A + B)/(1 + A + B) z⁻²

Both now start with 1, so the impulse response does too. That is what makes the filter usable in a loop: the present error passes unchanged, only past ones are filtered. At half the rate (z = −1) the pair has the gain (1 + A + B)/(1 + Z).

**Odd order.** The middle angle gives (1 − z⁻¹) / (1 − (1 − p)/(1 + p) z⁻¹) with p = w sinh(mu), and the gain 1 + p at half the rate.

**Finding mu.** The gain grows with it, so bisection finds the mu for a wanted gain. For N = 1 and a gain of 2 the pole lands at 0 and the filter is the plain 1 − z⁻¹.

**The price.** All zeros lie on the unit circle, all poles inside. So the filter is stable and minimum phase, and its gain in dB averages to 0 over linear frequency (Gerzon and Craven). A shelf of G dB above an edge B therefore buys at most G (rate/2 − B)/B dB below it.
How close each way of placing zeros and poles comes (`choices.py`, noise in 0 to 20 kHz):

| Order, height, rate | Limit | Chebyshev | Zeros at 0 Hz, Butterworth poles | Least-squares zeros, Butterworth poles |
| --- | --- | --- | --- | --- |
| 5, +5 dB, 176.4 kHz | −17.1 | −13.0 | +2.0 | +1.9 |
| 5, +5 dB, 352.8 kHz | −39.1 | −30.4 | −6.9 | −24.1 |
| 9, +8 dB, 176.4 kHz | −27.3 | −23.1 | +5.4 | +12.0 |
| 9, +8 dB, 352.8 kHz | −62.6 | −52.3 | −1.6 | −37.5 |

**Heights.** `shelf-9`, +8 dB: its job is a 16-bit chip with noise at −110 dBFS (TDA1541A), and the word's noise should lie more than 10 dB under that. +7 dB gives −119.9 dBFS and just misses. `shelf-5`, +5 dB: 20-bit words at 352.8 kHz come to −157 dBFS, 37 dB under the noise of a PCM1704; more height would only add ultrasound.

## Pulled zeros (`deep-5`, `deep-9`)

The zeros of a Chebyshev shelf sit where they make all ripples equal. Moving a zero from the angle u · edge to u^pull · edge crowds them towards 0 Hz. With order 5 at 352.8 kHz and 40 dB of ripple depth (`constants.py` part 3):

| Pull | 0–10 kHz | 0–20 kHz | At 20 kHz | Peak | Noise in all |
| --- | --- | --- | --- | --- | --- |
| 1 | −36.1 | −36.7 | −33.7 | 6.3 | 5.4 |
| 1.5 | −43.8 | −36.8 | −28.6 | 6.6 | 5.6 |
| **2** | −47.3 | −35.4 | −25.4 | 6.9 | 5.7 |

So 11 dB below 10 kHz cost 1 dB over the whole band. For order 9 at 176.4 kHz the choice is 38 dB and 1.25; a pull of 1.5 there breaks the limit of +12 dB for the peak.

## `slope-5` and the published fifteenth-order curve

The published readings (GoldenSound, [head-fi post 17974612](https://www.head-fi.org/posts/17974612/), 2024: 8 bits, against triangular dither, ±2 dB) rise by 18 dB per octave, peak near 145 kHz and fall to a plateau. Fifteen plain differences would rise by 90 dB per octave, so the curve does not show its order. Earlier studies in this project fitted it
with three or four poles as well as with fifteen.

`slope-5` follows a rule without free numbers: a chain of integrators, the k-th adding with a gain 2/k! times the one before. In h = z − 1:

    N(z) = h¹⁵ / (h¹⁵ + c₁h¹⁴ + … + c₁₅),   c₀ = 1,  cₖ = cₖ₋₁ · 2/k!

Its poles crowd together near 1, down to a distance of 1.6·10⁻¹² (a corner at 0.0000002 Hz). Its first form ran as 14 separate one-pole filters side by side, from tables made with 110 digits, and took 21 ns per sample. Then we took the poles in order of distance:

| Stages kept | Largest difference from all fifteen, from 1 kHz up |
| --- | --- |
| 3 | 28 dB |
| 4 | 7.3 dB |
| **5** | 0.43 dB, at a level of −143 dB |
| 7 | 0.0003 dB |

| kHz at 705.6 | 22 | 30 | 44.1 | 60 | 88.2 | 100 | 120 | 145 | 176 | 200 | 250 | 300 | 345 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Published | −35.7 | −28.6 | −18.0 | −11.1 | −1.1 | 3.0 | 9.7 | 16.3 | 13.2 | 10.8 | 9.0 | 8.1 | 7.4 |
| `slope-5` | −36.7 | −28.5 | −18.8 | −11.2 | −1.0 | 2.9 | 9.6 | 16.0 | 12.9 | 10.8 | 8.6 | 7.8 | 7.5 |
| `slope-15` | −37.7 | −49.2 | −21.7 | −10.8 | 0.7 | 3.9 | 7.3 | 9.1 | 9.6 | 9.7 | 9.8 | 9.8 | 9.7 |

**Why `slope-15` leaves that curve.** With 20-bit words it lies more than 60 dB under a DAC's own noise below 10 kHz, and its peak is 6 dB higher. `slope-15` was searched under this rule: in band, in total and at the peak no worse than published, nowhere from 20 to 90 kHz more than 2 dB above it, then the least noise in all. Without the 2 dB limit the search finds quieter filters
(total +5.6 dB) with a cliff at 20 kHz. They were rejected, because this shaper is meant to have a smooth slope.

## Beside the published curves

Archimago measured the dithers and shapers of a well-known player [through a DAC and an ADC in 2019](http://archimago.blogspot.com/2019/02/measurements-look-at-hqplayer-325.html), with a tone, and [digitally in 2022](http://archimago.blogspot.com/2022/02/using-mele-mini-pc-for.html). We read the plots to ±1.5 dB (2019) and ±0.3 dB (2022): [`published.csv`](../../host/engine/crates/dsp-dither/design/published.csv). The LNS15 row is GoldenSound's plot of 2024 ([above](#slope-5-and-the-published-fifteenth-order-curve)).

**The 2022 plots are digital silence at 192 kHz.** The page does not say so; it follows from the data. A curve fixed in frequency / rate fits 2019 and 2022 together only near 192 kHz (`tilt-4`: misfit 22 at 192 kHz, 37 at 176.4, 32 at 210). In silence a dither narrower than two steps rounds to 0 most of the time, which explains why the levels of the flat dithers differ from those of 2019.

Difference between option and published curve, dB rms over all readings, measured on the running code with the publisher's rate, word length and input. `tests/noise.rs` checks the last column:

| Public name | Plot | `shelf-*`, `slope-4/15`, plain dithers | `peak-1`, `fir-4`, `deep-*`, `gaussian` | Closest |
| --- | --- | --- | --- | --- |
| RPDF | 88.2 kHz, 2019 | `rectangular` 3.9 | | `wide-rect` 0.3 |
| | 192 kHz, 2022 | no noise at all | | 0.1 |
| TPDF | 88.2 / 352.8 / 192 | | | `triangular` 0.3 / 0.5 / 0.2 |
| Gauss1 | 88.2, 2019 | `bell` 2.9 | `gaussian` 4.6 | `bell-narrow` 0.7 |
| | 192, 2022 | 4.0 | 5.8 | 0.3 |
| shaped | 88.2, 2019 | `triangular-high` 3.1 | | `treble` 1.1 |
| | 192, 2022 | 12.4 | | 0.7 |
| NS1 | 88.2, 2019 | `shelf-1` 5.6 | `peak-1` 3.7 | `rise-1` 0.9 |
| NS4 | 88.2, 2019 | `slope-4` 5.1 | `fir-4` 2.6 | `tilt-4` 0.5 |
| | 192, 2022 | 13.5 | 2.6 | 0.2 |
| NS5 | 88.2, 2019 | `shelf-5` 6.8 | not offered | `step-5` 0.8 |
| | 352.8, 2019 | 5.4 | `deep-5` 6.2 | 0.5 |
| | 192, 2022 | 17.1 | not offered | 0.3 |
| NS9 | 88.2, 2019 | `shelf-9` 11.9 | not offered | `step-9` 1.3 |
| | 352.8, 2019 | 2.7 | `deep-9` 10.5 | 0.4 |
| | 192, 2022 | 13.2 | 18.7 | 0.3 |
| LNS15 | 192, 2022 | `slope-15` 9.3 | | `slope-5` 0.2 |
| | 705.6, 2024 | 6.4 | | 0.4 |

The options in the first two columns shape more or make less noise in all.

The same shapers by level, dB in 0 to 20 kHz / at the peak. The options are calculated from their filters. The published in-band value of LNS15 is that of a four-pole fit to the plot:

| Public name | Rate, kHz | Published | `shelf-*`, `slope-4/15` | `peak-1`, `fir-4`, `deep-*`, `slope-5` | `rise-1`, `tilt-4`, `step-*` |
| --- | --- | --- | --- | --- | --- |
| NS1 | 88.2 | −7.2 / 13.5 | −2.1 / 6.0 | −6.0 / 13.5 | −7.0 / 18.9 |
| NS4 | 88.2 | −4.9 / 9.1 | −5.2 / 8.0 | −7.6 / 9.6 | −5.0 / 8.9 |
| NS4 | 192, 2022 | −6.3 / 2.5 | −17.2 / 8.0 | −7.8 / 9.6 | −8.3 / 8.9 |
| NS5 | 352.8 | −9.1 / 5.8 | −30.4 / 5.0 | −35.4 / 6.9 | −11.9 / 5.7 |
| NS9 | 192, 2022 | +3.8 / 12.0 | −25.9 / 8.0 | −31.3 / 11.9 | +0.9 / 8.8 |
| NS9 | 352.8 | −12.4 / 8.8 | −52.3 / 8.0 | −34.7 / 11.9 | −23.9 / 8.8 |
| LNS15 | 705.6 | −48.1 / 16.0 | −49.2 / 9.8 | −48.0 / 16.1 | |

The published in-band values at 352.8 kHz may be the noise of the converters used, so the true ones could be lower. The plotted peaks are the highest points visible. The calculated peaks include the whole upper band. For example, at 88.2 kHz `rise-1` reaches +14.1 at 42 kHz where the readings end, then +18.9 at 44.1 kHz.

## Dither levels

A rectangle of width w steps has variance w²/12. With a busy input whose fractional part is uniform and independent from sample to sample, rounding adds another 1/12. Against triangular the level is (1 + w²)/3 in power. At w = 1 and 2 this gives −1.76 and +2.22 dB. The 2019 measurement is about +2.4. The second width, `wide-rect`, keeps the mean exact and makes the power 0.5 at zero and 0.25 at half a step. Its +3.01 dB on silence fits the trace of 2022, +3.00.

**One rule explains the flat dithers: a span of ±1 step for each** ([`published.py`](../../host/engine/crates/dsp-dither/design/published.py) part 1). A rectangle two steps wide has +3.0 dB in silence and +2.2 with a signal; published +3.0 and +2.3. A Gaussian of sigma 1/3 step has −2.7 and −1.1; published −2.7 and −1.5. But a Gaussian that small distorts: a mean error of up to 0.036 step. `bell-narrow` has the same size and levels without that. It is a uniform value one step wide plus 64 coin tosses of sigma 1/6 step. The uniform part alone keeps the mean exact, whatever is added to it. The noise power still moves, by 2.8 dB.

## Alternating dither

The 2019 shaped trace stays about 4 dB below triangular through most of the band, then rises near 32 kHz at 88.2 kHz. On the 2022 plot it climbs from about −17 dB to −8. A stationary coloured dither can do both if the input changes. Here is one construction.

Draw U and V independently and uniformly between −½ and ½. Start with d = U + wV. At each sample, with probability p negate the last d, otherwise draw a fresh one. The marginal distribution stays the same. U removes mean error at every input. A lag of k has correlation (−p)ᵏ since a single refresh breaks the dependence. Its spectrum, normalised to unit mean, is

    C(f) = (1 − p²) / (1 + 2p cos(2πf) + p²),     f in cycles per sample.

On silence, rounding preserves the sign change, and a nonzero word has probability E|wV| = w/4. The relative spectrum is w C. For a busy input as defined above it is [1 + (1 + w²) C]/3. At p = ½ and w = 0.09 the RMS difference to the 2019 trace was 1.23 dB in the search. We chose p = ⅝, the next eighth. This brought it down to 1.00 dB. Then C(0) = 3/13 and w = 0.09 gives −16.83 dB at zero frequency on silence and −7.78 at 79 kHz at 192 kHz. With independently refreshed V at every sample, w = 0.1 gave only about 4 dB of rise at p = 0.6. The two draws in `treble` refresh together.

This gives a quiet floor that moves. At a half step the error power is about 0.25, over ten times the value at zero. For a steady floor choose `triangular-high`.

## Fixed shapes

Four designs are fits to public spectra. The unit of frequency is the sample rate. The plots at 88.2 and 352.8 kHz show that the steps of the fifth and ninth orders move by four to one with the rate. All sections start with 1. The parameters are stored directly in [design.rs](../../host/engine/crates/dsp-dither/src/design.rs). They are one solution, with no claim to identify another implementation.

- **`rise-1`** uses (1 − 0.08/z)/(1 + 0.9/z), fitted to the 2019 plot. The strong negative pole buys the rise of 5 dB between 40 and 42 kHz. With triangular drive, fitting one real pole of magnitude at most 0.9 and one real zero gave 2.29 dB RMS and a 22 dB peak. With rectangular drive and pole −0.9 the RMS for zeros 0, 0.08 and 0.10 is 1.04, 0.85 and 0.84 dB. We took the smaller of the two near ties for a lower peak. The white drive of variance 1/6 is a busy-input estimate. A fresh stream produces exactly zero on silence. Arbitrary input can change the noise power.
- **NS4, NS5 and NS9 average 0 dB**, as with triangular dither, and `tilt-4`, `step-5` and `step-9` have it. `tilt-4` fits four zeros without poles. `step-5` needs five zeros and five poles. `step-9` needs nine zeros and two poles; three zeros and three poles do nearly as well, so the curve does not show the order. The fits are least squares over the plots of 2019 and 2022 together, weighted by the reading errors (`published.py` part 2).
- **NS9 is above triangular dither to 20 kHz at 192 kHz**, by 1 to 4 dB on average, and far lower at 352.8. That is why `step-9` is not for the rates `shelf-9` is for.

For the 2019 plot at 88.2 kHz the fits add the measured 24-bit floor to the shaped noise. At 352.8 kHz they assume a floor 13 dB below triangular dither. These floors hide deep zeros.

The lowest rate for `treble` and the four fixed shapes is 88.2 kHz, the lowest with a published curve. The [listening choices](dither.md#the-choices) account for what falls in the audio band.

## Clipped crests

If an integer word w exceeds the rail and only y can be sent, the difference w − y is lost. Adding that many steps at the next sample makes the resulting error a first difference while there is room to repay it. That reduces low-frequency error. Clipping stays outside the feedback loop. The normal filter and random stream evolve exactly as if all words fitted.

The correction is for shapers from 176.4 kHz. In a 16-bit sweep of full-scale tones at 20, 997 and 20,000 Hz, the change through 20 kHz at 96 kHz and below was at most 0.2 dB. At 705.6 kHz with `shelf-9` and 997 Hz, allowing 0, 1, 2, 4 and 8 lost steps gave −121.4, −125.7, −130.8, −136.4 and −136.5 dBFS. We kept four. Any further loss is discarded, even at sustained full scale.

The next sample must be on the same side of zero and at least half scale. This admits the next sample at the crest of a sinusoid up to one sixth of the rate, including 20 kHz at 176.4 kHz, and drops corrections at steps into quiet passages. Reject a correction if it would put the word further than 16.5 steps from the input. That is 1.5 times the bound of 11 on the sum of the absolute impulse response checked in the stability test. A reset clears the correction. Some error remains at full scale, so it still pays to leave headroom.

## Checks

- The 176 cases in `reference.py` compare 264,000 words from twenty modes with independent 60-digit arithmetic. The three other modes, `wide-rect`, `treble` and `rise-1`, have tests of the spectrum with a busy input and of the noise on silence.
- At 16 bits, a sine with an amplitude of 0.4 step at about 1 kHz gave 0.398 to 0.402 with the linear dithers and shapers at 192 or 352.8 kHz. `rounding` returned zero.
- With headroom the triangular shapers have fixed error power. At zero, a quarter and half a step the powers in step² for `rise-1` were 0, 1.44 and 0.27, for `bell-narrow` 0.13, 0.20 and 0.25.
- Two hours of silence after overload in each mode at its lowest standard rate left the power in the final two million samples within 0.5 % of the first two million. `rounding`, `rectangular` and `rise-1` gave zero in both.
- At the twelve standard rates from 44.1 to 1536 kHz, the sum of |h| is below 11 for every shaper in a 100,000-sample impulse test. Before crest correction the error is bounded by that sum times 1.5 steps with triangular drive and 1 with rectangular. Even 0.01 dB below full scale leaves 37 steps at 16 bits.
- A four-term Blackman-Harris window leaks enough to lift the lowest part of `slope-5` by 64 dB. For very deep measurements use a Hann window cubed.

## The ladder model

A 24-bit ladder whose lowest 4 bits are wrong by 50 %, tone at −120 dBFS, 705.6 kHz (`ladder.py`), harmonics 2 to 9 / noise in 0 to 20 kHz in dBFS:

| `triangular`, 24 bits | `triangular`, 20 | `shelf-5`, 20 | `slope-15`, 20 | `slope-15`, 24 |
| --- | --- | --- | --- | --- |
| −129 / −140 | −163 / −130 | −218 / −185 | −219 / −179 | −131 / −145 |

Fewer bits remove the distortion, the shaper removes the noise that costs; both are needed. With a ladder good to 19 bits the harmonics are at −213 dBFS with 19 bits set, −168 with 20 and −148 with 21. With **upper** bits wrong by 0.002 % and a tone at −20 dBFS, harmonics stay at −110 dBFS with every setting. We
tried two other made-up faults. A smooth bend that vanishes on the 20-bit grid went from −145 (24 bits) to −178 dBFS (20 bits); a jump at zero did not go away (−145 dBFS).

## Tried and left out

- One fourth-order shelf for the 88.2 kHz job: as good in 0 to 20 kHz, 6 dB worse as the ear weighs it. With so little room the noise must follow the ear, hence two steps.
- One fifteenth-order shelf instead of a slope: either a cliff at 20 kHz or 5 dB more noise in band.
- Three rectangular values instead of `bell`: as clean, less Gaussian (largest gap 0.012 instead of 0.007).
- A true Gaussian of 1/3 step instead of `bell-narrow`: the same levels, but a mean error of up to 0.036 step.
- Two zeros and two poles for `tilt-4`, three and three for `step-5`, nine zeros without poles for `step-9`: clearly worse fits.
- The usual exact way to make Gaussian numbers (ziggurat): needs tables, and its time varies from sample to sample.
- A Gaussian of half a step, the textbook width: a mean error of 0.0023 step and 0.2 dB of noise modulation. 0.65 step is the first in steps of 0.05 that keeps both under 0.0001 step and 0.01 dB.
- Taking out the whole-number part before the loop, so that small feedback values are never added to a 31-bit number. It works; computing the error from the output gives the same words, and is faster.
- A counter of clipped words. The shared `Quantiser` type has no place for it; the limiter before it counts instead.

## Open

- Shaping that follows the music was not tried.
- The generator runs in digital silence. There is no timed mute.
- Where a player's `slope` should rise depends on the DAC's own output filter. A shaper made for one measured DAC could do better than any here ([our survey](../research/dsp/06-dither-noise-shaping/optimal-high-rate-shapers.md)).
