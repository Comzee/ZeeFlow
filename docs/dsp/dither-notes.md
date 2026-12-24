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

Digitised from plots, ±1.5 to 2 dB, 0 to 20 kHz / peak. Archimago measured [through a DAC in 2019](http://archimago.blogspot.com/2019/02/measurements-look-at-hqplayer-325.html) and [digitally in 2022](http://archimago.blogspot.com/2022/02/using-mele-mini-pc-for.html). The 2022 plots do not state their rate; 192 kHz is inferred from the shape of one curve. The LNS15 row is GoldenSound's plot ([above](#slope-5-and-the-published-fifteenth-order-curve)): the in-band figure is that of a four-pole fit to it.

| Public name | Rate, kHz | Published | `shelf-*`, `slope-4/15` | `peak-1`, `fir-4`, `deep-*`, `slope-5` |
| --- | --- | --- | --- | --- |
| NS1 | 88.2 | −7.2 / 13.5 | −2.1 / 6.0 | −6.0 / 13.5 |
| NS4 | 88.2 | −4.9 / 9.1 | −5.2 / 8.0 | −7.6 / 9.6 |
| NS4 | 192, 2022 | −6.3 / 2.5 | −17.2 / 8.0 | |
| NS5 | 352.8 | −9.1 / 5.8 | −30.4 / 5.0 | −35.4 / 6.9 |
| NS9 | 192, 2022 | +3.8 / 12.0 | −25.9 / 8.0 | |
| NS9 | 352.8 | −12.4 / 8.8 | −52.3 / 8.0 | −34.7 / 11.9 |
| LNS15 | 705.6 | −48.1 / 16.0 | −49.2 / 9.8 | −48.0 / 16.1 |

The published in-band values at 352.8 kHz may be the noise of the converters used, so the true ones could be lower.

**Remarks on public claims**

- **Rectangular dither** one step wide must measure 1.8 dB below triangular. The 2019 test shows 2.3 dB above. A rectangle two steps wide gives +2.2 dB, so that is probably what was used. It avoids distortion, but its noise still varies by 3 dB.
- **The published Gaussian (−1.6 dB) and "shaped" (−2.5 dB in all) dithers are too quiet to be clean.** Below the total of triangular dither, mean and power of the error cannot both be independent of the signal (Wannamaker, theorem 4.11). A Gaussian that quiet has sigma 0.31, 3.9 dB of noise modulation, and distortion near −116 dBFS at 16 bits.
- The 2022 levels (+6.1, −2.8, −15 dB) contradict the 2019 ones and cannot all come from one rounding step, whose own error is −4.8 dB.
- "Correcting the linearity errors of ladder DACs" holds for the lowest bits, which the setting leaves unused. Errors of the upper bits stay.
- That more than 24-bit resolution in the audio band is possible with few bits is true digitally: `slope-15` with 20 bits at 705.6 kHz has −179 dBFS, triangular with 24 bits −154. No analogue output reaches either.

## Checks

- **Words**: ten options, then sixteen, against separate 60-digit arithmetic (`reference.py`): all equal. An earlier check with 110 digits and three word lengths (7,680 words) was equal too.
- **Low level** (16 bits): a −110 dBFS tone, a tenth of a step, comes out at −110.0 ± 0.3 dBFS with every dither and shaper, harmonics lost in the noise. Rounding alone returns silence at −110.
- **Constant inputs** of 0, 1/256, 1/4, 1/3 and 1/2 step: no line more than 2 dB above the noise (`no_idle_tones`). Noise power at 0, 1/4 and 1/2 step is equal within 1 %, except `rectangular`: 0, 0.19 and 0.25 step².
- **Music-like signal** (noise bursts eight times a second with a bass tone): the same noise as with a tone, within 0.1 dB, for every shaper. A tone at 20 kHz near full scale changes nothing either.
- **Full scale**: at exactly 0 dBFS the noise in 0 to 20 kHz (16 bits) rises to −18 (`shelf-5`, `deep-5`), −16 and −14 (`shelf-9`, `deep-9`), −15 and −13 dB (`slope-15`, `slope-5`), because the clipped crests are not shaped.
- **Largest error in steps**, for any input for ever, is 1.5 times the sum of the filter's impulse response: `shelf-1` 3.0, `fir-4` 5.0, `slope-4` 6.2, `shelf-5` 7.1, `peak-1` 7.1, `deep-5` 8.0, `slope-15` 9.7, `shelf-9` 12.6, `slope-5` 13.5, `deep-9` 16.2. 0.01 dB of a 16-bit word is 37 steps.
- **Garbage**: NaN, infinities, random bit patterns, tiny numbers, square waves above full scale, then music: the error keeps to these bounds during and after.
- A **window warning** for your own measurements: a Blackman-Harris window does not end at zero, and leaks enough to lift the deepest part of `slope-5` by 64 dB. A Hann window to the third power does not.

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
- The usual exact way to make Gaussian numbers (ziggurat): needs tables, and its time varies from sample to sample.
- A Gaussian of half a step, the textbook width: a mean error of 0.0023 step and 0.2 dB of noise modulation. 0.65 step is the first in steps of 0.05 that keeps both under 0.0001 step and 0.01 dB.
- Taking out the whole-number part before the loop, so that small feedback values are never added to a 31-bit number. It works; computing the error from the output gives the same words, and is faster.
- A counter of clipped words. The shared `Quantiser` type has no place for it; the limiter before it counts instead.

## Open

- Shaping that follows the music was not tried.
- Dither runs on in digital silence. Some players mute it after a while.
- Where a player's `slope` should rise depends on the DAC's own output filter. A shaper made for one measured DAC could do better than any here ([our survey](../research/dsp/06-dither-noise-shaping/optimal-high-rate-shapers.md)).
