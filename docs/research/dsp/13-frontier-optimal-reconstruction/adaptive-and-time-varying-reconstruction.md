# Signal-adaptive and time-varying reconstruction that stays honest

**Summary.**
1. Adaptive reconstruction is shipping, mostly with unpublished rules: HQPlayer's "aclean" filters (2026-11),
   PGGB's "Dynamic Filtering" (2026) and AuraEngine's transient-triggered phase switching (open source). Their
   ancestors are Meitner's transient-switched IDAT (1993) and HDCD's encoder-signalled filter (topic 09
   `chord-pggb-and-megatap-upsamplers.md`, `comparison-and-novelty.md`).
2. Derived here: cross-fading between two LTI reconstructions H₁ and H₂ adds an error w(t)·(y₁ − y₂), which lives only
   where H₁ ≠ H₂, widened by the fade's bandwidth, and is never larger than the outputs' difference. **Switching the
   20-22.05 kHz treatment (pass, roll off, cut, apodize) is therefore artefact-free below about 20.9 kHz by
   construction.**
3. Switching *phase* is different: linear and minimum phase differ across the treble, and the cross-fade's midpoint
   gain is |cos(Δφ(f)/2)|. Computed for 44.1 kHz filters (excess delay 420-450 µs at 20 kHz): one or two full
   notches between about 17 and 21 kHz, −3 to −4 dB at 15 kHz, for the length of every fade. Transient-adaptive phase
   switching is therefore not free; how audible it is has not been tested.
4. Per-recording decisions need a detector of what made the file (half-band ADC, SRC brick wall, lossy codec,
   upsampled "hi-res"). Detecting resampling and band limits is established audio forensics; a *published,
   measured* rule for choosing the playback filter from it was not found, and three products ship secret ones.
5. The adaptive idea is only worth building if the library actually holds energy at 21-22.05 kHz. Topic 04's
   Experiment A (a long-term spectrum survey of the library) decides that, offline, before any code.

## Contents
1. What is shipped and claimed
2. The error of switching between two reconstructions (derived)
3. Switching the top-band treatment: safe
4. Switching phase: the cross-fade comb
5. Per-recording detection: what can be detected, what is prior art
6. Adaptive transition length (topic 01 Idea 2): what it buys
7. Results and tests

---

## 1. What is shipped and claimed (pointers; topic 09 holds the record)

| product | what adapts | rule published? | source |
|---|---|---|---|
| Meitner IDAT (1993) | switched between minimum-phase IIR and linear-phase FIR on detected transients | no | topic 09 `chord-pggb-and-megatap-upsamplers.md` §4 |
| HDCD (Pacific Microsonics, 1995) | decoder filter chosen by a flag the encoder hid in the stream | yes, by the encoder's choice | topic 04 `commercial-filter-philosophies.md` §8b |
| HQPlayer "aclean" filters (2026-11) | adaptive treatment of the 20-22 kHz band | no (topic 09 lists "the adaptive detector of the aclean filters" as open) | topic 09 `hqplayer-filters-catalogue.md`, README "Open" |
| PGGB "Dynamic Filtering" (2026) | "If PGGB detects aliasing, ADC noise or whines in the music, it adjusts the corner frequency" (vendor) | no | topic 09 `chord-pggb-and-megatap-upsamplers.md` §3 |
| AuraEngine 1.2.2 (source published, free for non-commercial use) | transient-triggered phase switching; optional adaptive apodizing | code is open | topic 09 `chord-pggb-and-megatap-upsamplers.md` §4 |

(c) for every row: vendor descriptions. No independent measurement of any adaptive rule's errors was found.

## 2. The error of switching between two reconstructions (derived here, (e))

Let y₁ = h₁ * x and y₂ = h₂ * x be two reconstructions of the same file at the output rate, and let a controller
cross-fade from one to the other with a gain w(t) that goes from 0 to 1 over T_f:

```
y(t) = (1 − w(t))·y₂(t) + w(t)·y₁(t) = y₂(t) + w(t)·d(t),      d = y₁ − y₂ = (h₁ − h₂) * x                    (1)
Y(f) = Y₂(f) + (W * D)(f),      D(f) = [H₁(f) − H₂(f)]·X(f)
```

Three facts follow directly:
1. **Where the error can be.** D is non-zero only where H₁ ≠ H₂. The fade w is a smoothed step, so apart from its DC
   part its spectrum falls as 1/f out to about 1/T_f and, for a raised-cosine ramp, as 1/f³ beyond (with T_f = 10 ms,
   down by roughly 60 dB at 1 kHz from the band). So the switching error lies in the band where the filters differ,
   widened by a few times 1/T_f.
2. **How large it can be.** |w| ≤ 1, so |w·d| ≤ |d| at every instant: the error never exceeds the difference of the
   two outputs, which is the signal's own content in the band where the filters differ, times |H₁ − H₂|.
3. **Interpolation is preserved.** If both filters are Nyquist (they pass the input samples unchanged), so is every
   convex combination; the switched system still evaluates a function through the file's samples.

So the quality of an adaptive scheme is decided by *which* filters it switches between, not by the switching logic.

## 3. Switching the top-band treatment: safe

Every filter that topic 02 and topic 04 consider for 44.1 kHz input (million-tap sincs with the edge at 21 kHz or at Nyquist; the right-sized 12,207-tap
filter C1; a 20-21 kHz apodizer) is flat to within 10⁻¹³ below about 20-21 kHz and differs only above. By (1), any
cross-fade among them puts its error inside roughly 20.8-22.2 kHz (with T_f ≥ 10 ms), at a level below the
recording's own content there. A per-track or per-block decision on the top band (topic 09's "live frontier") can
therefore be built without any in-band side effect. That makes it a pure policy question: when to keep the band and
when to remove it. Topic 05 says the evidence on audibility is absent either way.

