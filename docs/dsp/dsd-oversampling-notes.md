# Notes to the steps up to DSD

Derivations and measurements behind [the page](dsd-oversampling.md). `Fi` is the rate the chosen filter delivers, `up/down` the ratio of a step, `f` a frequency in units of `Fi`, `b` the edge of the music in the same units (1/32 for a 44.1 kHz source at 705.6 kHz).

## What must be removed

Putting `up − 1` zeros after every sample repeats the music around every multiple of `Fi`: the images lie in the bands `k − b .. k + b`, k = 1, 2, … Between the bands there is nothing. One running sum of `up` samples has the gain `sin(πf) / (up · sin(πf/up))`: a zero on every k. N of them in a
row are the classical comb (CIC, B-spline). All its zeros sit in the centre of each band, where the least is needed: the bands are worst at their edges.

## Where the zeros go

Multiply the j-th running sum by a slow complex wave, and its zeros move from k to k + w_j. At the image k + d of the music at d, once the passband has been made flat,

    R(k + d) = product over j of  sin(π(d − w_j)/up) / sin(π(k + d − w_j)/up)

For a large `up` this is P(d) / P(k + d) with the polynomial P(x) = Π(x − w_j). The numerator should be small for all |d| ≤ b at once. Among all polynomials with leading coefficient one the Chebyshev polynomial has the least maximum on an interval, so

    w_j = b · cos((2j − 1)π / 2N)

The worst case is the edge nearest the music, k = 1, d = −b:

    images down by about  N · 20 log₁₀((1 − b)/b) + 6.02 (N − 1)  dB

The 6.02 (N − 1) dB are the gain over the plain comb: 48 dB for N = 9, for nothing. For a small `up` the sines are kept (`rejection_db`). N is odd, so that one zero sits exactly on k and a constant stays a constant. Law and exact response agree (`order_and_band.py`, up = 128):

| Edge of the music, b | N | Law | Exact |
| --- | --- | --- | --- |
| 1/32 (16x) | 5 / 7 / 9 | −173.2 / −244.9 / −316.6 | −173.3 / −245.0 / −316.7 |
| 1/16 (8x) | 9 / 11 | −259.9 / −318.9 | −260.3 / −319.4 |
| 1/8 (4x) | 13 / 15 | −292.0 / −337.8 | −294.3 / −340.6 |
| 1/4 (2x) | 21 | −320.8 | −336.1 |

## The taps

The offsets come in pairs +w and −w. With θ = 2πw/up, two running sums turned by +θ and −θ, one after the other, have the real impulse response

    sin(mθ) / sin(θ),   m = 1, 2, …, up, …, 2, 1

which is positive, because θm ≤ 2πb < π. The comb is the convolution of (N − 1)/2 such pairs with one plain running sum: positive, symmetric, without ringing. Sums of positive numbers lose nothing to cancellation. The finished taps are within 2.6·10⁻¹⁶ of the largest tap of their exact values (`check_tables.py`, against
the definition in 80-bit arithmetic, 118 designs). Over all of them the worst image is −300.1 dB, the largest ripple 9.6·10⁻¹¹ dB. Sine and cosine use only `+ − × ÷`, so the tables have the same bits everywhere.

## Making it flat

The comb droops: 0.13 dB at the edge for b = 1/32, 0.6 dB for 1/16, 3.4 dB for 1/8, 20 dB for 1/4. A short symmetric filter at the low rate undoes this. Its gain is a polynomial in `u = 2 cos(2πf) − 2`, the gain of the second difference `x[n−1] − 2x[n] + x[n+1]`:

    gain = 1 + u · q(u)

and q passes through `(1/G − 1)/u` at Chebyshev points of the band, G being the comb's gain. Terms are added until the product is flat within 10⁻¹⁰ dB: 4 for b = 1/32, 6 for 1/16, 8 for 1/8 (9 to 19 taps). At u = 0 the gain is one by construction. With two steps, G is the product of both combs and one filter serves both. Outside the music
the product never exceeds one, so nothing the chosen filter left over is amplified.

We first ran this filter as a chain of differences, which rounds a little less than plain taps (their magnitudes sum to 60 for b = 1/8). Plain taps do as well: the difference lies below −270 dB.

## Leftovers of the chosen filter

A tone at f that the chosen filter let through, and its image at 705.6 kHz − f, in dB of the tone (44.1 kHz source; `leftovers.py`):

| f, kHz | 24.1 | 30 | 44.1 | 60 | 88.2 | 120 | 176.4 | 250 | 300 | 352.8 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| kept | 0 | 0 | 0 | 0 | 0 | −0.01 | −0.3 | −3.1 | −8.3 | −17.8 |
| image | −289 | −257 | −217 | −188 | −153 | −125 | −86 | −50 | −32 | −18 |

## What a modulator does with images

A stand-in one-bit modulator (error feedback, signal gain one; order 5 with a noise gain of 1.4, order 7 with its corner at 200 kHz), 19 kHz at 50 % modulation, dB of that tone. Both rates rerun by us on the shared engine:

