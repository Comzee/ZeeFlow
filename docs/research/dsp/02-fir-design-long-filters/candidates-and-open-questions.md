# Candidate designs worth testing in our chain, and the open questions

**Summary.** Ranked candidates, each with what it would change, the number that predicts it, and the test that
decides it. The strongest: a right-sized 12,207-tap filter (763 per phase), specified here to the last constant, that matches
a million-tap filter cut at 21,025 Hz to −260 dB everywhere except in the 21.0–22.05 kHz band, with pre-ringing of 5 ms at −100 dB (sinc-Mx: 160 ms, measured) and 8.7 ms latency instead
of 743 ms (C1, computed here). A variant centred on Nyquist needs half as many taps and returns the input samples exactly, but leaves images of the top kilohertz (C1N). Every candidate here is an
*additional* filter beside the million-tap ones.

## Contents
1. Candidates (ranked)
2. Open questions in the literature
3. What would close each

## 1. Candidates

### C1. Right-sized interpolator: same output as a million-tap filter below 21 kHz, 86× shorter

**To build it:** [`short-filter-recipe.md`](short-filter-recipe.md) (not built, for now).

**Specification** (complete; `scripts/c1_spec.py` builds and checks it, output `scripts/out/c1_spec.out`):

| Item | Value |
|---|---|
| Ratio, rates | 16×, 44,100 → 705,600 Hz (48 kHz family: the same taps; every frequency below × 160/147) |
| Passband / stopband | 0–21,017 Hz to ±10^−13; from 22,050 Hz ≤ −260 dB |
| Cutoff (−6.02 dB) | f_c = 21,533.5 Hz |
| Length | N = 12,207 taps, odd, symmetric (Type I); 763 per phase (12,208 with one zero tap); centre c = 6,103 |
| Window | Kaiser, β = 28.0316 (= πD/2, D = 17.846), w(n) = I0(β√((1−r)(1+r)))/I0(β), r = (n − c)/6,103 |
| Taps | h[n] = 16·(2f_c/f_s)·sinc(2f_c(n − c)/f_s)·w(n), divided by Σh/16 so that the DC gain is exactly 16 (unity after interpolation) |
| Arithmetic | sinc argument reduced exactly mod 2; computed in ≥ 80 bits, one half mirrored, each tap rounded to double once |
| Latency | 6,103 output samples = 8.649 ms (a million taps: 743.0 ms) |
| Step overshoot | 1.0896 (a million taps: 1.0895; the 9 % Gibbs overshoot of any sharp filter) |

The *long filter* it is compared with below is our own: 1,048,559 taps, Kaiser β = 28.0316, cut at 21,025 Hz. Its corner and length are those
publicly known of HQPlayer's sinc-Mx (−3 dB measured at 21,024 Hz, 65,536 taps per input sample by the manual).

*Checked response:* passband error −260.0 dB, stopband −259.9 dB on a 2^22-point grid (the β = 28 first published here gave
−259.7/−259.6). At 20 kHz, 21 kHz and 21,017 Hz the gain is 1 to better than 10^−7 dB, and every image of that band is at or
below −265 dB. *Pre-ringing* above −60/−80/−100/−120/−144/−200 dB lasts 2.4/3.9/5.0/5.8/6.6/7.9 ms, against 7.5/68/220/342/449/610 ms for the long filter
(sinc-Mx, measured: ±160.2 ms above −100 dB).

**What it gives up, exactly.** The two filters are the same up to 21,017 Hz and differ between there and 22,050 Hz:

| f (Hz) | 21,017 | 21,025 | 21,032 | 21,100 | 21,300 | 21,400 | 21,533.5 | 21,700 | 21,800 | 21,900 | 22,000 | 22,050 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| C1 (dB) | 0.000 | 0.000 | 0.000 | 0.000 | −0.062 | −0.77 | −6.0 | −27 | −52 | −92 | −161 | −260 |
| long filter (dB) | 0.000 | −6.0 | −263 | −282 | −308 | −295 | −317 | −301 | −316 | −301 | −301 | −298 |

