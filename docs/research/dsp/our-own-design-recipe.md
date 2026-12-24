# Recipe: the chain we would design from scratch

Two parts for a player that upsamples 44.1 and 48 kHz music to 705.6 or 768 kHz, compared with HQPlayer's sinc-Mx and LNS15 as measured from outside. They are independent: take either alone.

| Part | For comparison | This design | Gain on paper | Price |
|---|---|---|---|---|
| Filter, 44.1/48k sources | sinc-Mx, about a million taps | Kaiser, 12,207 taps | pre-ringing above −100 dB 5 ms instead of 160; delay 9 ms instead of 743 | gentler cutoff: keeps most of 21.0 to 21.5 kHz, which sinc-Mx cuts |
| Noise shaper | LNS15 | order 4 (first choice) or order 7 | order 4: −48 dB in the audio band for 3.5 dB more in total. Order 7: −110 dB in band for 10 dB more in total | order 7 needs more headroom (§2) |
| Convolution | 64-bit FFT | the same | none needed | – |

For sources of 88.2 kHz and more nothing was designed here. Nothing here is known to be audible, and at 24 bits every one of these shapers is far below
every DAC's own noise ([README.md](README.md), conclusions 4 and 6).

## 1. The filter
[`02-fir-design-long-filters/short-filter-recipe.md`](02-fir-design-long-filters/short-filter-recipe.md): the taps, their checksum.

## 2. The shaper
Both come from the optimisation in [`optimal-high-rate-shapers.md`](06-dither-noise-shaping/optimal-high-rate-shapers.md) §3 (order 4 is its P3, order 7 its P2).
`06-dither-noise-shaping/scripts/shaper_recipe.py` makes the coefficients and checks them (seconds; needs numpy, scipy).

Designed at 705.6 kHz for 0 to 20 kHz; at 768 kHz use the same numbers. **At 352.8 or 384 kHz they are wrong:** design again with `NTF_FS=352800`.

**The loop,** one per channel. `x` = the sample clamped to ±1.0 (by two comparisons that also catch a NaN) times the scale: 2^23 − 1 − 16 steps for order 4,
2^23 − 1 − 32 for order 7. `d` is the triangular dither in ±1 step, `s1` and `s2` each section's state:

```
v = x;  for each section in order:   v = v + s1
q = round half to even (v + d)            the output word
u = q − v
for each section in order:   y = u + s1;   s1 = b1·u − a1·y + s2;   s2 = b2·u − a2·y;   u = y
```

Plain doubles, each line left to right, no `mul_add`. Another order gives noise just as good but different words, and then the check in §3 fails.

**Order 4**

| b1 | b2 | a1 | a2 |
|---|---|---|---|
| −1.9748635613294194 | 1 | −1.8800555664520902 | 0.96612275645314705 |
| −1.9953299132382045 | 1 | −1.2254950572306615 | 0.507021643051912 |

**Order 7**

| b1 | b2 | a1 | a2 |
|---|---|---|---|
| −1.9711397347427437 | 1 | −1.8478873119811914 | 0.99153659607878586 |
| −1.9815616703042094 | 1 | −1.7097760623807869 | 0.94226345774477216 |
| −1.9941867639646418 | 1 | −1.0782289711767747 | 0.66644054851937851 |
| −1 | 0 | 0.11669630639439353 | 0 |

**Checked 2026-12-23** by running the loop above with exactly these numbers, 24 bits, a 997 Hz tone at −16 dBFS (`06-dither-noise-shaping/scripts/shaper_recipe.out`).
Decibels are against the same word with plain dither:

| | noise in 0–20 kHz | total noise | worst-case error | headroom needed |
|---|---|---|---|---|
| order 4 | −48.0 dB (−202 dBFS) | +3.5 dB | 8.5 steps | 16 steps |
| order 7 | −110.3 dB (−264 dBFS) | +10.0 dB | 24.3 steps | **at least 25 steps** |

16 free steps are not enough for order 7: a full-scale signal at 0 dB could run past the top of the word and wrap. Give order 7 a scale of its own.

**In your own program:** keep separate state per channel, clear it at each start, and refuse this shaper unless the output runs at 705.6 or 768 kHz: the coefficients are wrong at any other rate.

## 3. Check before offering it
1. The filter: its recipe's §3.
2. The shaper: your version must give the same words as `shaper_recipe.py`'s `run` for the same input and dither.
3. With the options off, every existing test still passes: the default output must not change by one bit.