| Step | Image going in | DSD256: coming out, order 5 / 7 | DSD2048: coming out, order 5 / 7 | Noise to 20 kHz, DSD256, order 5 / 7 |
| --- | --- | --- | --- | --- |
| samples held | −31 | −33 / −32 | −31 / −33 | −163.3 / −180.3 |
| lines between them | −62 | −49 / −48 | −62 / −56 | −162.4 / −179.6 |
| 3 running sums | −93 | −47 / −47 | −94 / −60 | −162.6 / −179.3 |
| 5 running sums | −156 | −50 / −48 | −113 / −60 | −163.1 / −179.3 |
| spread comb | −324 to −329 | −48 / −50 | −110 / −60 | −162.9 / −180.2 |
| polynomial | −325 to −329 | −48 / −50 | −110 / −61 | −162.6 / −179.8 |

Below about −50 dB at DSD256 "coming out" is the loop's own noise in the bins of the image. That noise, in the 44 kHz around 705.6 kHz:

| | DSD64 | DSD128 | DSD256 | DSD512 | DSD1024 | DSD2048 |
| --- | --- | --- | --- | --- | --- | --- |
| order 5 | −6 | −15 | −23 | −31 | −60 | −93 |
| order 7, corner 200 kHz | | | −24 | −33 | −39 | −43 |

The highest stable 19 kHz tone does not depend on the step either (0.63 to 0.68 for order 5 at DSD256, in no order). A loop with feedback of the signal would weaken an image, but only above its corner.

We asked the same with a first-order loop and two faults put in on purpose: a 1 % image at 24.1 kHz, as a leaky chosen filter would leave it, went through from −40.0 to −39.9 dB at every rate; held samples at DSD2048 from −30.7 to −30.7. A warning: at DSD64 the clean step's spectrum *after* the
modulator can look worse at 685.6 kHz than the crude one's, because the loop's own noise falls there by chance. Judge a step before the modulator.

## Tried and not taken

- **Half-bands**, folded: 11 multiplications against 9, seven passes. **Recursive half-bands**: cheaper still, but they bend the phase.
- **Two steps inside a family** for hi-res sources (4 and then 32): 9.5 multiplications instead of 15 on paper, the same time in practice.
- **Six points at 8x** for the polynomial leave an image at −144 dB, twelve −268 dB.
- **Down from an arbitrary higher DSD rate** risks folding back what the chosen filter left. The short 4× case below assumes the first filter has cut everything above the original Nyquist frequency.

## Remarks on public claims

- "Minimum 16x" (HQPlayer's [manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.6) is no condition for quality; from 8x or 4x the same purity costs 2 to 6 taps more.
- "From 192 dB to 300 dB" for its filters (HQPlayer's author, [Roon forum, 2021-10-09](https://community.roonlabs.com/t/92296/114)): the [Sautium atlas](https://sautium.net/hqplayer/atlas/) confirms at least 165 dB for the deep ones, the floor of that measurement. More can only be seen in a 64-bit output, as here.
- US patent 7,890,563 (sample-rate conversion with coefficients shared across channels) was looked at and does not concern this. We know of no other, and made no legal search.

## Choosing the rate

At 48 and 192 kHz, 16 times the source gives 768 kHz and 3.072 MHz, the examples from [J. Laako](https://community.roonlabs.com/t/261032/1115). At 8 kHz the compact rule would ask the first filter for 128×. The Kaiser design refuses this. Asking for 16× gives 128 kHz and preserves the same 1/32 band as 44.1 to 705.6 kHz.

Where 16× exceeds the output, halve it until it fits or the first rate is four times the source. The comb needs at least four because its widest band is 1/8, half the source divided by four. Sometimes even this is above the final rate. With 1.4112 MHz PCM to 2.8224 MHz DSD, for example, the first filter removes images at 5.6448 MHz and the second takes alternate samples. This is safe for the original band if the source rate is at most the output rate. The same assumption is needed for a step across families which goes slightly down. The selected filter determines the rejection outside the original band. A filter with a long transition can let some of that through.

## Unusual ratios

For rates A to B the numerator after reduction is B / gcd(A,B). It counts phases. Through 640 phases the direct comb designer is practical. Its pair convolutions cost roughly the square of this number. A Lagrange table costs only the number of phases times the number of neighbours. It also works with one phase for plain decimation.

For a large numerator take the lowest clock B obtainable by halving the output while staying at or above the intermediate rate, or the output itself for a short ratio. If needed raise A by successive doublings until the reduced numerator is at most 65,536. Each doubling removes a factor of two from the numerator while it is even. The odd part of either DSD clock is small. The main table then occupies at most 65,536 × 40 × 8 bytes (20 MiB) plus alignment to a whole number of output samples. This is a design budget for one table. The plan has its own work buffers. Make up any large remaining power of two in factors of 128, the 16× to 2048× step already used with CD sources, leaving a final step of at most 640 phases.

For 44,099 Hz to 12.288 MHz the first rate is 705,584 Hz. The bridge is 768,000 Hz. The fraction reduces to 48,000 / 44,099 and the final step is 16×. The small correction at the first rate undoes only the combs. A comb with order n has n(up − 1) + 1 taps, so its order can be recovered directly from the table. Each polynomial stage meets its own error bound without correction.

`large_prime_ratios_and_short_first_stages` feeds the second stage one sample at a time at 90 % of source Nyquist. With 8,000, 44,099, 48,001 and 191,999 Hz to 12.288 MHz it checks the length and a pointwise error below 3·10⁻¹¹ after allowing for delay. `high_rate_pcm_also_reaches_dsd64` takes 1.4112 and 1.536 MHz PCM through both stages to all twelve DSD clocks.