So C1 *passes* most of the band 21,025–21,500 Hz that the long filter removes. Neither images anything: C1's stopband starts at
Nyquist. For a source with a flat spectrum to 22,050 Hz the two outputs differ by −16.9 dB rms relative to the signal, all of
it above 21,017 Hz; below 21 kHz the difference is −279 dB. Music has little there, but C1 is *not* apodizing where the long filter
is: what a recording's own filter left between 21.03 and 21.5 kHz stays in. If removing that band is the point, the same
length does it with other edges: passband 20,000, stopband 21,032 Hz, N = 12,203, β = 28.0316, −260 dB, 8.65 ms. That variant
gives up 20.0–21.0 kHz instead (−17 dB rms on a flat source).

**Depth and width are free choices** (same script). Same edges, other depths; and at 260 dB, the stopband edge pulled in towards the long filter:

| Depth (edges as above) | taps/phase | latency | −100 dB pre-ringing | | Transition (260 dB) | taps/phase | latency | −100 dB pre-ringing | rms difference from the long filter, flat source |
|---|---|---|---|---|---|---|---|---|---|
| 100 dB | 274 | 3.1 ms | 2.8 ms | | 1,033 Hz (C1) | 763 | 8.6 ms | 5.0 ms | −16.9 dB |
| 140 dB | 395 | 4.5 ms | 3.5 ms | | 500 Hz | 1,574 | 17.8 ms | 9.6 ms | −20.1 dB |
| 200 dB | 578 | 6.6 ms | 4.3 ms | | 200 Hz | 3,935 | 44.6 ms | 21.9 ms | −24.4 dB |
| 260 dB | 763 | 8.6 ms | 5.0 ms | | 50 Hz | 15,740 | 178 ms | 72 ms | −32.1 dB |
| | | | | | 12.03 Hz (the long filter's) | 65,419 | 742 ms | 220 ms | −44.0 dB |

The last row says how unremarkable the difference is: even a Kaiser with the long filter's own transition, only shifted by a few
hertz, is −44 dB away from it on a flat source. As a true minimax design C1's job takes N = 11,885 at 260.05 dB (−2.6 %), and
8,681 taps reach 258.2 dB with a passband ripple of 1.2·10^−7 (−29 %) (`scripts/remez_quad.py c1`, quadruple precision, 6–24
exchanges); neither is worth the equal-ripple tails for this length.

*Why it can be the same:* by the theorem of `million-tap-class.md` §2, two filters flat to 21,017 Hz to 10^−13 with all images
removed give the same output for all content below 21,017 Hz. *Cost:* 763 multiply-adds per output sample direct, or
the FFT engine at a far smaller size. *Test that decides it:* (a) objective: null C1 against a long filter such as sinc-Mx on a music library
(offline, on the decoded files): the difference must be band-limited to 21.0–22.05 kHz; its level per track is the
spectral content of the recordings in that band; (b) subjective: an ABX of C1 vs sinc-Mx through the real chain, using topic 05's
protocol. If (a) shows the residual below the 24-bit noise-shaped floor for most tracks, (b) is moot for them. *Part (a) is open.* An estimate
from topic 04's library census puts the content between 21.0 and 22.05 kHz at −82 dBFS in the median track and −60 at the 95th percentile (table under C1N). That is above a 24-bit floor, so (b) is not moot.

#### C1N. The same edge and depth, centred on Nyquist: half the length, copies the input samples

(Suggested by topic 15 §11; computed here, `scripts/c1_nyquist.py`, `scripts/out/c1_nyquist.out`.) Move the stopband edge from 22,050 to 23,083 Hz. The transition is twice as wide, so
the filter is half as long, and its centre is f_in/2, so every 16th tap is zero.

| | C1 | C1N |
|---|---|---|
| Passband / stopband edges | 21,017 / 22,050 Hz | 21,017 / 23,083 Hz |
| Taps (per phase), window | 12,207 (763), β = 28.0316 | 6,111 (382), β = 28.0316 |
| Checked passband / stopband error | −260.0 / −259.9 dB | −259.8 / −260.0 dB |
| Latency; pre-ringing above −60 / −100 / −144 dB | 8.65 ms; 2.4 / 5.0 / 6.6 ms | 4.33 ms; 1.4 / 2.6 / 3.4 ms |
| Input samples | changed (content above 21 kHz is removed) | returned exactly |
| Images | none | of content between 21.0 and 22.05 kHz, up to 23.1 kHz |

*Taps:* h[c + k] = 16·sin(πk/16)/(πk)·w(k), with the sine from a table of k mod 32, and h[c] = 1. Do not divide by the sum of the taps: the DC gain is right to 10^−13 without it,
and dividing would spoil the exact copy.

*What it gives up.* The gain at f and at its image 44,100 − f add up to 1, so what it lets through as an image is what it takes from the original:

| f (Hz) | 21,017 | 21,200 | 21,400 | 21,600 | 21,800 | 21,900 | 22,000 | 22,050 |
|---|---|---|---|---|---|---|---|---|
| gain (dB) | 0.000 | 0.000 | −0.002 | −0.08 | −0.9 | −2.2 | −4.4 | −6.0 |
| image (dB) | −268 | −127 | −74 | −41 | −20 | −13 | −8 | −6 |

Only the top 300 Hz or so matter. For a flat source the images carry −30 dB of the signal's power. For music, topic 04's census (164 tracks at 44.1 kHz from one library) says how much is there: 80 %
of the tracks have signal more than 10 dB above their dither at 21.95–22.05 kHz, at a median density 62 dB below their own 1-kHz density. Interpolating its percentiles across the band
(own estimate; long-term averages, not peaks):

| Track, by density near Nyquist | 25th percentile | median | 75th | 95th |
|---|---|---|---|---|
| content 21.0–22.05 kHz | −93 dBFS | −82 dBFS | −73 dBFS | −60 dBFS |
| images C1N leaves above 22.05 kHz | −114 dBFS | −102 dBFS | −93 dBFS | −80 dBFS |

So for most music the images are real but small, and all lie at 22.05–23.1 kHz. They are above a 24-bit noise floor, and whether they matter depends on the converter's and amplifier's intermodulation,
which was not measured. Like sinc-Ll (whose corner is measured at Nyquist), and unlike sinc-Mx, C1N keeps the ringing a recording has near Nyquist. Its length cannot be cut by relaxing the passband (`constrained-and-structured-designs.md` §3).
*Choice (own judgement):* C1 stays the first choice because it leaves no images; C1N is the one to use if returning the input samples, or the lowest latency, is a requirement.

*Independent check of the law.* An outside experimenter's Nyquist-centred Kaiser banks at ×16 (20 kHz at 44.1k; topic 15) have 3,841 taps for −320 dB and 4,097 for −330 dB. The law gives 3,816 and 3,941,
with β = 34.83 and 35.97 (his: 36.03 for the longer). The depths themselves were not measured here: the double-precision FFT used for the check stops near −310 dB.

### C2. The best window at a million taps

*What.* N = 1,048,559, f_c = 21,025 Hz, Kaiser β = 28. *Numbers (computed on the full kernel):* transition
12.0 Hz at 260 dB, against 14.6 Hz for a flat-top HFT248D window of the same length; passband flat to 21,019 Hz; pre-ringing at −100 dB 220 ms
(`million-tap-class.md` §5). Or a 14.6-Hz transition with 862k taps.
*Value:* small; it only shows that a flat-top window costs 18–22 % at its own depth. *Test:* none needed beyond the
computed response; listed for completeness and as the reference "best window" filter.

### C3. Relaxed-passband minimax (or PCLS) at the narrow end

*What.* A minimax design with passband ripple 10^−7 (8.7·10^−7 dB) and stopband 10^−13 (260 dB): D ≈ 12.8 against 17.9
for the best window (−28 %) (`optimal-design-methods.md` §3.5, `tap-count-laws.md` §5). At a
million taps a direct Remez is out of reach (the largest found is Filip's ~106k taps at ≈ 201 dB, which needed long
double and 163 s on four cores [filip2016]), and a small relaxed-passband design cannot be stretched to that length either: the transfer keeps its depth only for
equal ripple (`optimal-design-methods.md` §9). Realise the narrow transition in a 2×
first stage at 88.2k (~77k taps for 14.6 Hz at 260 dB with δp = 10^−7) designed with firpm (MPFR) or
pm-remez in extended precision, followed by wide-transition stages (topic 03). *Test:* the design converges and verifies
on a ≥ 16× grid to −260 dB; compare cost with C1. *Expected value:* low for audio (C1 removes the need for a narrow
transition); worth it only if a narrow transition is kept as a product requirement. One restriction: such a filter cannot
return the input samples (`constrained-and-structured-designs.md` §3). If the rms error matters as well as the peak, a PCLS point 1–3 dB above the minimax peak
recovers most of it (`optimal-design-methods.md` §5, computed for equal weights only).

### C4. Multistage realisation of a million-tap response

*What.* The same overall response as a million-tap filter (to within −260 dB) realised as a 2× stage at 88.2k carrying the
14-Hz transition, then 2× and 4× stages with wide transitions. *Numbers:* ~5.8·10^9 MAC/s for the narrow stage instead
of 4.6·10^10 for the single stage (`optimal-design-methods.md` §8); a half-band first stage halves it again. *Test:*
Topic 03's harness; the null against the single-stage filter must be below −250 dB. *Value:* cost only (relevant if the host's CPU
budget matters); it does not change the sound by construction.

