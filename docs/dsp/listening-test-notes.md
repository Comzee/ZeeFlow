# The blind listening test: notes

What we found out beyond [listening-test.md](listening-test.md).

## The stopping rule

The lead is right minus wrong answers. A guesser may reach "heard" in 5 % of tests, all looks together. The question: which limits find a listener right in 70 or 80 % with the fewest rounds?

A test of at most N rounds is a finite tree. For every point (round, lead) let the unknowns be the shares of tests that stop there as "heard", as "not heard", or go on. Then the errors and the mean number of rounds are linear in the unknowns, and the best of **all** rules is a linear program. Its solution is the bound. It is a pair of limits, except in one or two places where it tosses a coin; rounded to the safe side there, it is the rule in the program.

[`stopping_rules.py`](../../host/engine/crates/blind/design/stopping_rules.py), exact sums, no simulation; at most 40 rounds:

| Rule | Guesser told "heard" | Found at 70 % | at 80 % | Mean rounds at 50 % | at 80 % | Mean of the two | Least possible with the same errors |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 40 rounds, then count (what [testing it yourself](../concepts/what-matters.md#testing-it-yourself) says) | 4.03 % | 0.81 | 0.99 | 40 | 40 | 40 | |
| Wald's ratio, aimed at 70 %, cut at 40 | 3.78 | 0.69 | 0.97 | 16.8 | 16.9 | 16.8 | 14.6 |
| the same, aimed at 75 % | 4.38 | 0.63 | 0.93 | 11.4 | 14.1 | 12.8 | 11.7 |
| averaged ratio over 20 (Ville's bound, an e-value): valid for any length | 2.38 | 0.56 | 0.94 | 39.4 | 18.3 | 28.9 | 12.5 |
| **this program** | 4.86 | 0.77 | 0.98 | 17.8 | 17.0 | **17.36** | **16.54** |

- The e-value rule lets one go on for ever, and pays with a quarter of the finds. A person at home does not go on for ever.
- **Patience.** The optimum gives up after two wrong answers at the start, and nobody would accept such a verdict. Ours asks for 8 to 15 rounds before "not heard" and for 6 before "heard". That and the whole numbers are the 5 % between the last two columns.

## Two chains at once, or two finished versions

| | Two live chains | Finished versions in RAM |
| --- | --- | --- |
| Load during the test | both, all the time; a difference in load remains | none of either |
| Filters slower than real time | impossible | possible |
| What the model has judged | something like what is played | the very words |
| Match in loudness | known only after the passage | measured on the passage |
| Price | twice the processor | waiting, memory, passages of 30 s at most |

"In step to the sample" holds by construction: both are read at the same index.

## The switch

Loud 50 Hz tone, 32-bit words, what a switch leaves above 2 kHz:

| Blend of 20 ms | dBFS |
| --- | --- |
| half a cosine, versions of different phase | −79.4 |
| **x − sin(2πx)/2π** | **−115.4 or less** |

A blend of two versions with different phase passes through a sum that is neither. The model measures that ("blend"); above −6 dB every press dips into silence. Between versions that are the same nothing is changed at all, not even the last bit: new dither during the blend would mark the switch in a recording.

**A shaper that adds a constant**, such as [`ladder-lifted`](ladder.md), lets go of it in the silence behind the passage. Its version therefore begins without it, and it comes in over 50 ms: begun with it, every repeat would start with a step 11 dB over the threshold. A switch to it takes 20 ms, which by the same reckoning stays 18 dB under the threshold.

## Equal loudness

- **By the model, not by peak or by effective value.** A shaper that moves noise to 100 kHz raises the effective value and not the loudness.
- **The broadcast rule differs** on music that one version clips and the other does not: 1.99 LU on a made-up track. It weighs the lows and the highs otherwise than an ear at this level. We match by the model and show both.
- **Turning a finished version down** would shift its dither. Each version is therefore made again in its own chain at the new level, up to ten times, until 0.02 dB or less are left. A limiter gives back part of what a version is turned down by: from 5.3 dB of difference it took seven. If more is left in the end, the preparation says so and there is no test.

## The model

Three views, because one alone was wrong in a known case:

| Passage (44.1 kHz) | Beside the music | The same in 6 ms | Level of a band |
| --- | --- | --- | --- |
| 0.2 dB softer | 0.0 | −1.5 | +0.2 |
| noise of 13 bits | −0.4 | −0.6 | −25.9 |
| a click ahead of a beat | **−18.4** | −0.5 | **−60.6** |
| a tone of 3 kHz at −95 dBFS under music | −19.1 | −21.9 | −49.5 |
| 5 frames late (0.1 ms) | **+35.8** | +35.8 | −15.3 |

- The long view misses the click, the level view misses noise under music, and the views of the difference make much of a mere delay.
- Written twice, once in Rust and once from the formulas in numpy ([`ear_reference.py`](../../host/engine/crates/dsp-hearing/design/ear_reference.py)): equal within 0.002 dB on twelve passages.
- **The silence counts.** The loop has 0.25 s of silence as the chain makes it. Plain 16-bit dither against `slope-15`: +32 dB there and +18 in soft music; under loud music −11, and +23 in the silence. The report now has the figure for the music alone, and the page says so when a difference lives only in the silence.

## Several tests

Holm's rule by itself was the first version and wrong in practice: a test that may stop early stops at a chance of 1 in 128 or so, and among seven tests or more that is never enough. In a simulation **no** true finding stood. Tests of the same two settings now count together by Fisher's rule before Holm's is applied ([`tests/several.rs`](../../host/engine/crates/blind/tests/several.rs), 4000 sets of tests of at most 25 rounds):

| Listener | "Heard" in the first test | It stands among ten | After the same test once more |
| --- | --- | --- | --- |
| hears nothing | 4.6 % | 0 | 0.1 % |
| right in 70 % | 50.2 | 0 | 8.5 |
| right in 80 % | 84.5 | 0 | 36.6 |
| right in 90 % | 98.4 | 0 | 78.6 |

The zeros are those of ABX with 25 rounds, which ends at 1 in 128 at best. Among ten the first limit is 0.005: ABX of at most 40 rounds gets under it with 8 right answers from the start (1 in 256), of 60 with 9 (1 in 512), a preference test of 25 with 9 votes for the same one (1 in 256), of 40 or 60 with 10 (1 in 512). Such a finding stands by itself.

## Tried and dropped

- **Loudness by BS.1770 alone:** 2 LU beside the model on clipped music.
- **The largest difference between two waves as the measure of audibility:** a delay of 0.1 ms leads the list.
- **A fixed check of 0.5 dB, 16 kHz and 13 bits:** noise of 13 bits lay between −3.5 and +10 dB on our passages. The size follows the passage now.
- **A low-pass at 17 kHz as the easiest step:** many adults would fail it. It begins at 10 kHz at the latest.
- **The check as a gate** that keeps people out of the test: a missed step does not stop the test, it qualifies the result.
