# Listening tests: only what topic 05 leaves to this topic

1. Topic 05 owns the protocol (`05-psychoacoustics-audibility/listening-test-methodology.md` §8). This page adds stopping rules, null results and the
   two checks that come before any test.
2. No listening test starts before a null shows that the two versions differ, by how much, and in which band.
3. A sequential test stops early in most cases and keeps the error rate. Peeking at an ordinary ABX score does not.
4. "Not heard" is only a result with an upper limit attached, and after free stopping the ordinary limit is wrong. Use the anytime-valid one: 20 of 40 allows a difference heard on up to 45 % of trials.
5. A positive control is part of the test. Without one a null says nothing.

**Contents:** 1 Before the test · 2 Which task · 3 Sequential testing · 4 What a null rules out · 5 Order of the tests

## 1. Before the test

1. Take both versions as the engine sends them to the receiver. Null them (`null-and-bit-exact.md`). If the largest band difference is below the DAC's
   noise (−116 to −121 dBFS in 20 kHz for the R26), stop: no listener can hear it through this DAC.
2. Check for tells: equal level within 0.1 dB, equal start time, no click at the switch, equal latency. Long and short filters differ by up to 0.7 s
   of latency (topic 02). Pre-rendered files of equal length and start remove the problem, and need no switch in the host (`experiment-plan.md` L1).

## 2. Which task

Use two intervals and one question ("which one is the processed one?") once the listener knows what to listen for. For the same small
difference (d' = 1) this needs 23 trials, against 42 to 228 for ABX depending on the listener's strategy (topic 05 §2, computed there). ABX is right only
while the listener does not yet know what the difference sounds like.

**Draw the order with a fair coin for every trial, and log the order with each answer.** With a fresh coin the count of right answers follows the binomial law under guessing, however strongly the listener leans to one answer (a). A lean then costs power, not validity: at d' = 1,
leaning by c = 0.5 lowers the score from 0.76 to 0.73 and needs 28 trials instead of 23. A fixed list that happens to be uneven is not safe: a guesser who says "A" nine times in ten passes "14 of 20" in 43 % of tests if A was right 14 times (computed, `scripts/abx_sdt_check.py`).
The logged pairs also give d' and the lean c, which Boley and Lester recommend reporting [boley2009].

**Their paper checked.** Its worked example (hits 0.6, false alarms 0.2, d' = 1.765 by the "differencing" rule) agrees with topic 05's formula for a listener who compares X with A and B: 1.763. Three things in it should not be copied:
- **Table 2, the scores needed "for 95 % confidence", is one too low in every "at least" entry.** It accepts 8 of 10, 11 of 16 and 14 of 20, whose chances under guessing are 5.5, 10.5 and 5.8 %. The correct scores are 9, 12 and 15. Accepting its "at most" row as well brings the false alarms to 7 to 18 %.
- **The variance formula for d'** divides by z² where the squared normal density belongs. The example comes out nearly right by luck (standard error 0.28 either way); near a rate of 0.5 the printed form runs to infinity.
- **"Fewer trials" by detection theory.** It corrects for a lean; it does not create information. The number of trials is set by d' and the task, as in the paragraph above.

## 3. Sequential testing

Wald's test adds log(p₁/0.5) for each correct answer and log((1−p₁)/0.5) for each wrong one. It stops at log((1−β)/α), "heard", or at log(β/(1−α)), "not heard at
this strength" [nowak-sprt] (a). With α = 0.05, β = 0.2 and p₁ = 0.75:

| | value |
|---|---|
| a correct answer adds | 0.405 |
| a wrong answer adds | −0.693 |
| stop, heard, at | +2.77 (at best 7 correct in a row) |
| stop, not heard, at | −1.56 (at worst 3 wrong in a row) |

A script can apply this rule and keep the score hidden until it stops. Exact values with a cap of 60 trials, where reaching the cap counts as "not heard" (`scripts/listening_sequential.py`):

| Aimed at (p₁) | Fixed test | Sequential, nothing audible | Sequential, truly p₁ | False alarms |
|---|---|---|---|---|
| 0.70 | 37 trials | 18 on average | 26 | 4.3 % |
| 0.75 | 23 | 12 | 17 | 4.5 % |
| 0.80 | 18 | 8 | 11 | 4.9 % |

Power is 80, 85 and 86 % against 80 aimed at. The thresholds are Wald's, as derived in [nowak-sprt]; the cap costs almost nothing.

**Peeking.** Watching an ordinary ABX score after every trial and stopping at the first p < 0.05 gives more false alarms the longer one is willing to go on: 9 % within 16 trials, 11 % within 25, 20 % within 100, 25 % within 200.

**A test that allows any stopping.** Instead of one aimed-at p₁, average the likelihood ratio over all p above one half, and call it "heard" when the average passes 20. The false-alarm rate then stays under 5 % whatever the stopping rule, tiredness included (Ville's inequality
[ramdas2023]) (a). Within 40 trials its power is 79 % at p = 0.75 and 94 % at 0.80; within 60, 92 and 99 %. It costs a few more trials than Wald's test and needs no guess of the effect. It is the better default for one listener at home.

**Lapses.** A listener who answers at random on 10 % of trials turns p = 0.75 into 0.725: the 23-trial test falls from 80 to 72 % power and needs 30 trials. Plan for it; topic 05 asks for at least 40 trials for the same reason.

## 4. What a null rules out

The upper 95 % limit on the proportion correct, p, converts to "heard on at most 2p − 1 of trials" (if every trial is either heard or guessed). Which limit applies depends on how the test stopped.

| Score | number of trials fixed in advance: p, heard on at most | any stopping rule: p, heard on at most |
|---|---|---|
| 10 of 20 | 0.70, 40 % | 0.80, 59 % |
| 20 of 40 | 0.64, 28 % | 0.73, 45 % |
| 30 of 60 | 0.61, 23 % | 0.69, 39 % |
| 50 of 100 | 0.59, 17 % | 0.65, 31 % |
| 200 of 400 | 0.54, 8 % | 0.58, 17 % |

The right-hand column is a confidence sequence [howard2021], computed here with a uniform mixture. The left-hand one must not be quoted after a sequential stop: if the truth is p = 0.75 and Wald's test ends with "not heard", the ordinary limit excludes the truth in 60 % of those
cases (computed). The first version of this page made that mistake.

A claim of "no audible difference" therefore states its limit and its stopping rule. For one listener and one room it says nothing about others.

## 5. Order of the tests

Largest predicted difference first, because after a null there the smaller ones have little left to show. Testing in a fixed order and stopping at the first "not heard" keeps the chance of any false claim at 5 % for the whole series, with each test at 5 %
[dmitrienko2010] (a). The price is power: at 80 % each, two in a row succeed in 64 % of cases, three in 51 %, five in 33 %.

1. **Positive control:** a difference topic 05 lists as audible, at a level near its threshold.
2. **NOS-like against sharp filter** (droop of 3 dB at 20 kHz, images): the largest real difference any filter choice makes.
3. **Length and phase:** short, long and minimum-phase filters with the same passband.
4. **Shaper choices:** only if the digital or analog reading shows a difference above the DAC's noise. At 24 bits none is predicted.
