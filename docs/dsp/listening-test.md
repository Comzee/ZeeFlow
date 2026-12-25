# The blind listening test

`Status: built and measured by us` (digital measurements and simulated listeners; the dialog was looked at in a browser, with a host that plays nothing; nobody has listened yet). Code: [`host/engine/crates/blind`](../../host/engine/crates/blind/src/lib.rs) (order, limits, figures),
[`dsp-hearing`](../../host/engine/crates/dsp-hearing/src/ear.rs) (the hearing model), [`dsp-seam/src/between.rs`](../../host/engine/crates/dsp-seam/src/between.rs) (the switch), [`core/src/listening.rs`](../../host/engine/crates/core/src/listening.rs) (both versions). Derivations and dead ends: [listening-test-notes.md](listening-test-notes.md). For other players: the [control API](../../player/control-api.md#listening-test).

It answers one question honestly: **do I hear the difference between these two settings, or do I only know which one is on?** The host plays a short passage over and over, as A, as B and as X, and X is one of the two. If you can say often enough which one, you hear it.

## How to take one

1. Play a track. Open the sound panel, pick what is to be different (filter, dither, format), and press **Compare blind**. The music pauses while the versions are made. In the next window you can also leave out a correction, take another limiter, or make B softer by 0.1 to 3 dB on purpose.
2. Let the host find the passage in which the two differ most, or play the track and press at its start and its end.
3. Read what the hearing model says. If it says "below the threshold everywhere, by 36 dB", you can save yourself the evening.
4. Choose the question and the length, and press Begin. First comes a short check with a difference you should hear. Then the rounds: listen to A, B and X as often as you like, and say which one X is.
5. The test ends by itself as soon as the answer is clear, and tells you what it shows and what it does not.

The amplifier plays what it played before, never louder. Still: set the volume before you prepare the test, because it can only go down while the test runs.

## The choices

| Choice | What you gain | What you pay |
| --- | --- | --- |
| **"Can I hear a difference?"** (ABX) | the strictest answer; says nothing about better or worse | tiring: X has to be held against A and B |
| "Which one do I like better?" | what you want to know in the end | finds less: with at most 40 rounds 67 of 100 steady preferences of 7 in 10, against 77; no preference does not mean no difference |
| 16 rounds at most | over in 7 minutes or less | finds a listener who is right 7 times in 10 in only 43 of 100 tests |
| 25 rounds | | 51 of 100 |
| 40 rounds | 77 of 100, and somebody right 8 times in 10 in 98 | up to 17 minutes |
| 60 rounds | 91 of 100 | up to 25 minutes, 13 to 33 rounds on average |
| "Loud (95 dB)" as the level in your room | the careful choice: the model misses less | it may announce a difference that you, listening softly, cannot hear |
| Passage found by the host | it looks at the whole track up to its last second, as far as 45 s of computing go, and at places spread over it first | it goes by the model, not by your ears |

In all lengths somebody who hears nothing is told "heard" in at most 5 of 100 tests.

## What the real parts come to

Measured on the words for the DAC at 705.6 kHz. A is `deep-linear`, `triangular`, `limiter-patient`, −10 dB. The music is made up, its loudest three seconds at 95 dB SPL. Figures in dB against the threshold of hearing: below 0 the model's best listener does not hear it.

| B has | Loud, clipped dance music | Notes that die away | What the model hears |
| --- | --- | --- | --- |
| `flattop-short` (flat, steep) | −36 | −32 | nothing |
| `least-ringing-44` | −34 | −32 | nothing |
| `gentle-linear` (−15 dB at 20 kHz) | **+10** | −17 | less treble at the very top, for young ears |
| `deep-minimum` (minimum phase) | **+32** beside the music, −14 in level | +29, −22 | only the turned phase: see below |
| `limiter-quick` | the same words | the same words | at −10 dB of volume no limiter has anything to do |
| `slope-15` in 24 bits | −39 | −28 | nothing |
| `slope-15` in 16 bits | −11 in the music, **+23** in silence | **+18** in the music, **+32** in silence | the hiss of plain 16-bit dither. Loud music hides it, the short silence between two repeats does not, and the page says which of the two it is |
| 0.1 dB softer | −6 | −6 | nothing |
| 0.5 dB softer | **+8** | **+8** | right in 86 to 88 % of rounds |

**The two views of phase do not agree.** A filter of another phase changes the wave a lot and the loudness of no band. The view "a sound beside the music" gives +32 dB, the view "how loud is each band" −14. Published tests find such differences hard to hear. The page therefore says "it may be heard" and leaves it to your ears; that is what the test is for.

## How it works

- **Both versions are finished before the first round.** Each chain runs over the passage, with a second of the music ahead of it, and the DAC's words stay in RAM. During the test only a switch between finished words runs. So neither the processor's load nor the time a filter takes can tell which one plays, and a filter that is too slow for your computer can still be compared. The price: 4 to 11 s of waiting for a track of 20 s, up to 45 s of searching in a long one, and memory: 170 MB for six seconds at 705.6 kHz, 850 MB for the longest passage of 30.
- **In step.** The delay between the two is found by correlation and taken off to one frame of the output, 1.4 µs at 705.6 kHz. `deep-minimum` came 4.25 µs late.
- **Equally loud.** The louder one is turned down in its own chain, before its limiter and its dither, until **our hearing model** finds both equal over this passage, to 0.02 dB or better; where that cannot be reached there is no test. That is equal by this model, not by every rule: with a filter that dulls the treble the broadcast rule (ITU-R BS.1770) still finds B 0.27 dB louder, and on music that one version clips and the other does not the two rules differ by up to 2 dB. From 0.2 dB on the page warns before the test that loudness itself may be what you hear.
- **Bass and treble that follow the volume** ([Loudness](loudness.md)) are those of the level of the test in both versions; what one is turned down by to match the other changes nothing in them. Turn the volume down during a test, and both come down as they are: with less bass than the lower level asks for, never with more.
- **The switch.** A press is heard after the same 200 ms, and the target's own buffer, each time. The two are blended in 20 ms; where both have the same word it is that word, so two equal versions pass through every switch bit for bit. If a blend would sound like neither of the two, as between filters of different phase, every press goes through 40 ms of silence instead, also a press on what plays already. On the page every press locks the buttons for the same 350 ms. **An answer counts only after X was heard**, not when it was asked for; that too takes the same time each time.
- **The order is locked.** It is drawn from the operating system's random source when you begin, and the page shows its SHA-256 checksum before the first round. In the end you get the text the checksum was made of, and can check it yourself. No answer, log or status of the host depends on what X is before that.
- **Stopping early without cheating.** Who looks after every round and stops when it looks good can prove anything. Here two limits are fixed for each round before the test: from the upper one it is "heard", at the lower one the test gives up. They come out of an optimisation that spends the 5 % of allowed luck over all rounds together. With at most 40 rounds that takes 11 to 24 on average, by how well one hears, in place of 40. No rule with the same errors can need less than 95 % of ours.
- **The check.** A known difference in three steps, each smaller than the one before: B softer (2, 0.7, 0.3 dB), or without its treble (above 10, 13, 16 kHz), or with a hiss (of 10, 12, 13 bits), whichever is most like the real difference. The model sets the sizes for your passage, about 20, 11 and 3.5 dB over the threshold; a missing treble stays plainer than that. Five right in a row pass a step, or 8 of 9. "Not heard" counts for something only if a step was passed.
- **What it costs while it plays:** at most 1.3 % of one core at 705.6 kHz stereo, with the rest of the program. No memory is allocated and nothing is waited for ([`tests/alloc.rs`](../../host/engine/crates/core/tests/alloc.rs), 200 switches in 10 s).

## What a result shows

| It says | It shows | It does not show |
| --- | --- | --- |
| **heard**, 16 of 20 | somebody who guesses does as well in 2 of 100 such tests, and you are right in 55 % of rounds or more | which one is better; that you would hear it in other music |
| **not heard**, 9 of 18 | you are right in at most 74 % of rounds here. The page gives the figure for your result | that there is no difference, or that nobody can hear it |
| not heard, **but this shows nothing** | the check was missed too, or left out | anything |
| **you like B better** | luck votes so one-sidedly once in so many tests | that others would |
| given up | nothing, however good it looked | |

**Several tests.** Ten tests of somebody who hears nothing give at least one "heard" in 39 of 100 cases. The player therefore writes every test down when it begins, also those given up, and counts those of the last 30 days together. "Can I hear a difference?" with at most 25 rounds never gives a finding that stands by itself among ten, because it ends before it is that sure. A longer one can: when the first 8 answers are all right with at most 40 rounds (1 in 256 by luck), or the first 9 with 60 (1 in 512). So can "which one do I like better" from 25 rounds on, when the first 9 or 10 votes all go the same way. When it does not stand, the page asks for the same test once more; the two then count as one. With X and at most 25 rounds a listener right in 90 % of rounds has a finding that stands after that in 79 of 100 cases, one right in 80 % in 37, one who guesses in 0.1. A person who repeats one comparison up to ten times and looks each time is misled in 7 of 100 cases, not 5.

## Does it give the right verdict?

Simulated listeners, 20,000 tests for each figure, against what the tables promise ([`tests/listeners.rs`](../../host/engine/crates/core/tests/listeners.rs)). "Told heard" in %:

| Listener | 16 rounds | 25 | 40 | 60 | Promised at 40 |
| --- | --- | --- | --- | --- | --- |
| hears nothing | 4.5 | 5.0 | 5.0 | 5.0 | 4.9 |
| is right in 70 % of rounds | 42.8 | 51.7 | 77.3 | 90.9 | 77 |
| hears 0.2 dB (right in 74.5 %), B 0.2 dB softer | 57.9 | 66.9 | 90.6 | 98.0 | |
| the same ears, both matched | 4.5 | 4.5 | 5.0 | 4.9 | |
| looks for a give-away in the time or the words | each switch comes 9600 frames after the press, each X is A or B to the bit; right in 12,917 of 25,856 rounds by the clock, 49.96 %, as guessing gives | | | | |

The listener who hears 0.2 dB was given the words that went out to the target. The one with the clock measured the host's answers over the network.

## What is refused, and why

- **A choice that waits for the next track.** A is to be what you hear, and that is no longer what the settings say. Use the choice at once or take it back.
- **Two output rates.** The DAC would change its clock at every switch, and that is heard. Choose a format both can have.
- **DSD on the way out.** Between two streams of bits there is no switch without a sound. Choose a PCM format for the test. DSD inside FLAC is not taken either.
- **A target that plays from its memory.** It has the whole track already.
- **Leaving out the limiter.** It protects your ears; take another one instead.
- **A passage over 30 s or under 2.** Five versions of it have to stay in memory, and long ones find less.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Double-blind comparator, ABX | W. L. Munson and M. B. Gardner, 1950; D. Clark, "High-Resolution Subjective Testing Using a Double-Blind Comparator", JAES 30, 1982 |
| Method: short loops, level to 0.1 dB, check, statistics | our surveys: [method](../research/dsp/05-psychoacoustics-audibility/listening-test-methodology.md), [statistics](../research/dsp/14-measurement-and-experiments/listening-statistics.md) |
| Looking after every round with fixed limits | A. Wald, *Sequential Analysis*, 1947; the limits themselves are new here: the optimum of a linear program, [`stopping_rules.py`](../../host/engine/crates/blind/design/stopping_rules.py) |
| Shares and luck of a test that ends early | stage-wise ordering, P. Armitage, 1957 |
| Many tests | S. Holm, 1979; R. A. Fisher, 1932. Counting repeats of one comparison as one test within Holm's rule is new here |
| Threshold of hearing | ISO 389-7:2005, less 10 dB for the best ears |
| Auditory filters | R. D. Patterson and others, 1982; B. R. Glasberg and B. C. J. Moore, 1990 |
| Masking 25 dB down, 1 dB in one band, loudness as the 0.23rd power | textbook (Zwicker and Fastl, *Psychoacoustics*); the strictest published figure each time |
| From audibility to the share of right answers | N. A. Macmillan and C. D. Creelman, *Detection Theory*, 2nd edition, 2005, chapter 9 |
| Second loudness | ITU-R BS.1770-5 |
| Checksum | NIST FIPS 180-4 |
| Finished versions in RAM, the equal-word blend, the silence on every press, the check that follows the difference | new here |

PEAQ (ITU-R BS.1387), the known model for judging codecs, was left alone: patents were declared on it, and we could not look up whether they have ended.

## Open

- **Ears.** Everything here was tested with simulated listeners. Whether the check's steps feel right, and whether the page is understood, only people can say.
- **Your age.** The model has the ears of 18 to 25 year olds, and better ones. Differences above 14 kHz are marked, since many adults do not hear so high.
- **Left against right.** The model hears each ear by itself. A difference in the stereo image can be heard a little earlier than it says.
- **Real recordings.** The music in the figures is made up. It has no reverberation, no voices and no long quiet movements.
- **Your DAC and your room.** The model judges the words that go out. What the DAC adds is the same for both, except where a DAC treats two signals differently, for example much noise above 20 kHz.
- **A forgotten test.** Ten minutes after the last press the music pauses, the memory is free again, and a test under way counts as given up. Until then the passage plays on, also with the page closed.