## 4. Switching phase: the cross-fade comb (derived and computed here, (e))

Linear-phase and minimum-phase versions of the same magnitude response differ by an all-pass. Align the two paths so
their low-frequency delays match (a time-aligned fade), and their phase difference is
Δφ(f) = 2π ∫₀^f Δτ(f′) df′, with Δτ the excess group delay of the minimum-phase path. During a cross-fade the two
outputs add with weights (1 − w, w), and at the midpoint w = ½ the gain at f is

```
|½ (1 + e^{jΔφ(f)})| = |cos(Δφ(f)/2)|       → a full notch wherever Δφ(f) is an odd multiple of π                 (2)
```

Computed (`scripts/phase_switch_comb.py`, `scripts/out/phase_switch_comb.out`; the 2x stage at 88.2 kHz that sets
the audio-band response, minimum phase by folded cepstrum):

| filter | excess delay at 15 / 18 / 20 kHz | Δφ at 20 kHz | mid-fade gain at 10 / 15 / 18 kHz | full notches in band |
|---|---|---|---|---|
| Kaiser 20-22.05 kHz, 120 dB (337 taps) | 66 / 159 / 454 µs | 2.13π | −0.1 / −3.0 / −14.9 dB | 1 (near 17.7 kHz) |
| Kaiser 21-22.05 kHz, 140 dB (775 taps) | 75 / 177 / 424 µs | 2.35π | −0.2 / −4.1 / −7.8 dB | 2 |

So a time-aligned fade between the two phases sweeps one or two deep notches through roughly 15-21 kHz, with a
few dB of dip down to about 12 kHz, for the duration of the fade. A hard switch replaces the comb with a step in
phase: a transient of size |1 − e^{jΔφ}| relative to the treble content. The excess delays match topic 04's
180-520 µs at 20 kHz. The artefact sits in the top octave at the moment of the transient that triggered the switch,
where forward and backward masking may hide it. No measurement or listening test of transient-adaptive phase
switching was found (topic 05 lists none). **Result: transient-adaptive phase is not "free"; it is a trade of
pre-ringing against a switching artefact of known form, limited mostly to 15-21 kHz, which can be computed exactly
for any pair of filters before anyone listens.**

## 5. Per-recording detection

What the file can reveal about its own making (topic 01 §4, topic 04 Experiment B, topic 12):

| what made the file | fingerprint in the 44.1 kHz file | detectability (f) |
|---|---|---|
| half-band ADC decimator (common in direct-to-44.1k recording) | response −6 dB at 22.05 kHz; alias shelf 21-22.05 kHz 13-16 dB below the true content | needs energy near 20-24 kHz in the source |
| mastering SRC from a higher rate | brick-wall: the band above about 21-21.8 kHz is empty to the noise floor | easy when the floor is dithered noise |
| lossy codec in the history | low-pass at 16-20 kHz; holes and band-limited bursts in the spectrogram | easy (standard "fake lossless" checks) |
| upsampled "hi-res" (88.2-192 kHz file from a 44.1/48 kHz source) | nothing above 20-24 kHz except noise | easy; a forensics staple |
| minimum-phase decimator | asymmetric band-edge tails around isolated transients | needs isolated transients (topic 04 §4.6) |

**Prior art**: audio resampling detection is an established audio-forensics topic (for
example a 2013 Shanghai University journal paper on re-sampling detection, abstract level). Detecting band limits is
done routinely by "fake hi-res" checkers (forum knowledge, (d)). Choosing a *playback* filter from such a detector is
what HQPlayer, PGGB and AuraEngine ship, without publishing the rule. **Result: the pieces are known; a published,
measured detector-plus-policy would be new in public, a modest advance whose value depends on topic 04's
Experiment A.**

## 6. Adaptive transition length (topic 01 Idea 2)

Topic 01 proposed a long filter only when content sits close to Nyquist. By §3 the switching is safe, and topic 02's
right-sized filter C1 equals a million-tap one below 21 kHz. Since music rarely carries much energy at 21-22.05 kHz (topic 05
`hearing-limits-and-ultrasound.md` on music above 20 kHz), the long filter's only effect, a longer ring at 21 kHz,
applies to content that is mostly absent anyway. An adaptive length scheme therefore saves latency and CPU and changes
almost nothing in the output. Cheaper and equivalent: ship C1 alone and measure what it changes (topic 02 C1 test).
**Result: it saves latency and CPU and changes almost nothing in the output; the right-sized filter does the same.**

## 7. Results and tests

| idea | prior art | result | the test that decides it |
|---|---|---|---|
| per-track top-band policy (keep / roll off / cut) | forensics detection; HQPlayer aclean, PGGB, AuraEngine (secret rules) | **real but modest**, and only if the library has content there | topic 04 Experiment A (library spectrum 19-22.05 kHz), then the per-class rule; error of switching is zero below 20.8 kHz by §3 |
| transient-adaptive phase | Meitner 1993, AuraEngine 2026 | **known; its artefact is computable** | compute the comb (2) for the actual filter pair; then a blind test (topic 05 protocol) of fade-switched against fixed |
| adaptive transition length | none needed | **saves latency and CPU, output almost unchanged** (§6) | null test of C1 against a million-tap filter on the library (topic 02 C1) |
| block-adaptive linear Wiener transition | topic 01 Idea 1 | **gains at most 10·log10(1 + α) dB per cell** | for stationary content with uncorrelated alias; transients under about 2 ms escape the bound, only with known timing (`sampled-data-hinf-and-wiener.md` §6) |
