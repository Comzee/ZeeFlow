# The best shaper for 705.6 kHz: three optimisation problems, stated and solved

**Summary.**
1. "Which shaper is optimal?" has no answer until one says what is minimised and what is held. Three problems are stated here and solved numerically at 705.6 kHz, 0-20 kHz.
2. Low orders are enough. For −48 dB in the band an order-4 filter needs 3.5 dB of total noise power, within 0.9 dB of the bound for any order; at 10 dB of total noise power an order-7 filter reaches −110 dB.
3. Even with all zeros at DC, order 5 with well-chosen poles reaches −82 dB at 16 dB of peak gain.

Contents
1. The three problems
2. Bounds and methods
3. Results
4. Does it matter?

---

## 1. The three problems
NTF monic, causal, stable, rational of order N. Over the frequency axis: `J` = mean of |NTF|² in 0-20 kHz, `P` = mean of |NTF|² over 0 to fs/2 (total noise power
relative to the plain dithered quantiser), `G` = max |NTF|. The budgets: **J = −48 dB, P = 10 dB, G = 16 dB**. J and G are what GoldenSound's published plots of
HQPlayer's LNS15 at 705.6 kHz show (fitted: −48.1 dB in band, peak 16.0 dB near 147 kHz; the readings are good to ±2 dB, [dither notes](../../../dsp/dither-notes.md#slope-5-and-the-published-fifteenth-order-curve)). P is a round example.

- **P1(N):** minimise J subject to G ≤ 16 dB. "The best use of a given peak gain."
- **P2(N):** minimise J subject to P ≤ 10 dB. "The best use of a given ultrasonic power."
- **P3(N):** minimise P subject to J ≤ −48 dB. "The cheapest filter that does a given job." For a player this is the one that matters.

## 2. Bounds and methods (computed here, `scripts/optimal_ntf.py`, `.out`)
- **Lower bounds** (no order limit) from the log-integral theorem: the best NTF is constant in band and constant outside.
- **FIR, exact:** for P2 the Lagrangian is a least-squares problem, minimised by linear prediction with weight 1 in band and δ outside. It is convex, so
  this is the global FIR optimum of each order.
- **Rational:** sequential quadratic programming over zero angles and stable pole pairs, ten starts per case. A local method: the values
  are *achieved*, hence upper bounds on the optimum. Every solution was re-checked on a grid of 80,000 frequencies and rejected if its peak exceeded the cap by 0.15 dB. A first run without that check
  returned impossible values at orders 9 and up (a total power above the peak power), from peaks hidden between grid points. P1 has no accepted solution above order 7.

## 3. Results

**Bounds:** P1 J ≥ −266 dB; P2 J ≥ −171 dB; P3 P ≥ 2.63 dB with G ≥ 2.88 dB.

| N | P1: J at G ≤ 16 dB | P2: J at P = 10 dB | P2, best FIR | P3: P / G / ‖h‖₁ at J = −48.0 dB |
|---|---|---|---|---|
| 2 | −46.8 | −45.9 | −40.5 (P 7.7) | 12.81 / 19.5 / 12.2 |
| 3 | −66.8 | −63.2 | −44.9 | 4.59 / 7.6 / 5.0 |
| 4 | −84.6 | −77.7 | −58.0 | **3.49 / 6.3 / 5.6** |
| 5 | −100.6 | −90.2 | −58.2 | 3.12 / 5.9 / 6.3 |
| 6 | −115.0 | −100.9 | – | 2.96 / 5.0 / 6.7 |
| 7 | −128.2 | −110.3 | −70.7 | 2.89 / 4.6 / 6.6 |
| 9 | – | −125.5 | −72.0 | 2.84 / 4.7 / 7.6 |
| 14 | ≤ −149.2 (from P2, whose G is 12.7) | −149.2 | −84.4 | 2.82 / 4.0 / 8.0 |
| ∞ | −266 | −171 | −171 | 2.63 / 2.9 |

Readings:
- For −48 dB in band, order 4 already costs only 0.9 dB more total noise than the bound. **Orders above 5 are worth 0.3 dB together.** The practical design is order 4 or 5.
- A second-order filter cannot do that job at a sane cost; a third-order one can.

**All zeros at DC, best poles, G ≤ 16 dB:** J = −58.7 (N = 3), −71.5 (4), −82.1 (5), −90.9 (6), −98.1 dB (7). Zeros at DC cost depth, but the poles matter as much.

**To build order 4 (P3) or order 7 (P2):** coefficients, loop and headroom are in [`../our-own-design-recipe.md`](../our-own-design-recipe.md) §2.

## 4. Does it matter?
At 24 bits, no: −202 dBFS against −250 dBFS cannot be told apart behind an analogue floor near −125. What can matter is the ultrasonic side: order 4 of P3 sends little noise
power to the DAC and swings few codes. That is measurable, but not known to be audible; experiment E3 settles it for our DAC.
The case for a good filter is stronger with a known-level loop or a 16 to 20-bit word, where code activity has a cost (`known-level-shaper.md` §6).