### C5. The decisive listening experiment on length

*What.* Same window family, same cutoff, lengths 6k / 65k / 1M (transitions ~2 kHz / 200 Hz / 14 Hz), with test
material whose 20–22.05 kHz content is (a) present as recorded, (b) removed beforehand by a steep filter. The theorem
predicts no difference for (b) at any length (outputs identical to −200 dB); any difference heard in (a) and not in (b)
is attributable to the last 2 kHz below Nyquist. *Test:* topic 05's blind protocol through the real chain
(player, host, target). *Value:* it is the experiment
the million-tap argument has never had; PGGB's 2026 report (uncontrolled) is consistent with a null result for (b)
[remastero-2026].

### C6. A Nyquist (sample-preserving) narrow filter as an option

*What.* Kaiser at f_c = 22,050 Hz exactly (L-th band at any window), 1M taps, 260 dB: passes input samples unchanged,
transition ±6 Hz around Nyquist; versus sinc-Ll (−3 dB measured at 22,049 Hz, 13 dB down at Nyquist). *Value:*
for test and cascade work (up/down round trips are exact); no audio-band consequence (`optimal-design-methods.md` §6).
*Test:* branch-0 taps are exactly zero (with an exactly reduced sinpi); round-trip null.

### C7. Ship tables, not generators, for new filters

*What.* For every *new* filter (C1–C6), design in extended precision, mirror one half, round once, verify, hash, and
ship the table (`design-numerics.md` §7). *Value:* removes libm/FMA variance at no cost; the stopband floor moves from
−265 dB (structured double error) to −300 dB, far below hearing either way; what it brings is that the stated design depth is true.
*Test:* bit-identical tables on every target; the verification list of `design-numerics.md` §5.

## 2. Open questions in the literature

1. **Audibility of the 20–22.05 kHz band's treatment** (pass, partial, cut; with its ringing at that frequency): no
   controlled study isolates it [[engineering page on windowed sincs](../../engineering/windowed-sinc.md); this topic found none either]. PGGB reports (uncontrolled) that cutting
   the band sounded better and that length then stopped mattering [remastero-2026]; Watts reports (uncontrolled) that
   length and window shape are audible at 1M taps [watts-2020-wta]. These conflict and neither is evidence of type (b).
2. **Minimax designs beyond ~10^5 taps at 200–260 dB**: whether robust Remez in extended precision (firpm with MPFR,
   pm-remez) designs 10^5–10^6-tap, 200–260-dB filters in practical time is not published. The law
   itself is a theorem (`tap-count-laws.md` §2), and quadruple-precision designs here confirm it to 282 dB at N ≤ 6,401 and to 260 dB
   at N = 11,885.
3. **The WTA window**: the formula is secret, the shape is narrowed down: a flat centre of between a half and about 70 % with a taper smoother than a cosine
   meets every published figure (`million-tap-class.md` §3 and topic 09). A 24-bit capture of an M Scaler's output would give the taps.
4. *(Closed.)* Saramäki's window is the Kaiser window in the long-filter limit, and Albrecht's catalog was evaluated in full
   (`window-method.md` §4.2–4.4). Neither changes the ranking.
5. **The prefactor of the minimax law for unequal deep ripples** (δp ≫ δs, both small). The exponent is settled (geometric
   mean); the constant is known here only as a table of quadruple-precision designs (`optimal-design-methods.md` §3.5).

## 3. What would close each

| Question | What would settle it | Effort |
|---|---|---|
| Is C1 transparent against sinc-Mx? | library null test (objective), then ABX (topic 05) | small (offline script), medium (ABX) |
| Does length matter with the top band removed? | C5 | medium |
| Minimax at 10^5–10^6 taps, 260 dB | run firpm/MPFR or pm-remez on the 88.2k first stage | small to medium compute |
| WTA shape | 24-bit impulse capture of an M Scaler | needs the hardware |
