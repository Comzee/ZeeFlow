# Apodizing: Craven's idea, and what it can and cannot do at 44.1k

**Summary.** "Apodizing" in audio means Craven's 2003-2004 idea: since a chain's ringing is set by its sharpest band
edge, put one gentler filter into the chain that is already at zero where the other filters' transitions *begin*, so that their
rings are never excited and the system rings only like the gentle filter. His 2004 paper (read in full, §1a) offers this for 88.2k and above only. At 88.2k and above it
works as intended: computed, a 20-40 kHz taper cuts a 96k chain's ring above −100 dB from 0.44 to 0.18 ms (0.05 ms
pre, minimum phase). At 44.1k it cannot be gentle: computed, a 20-22.05 kHz apodizer *lengthens* the ringing of a
recording made by a half-band ADC (0.76-1.09 → 1.68-1.77 ms above −100 dB, depending on where the click falls between samples) and only helps when the recording's own edge is
sharper (Audition-like: 5.4 → 1.8 ms); starting at 18.4 kHz helps the sharp-edged recordings more, does nothing for the half-band one, and costs 3.6 dB at 20 kHz. "Apodizing" on chip menus means only "reaches full
attenuation by fs/2"; HQPlayer's label also needs an early corner (§7).

**Contents**
1. Origins: Lagadec & Stockham, Pflaumer 1999, Craven 2003 and 2004, the word
1a. What Craven 2004 says: definition, conditions, filters, limits; what the 2003 paper adds
2. The system argument, stated precisely
3. What an apodizer needs to be, by source rate
4. Computed: a 44.1k recording through eight reconstruction filters
6. Meridian's implementation (808.2/808i.2, Ultra DAC)
7. What "apodizing" means on menus today (HQPlayer, ESS, Wolfson, Mytek) and the "Apod counter"
8. The 96k case and the B-spline hierarchy (MQA's ancestry; pointer to topic 12)
9. Open questions and experiments

Scripts: `scripts/apodizing_examples.py`, `click_position.py`, `craven2004.py`, `craven2003.py`, `craven_cost_library.py` (each with `.out`); all filters there are Kaiser or minimum-phase models designed to the
published band edges, not vendors' coefficients. The [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md) summarised the WO 2014/108677 account and the
minimum-phase droop corrector; that is not repeated.

---

## 1. Origins

- **Lagadec & Stockham (1984)** analysed "the processing chain linking an analog audio signal to its digitized
  counterpart" and found that existing design rules lead to "dispersion effects in the time domain" [lagadec-stockham1984, read in full]. Their best-known result, audible echoes 40 ms from the sound, came from a filter
  bank with ±0.5 dB of ripple, not from a converter (`passband-ripple-echoes.md` §2). Colloms reports Lagadec's warning as being
  about "low-order (eg 64-tap)" filters whose passband ripple produced pre-echoes [colloms2009]; that is not in this paper. **Their cure for the band edge is the opposite of apodizing:** they judge a filter by how far one
  input sample spreads over the *output samples*, so the ideal is flat "from DC to the Nyquist frequency (NOT up to 20 kHz!)", or −6 dB at Nyquist and symmetric about it (a half-band), with only 40-50 dB of
  attenuation and that from 28-30 kHz at 48k. By that measure a full-band sinc does not ring at all, because its ring is zero at the sample instants (our inference); Craven looks at the continuous waveform, where it does.
  Ripple echo is not band-edge ringing, and it has not disappeared: current chips are specified at up to ±0.005 dB and
  Purifi measured −73 dB pre-echoes in 2026 (`passband-ripple-echoes.md` §2).
- **Pflaumer / Pacific Microsonics 1999: the attenuation half, four years earlier** (US 6,337,645, EP 1,163,721;
  priority 1999-03-23) [pflaumer-ep1163721, read in part]. An "alias correction filter" at 1× fs, placed before a half-band
  interpolator, "attenuates only the frequencies in the input signal which are very near Nyquist", because the
  transition bands of the half-band decimator and interpolator leave alias pairs there that later nonlinearities turn
  into audible differences ("a 'dirty' sound to the cymbals"). The patent also makes the time-domain argument: with
  the filter the cascade's impulse response above −75 dB is *narrower*. It chooses among several such filters by HDCD's
  hidden code, and says a minimum-phase version "would probably have a better time domain behavior". That is an apodizer
  at 44.1k in all but name, matched to the encoder's filter. What Craven adds is the gentle taper at high rates and the
  system argument of §2. (Not cited in the MQA or Meridian literature read here.)
- **Craven 2003** (AES 114th, paper 5822, an unreviewed manuscript; read in full) already has the word, the taper "in the frequency domain in order to reduce
  ripples in the time domain" (§3), and the chain rule: one apodizing filter, all others brickwalls with at least its passband (§4). It
  takes no view on audibility. What it adds to 2004 is in §1a, "What the 2003 paper adds" [craven2003].
- **Craven 2004** (JAES 52(3):216-242), the journal paper on the same idea, with the full argument and most of the filters: read in full, summarised in §1a [craven2004].
- **The word.** *Apodization* ("removing the foot") is reshaping a function; in optics it removes the Airy rings
  around a diffraction peak, and in FFT analysis it is windowing [wiki-apodization, background only]: the
  mathematics is a window applied to one side of a Fourier pair, which is why some
  forum users take "apodizing" to mean "windowing the filter's coefficients" [roon-apod-anyone]. Craven takes it from radio astronomy, where the
  edge of a dish is tapered to reduce diffraction ripples, and applies the taper to the *frequency response*, not to the coefficients
  [craven2004 §1.7]. A windowed sinc is not apodizing in his sense unless it is gentle and has reached its stopband before the other filters'
  transitions begin.

## 1a. What Craven 2004 says (read in full; `craven2004.out` checks its numbers)

**Definition and claim.** Apodizing means tapering a brickwall's frequency response so that its band edge is no longer a discontinuity: with
cos and cos² tapers the response dies away as 1/t² and 1/t³ instead of 1/t (§1.7). The claim is about the *chain*: filters multiply, so one
apodizing filter removes "not just the filter's own ringing, but also the ringing of all the other filters in a chain" (§1.8), and the
result is "visually almost identical to that of the apodizing filter alone". So **the reading that an apodizer replaces the ADC's
ringing with its own is his own statement**; the gain is that its own is short.

**Conditions.** (1) The others are assumed linear-phase brickwalls or half-bands, unknown in number and type. (2) The apodizer must be
"essentially zero in the transition bands of the other filters" (§1.9), that is from the *start* of their transition, not from Nyquist. At
96k he assumes they are flat to 44 kHz, 90 % of Nyquist, and proposes pass 0-20, transition 20-44, stop from 44 kHz (Table 2); at 192k he takes 80 %.
(3) It must be the filter with the lowest cutoff in the chain. (4) There should be only **one**: two in cascade widen the response (−80 dB half-width 45 → 60 µs
for filter A, full width 82 → 126 µs for D), and whether two are better than none is "arguable" (§6.1). He asks for a metadata flag for apodized
recordings. (5) Its place does not matter mathematically; he prefers mastering, with a *switchable* option in players (§6.2; in 2003 he preferred the final DAC, below). A second
role: it removes the alias band of half-band converters, so these can be used elsewhere without penalty (§1.9, §6.4).

**His criteria** are assumptions, and he says so: −90 dB at Nyquist, about 0.2 dB of droop at 20 kHz, and artefacts judged above **−80 dB** of the main
peak, a figure taken from Gerzon, who reached it "more by educated guesswork than by reproducible determination".

**Where the energy goes.** With a sharp edge at 20 kHz the 20 kHz ring has to go somewhere: before the peak, or after it, and then "the 20-kHz energy
arrives late and we have time smear of another sort" (§1.4). Phase moves it; only a taper removes it, by attenuating the band where it lies. That
is our `ringing-and-gibbs.md` §1 in other words.

**Minimum phase.** It has no pre-response; its delay varies in band (24 kHz brickwall at 90 dB: 44 µs at low frequencies, 143 µs at 20 kHz), and
a true zero above the cutoff cannot be minimum phase. He does *not* recommend it at 44.1/48k, but suggests that a minimum-phase brickwall "should perhaps
be considered seriously" at high rates, where the variation falls as the inverse cube of the cutoff: 99.4, 4.60 and 0.496 µs at 24, 48 and 96 kHz (Table 1, §5.5).

**The filters** (Tables 5 and 6). We rebuilt A-F from his formulas: the taps compared (A, C, D, F) and all
gains, corners and delays in Table 5 agree to the last printed digit; pre-swings agree within 2 dB and widths within 3 µs (he gives "about 100 µs" for A).

| Filter | taps | phase | at 20 kHz | −3 dB | at 0.8 / 0.9 Nyquist | delay variation to 20 kHz | largest pre-swing | width at −80 dB (ours) |
|---|---|---|---|---|---|---|---|---|
| A, 192k, cos¹⁰ + corrector (Fig. 14) | 17 | linear | −0.049 dB | 38.6 kHz | −69 / −127 dB | 0 | symmetric | 91 µs |
| B, 96k, cos⁶ (Fig. 15) | 19 | linear | −0.139 dB | 28.0 kHz | −26.5 / −59 dB | 0 | symmetric | 204 µs |
| C, 192k, reduced delay (Fig. 16) | 17 | nearly linear to 20 kHz | **+**0.214 dB, peak 0.8 dB near 30 kHz | 43.7 kHz | −67 / −125 dB | 0.8 µs | −35 dB | 89 µs |
| D, 192k, minimum-phase corrector (Fig. 17) | 15 | near-minimum | −0.046 dB | 37.1 kHz | −74 / −132 dB | 3.3 µs | −75 dB | 85 µs |
| E, 192k (Fig. 18) | 20 | near-minimum | −0.044 dB | 35.0 kHz | −104 / −185 dB | 4.6 µs | −92 dB | 102 µs |
| **F, 96k (Fig. 19)** | 31 | near-minimum | −0.099 dB | 25.5 kHz | −68 / −146 dB | **25.4 µs** | −78 dB | 265 µs |
| Table 6 A, 192k, numerical | 45 (2x) | free | −0.077 dB | 34.7 kHz | – / −115 dB | 3.3 µs | −46, then −73 dB | 67 µs |
| Table 6 B, 96k, numerical | 67 (2x) | free | −0.040 dB | 27.2 kHz | – / −107 dB | 12.7 µs | −49.5 dB, one above −70 dB | 185 µs |
| Table 6 C, 96k, numerical | 67 (2x) | linear to 20 kHz | flat, +0.32 dB at 26 kHz | 31 kHz | – / −82 dB | 0.001 µs | −20 dB, four above −70 dB | 236 µs |
| spline fresp1-fresp6, 20-44 kHz | e.g. 151 at 96k | linear | 0 | 32 kHz (−6 dB) | zero from 44 kHz | 0 | symmetric | 305-1550 µs |

He recommends D and F against pre-responses and A and B where symmetry is wanted. Fig. 19b, which Stuart & Craven 2019 plot against their B-spline
system, is filter F. The §3.6 filters are not strictly minimum phase (a small pre-response remains), and F's delay variation is, in his word, disappointing.
He suspects a three-way trade between pre-response, phase linearity to 20 kHz and a peak just above 20 kHz.
(One figure we could not confirm: tresp6 "down to −200 dB by ±781 µs"; his own formula gives a tail near −177 dB there. The conclusion drawn from it, 160 dB from a 151-tap
cut, does hold: computed −163 dB.)

**What the 2003 paper adds** (`craven2003.out`, rebuilt from its printed taps).
- *Numerical design (§6).* Least squares on two penalties: the impulse response, weighted more the further it lies from t = 0 and faster before it than after, saturating at 10⁵-10⁷; and the
  deviation from flat over 0-20 kHz, in amplitude only (phase free) or in amplitude and phase. Above 20 kHz the response is left free. The weights were "adjusted manually" and are not
  given, so the *method* can be copied but his filters come only from the coefficients. Those are printed: five filters, of which the 86.4 kHz one for 192k is
  2004's Table 6 A and the linear-phase one for 96k is Table 6 C. Table 6 B is a 2004 redesign without the 2003 filter's passband undulation.
- *Check.* All six rebuild to his figures for ripple, corner and gain at 20 kHz; from Nyquist up they stay below −91 to −107 dB (he says about −100 for the 192k pair). Our delay variation for Table 6 A and B is 3-5 % above the printed one
  (3.44 and 13.2 against 3.33 and 12.7 µs), cause not found; the analytic filters agree exactly.
- *Two safety margins (§4).* Zero by **90 % of Nyquist** for a chain with unknown filters, or only by Nyquist for "stand-alone" use. The difference is real: behind a sharp 44-48 kHz
  ADC the 48 kHz-edge filter's ring above −100 dB grows from 0.06/0.12 to 0.35/0.40 ms, the 43.2 kHz-edge one's does not change. For 192k he moved from 90 % (2003) to 80 % (2004).
- *Place (§7.1).* "It seems most natural to use it as the reconstruction filter in the final digital-to-analogue converter": the listener can choose, or have none; it is likely the lowest rate in the
  chain. Against it he sets the mastering engineer's wish to choose. In 2004 he prefers mastering. So playback use has his own earlier support.
- *His conclusion*, that a small pre-response "permits a significantly better overall performance than can be obtained by a pure minimum-phase approach", holds in our chain (§8).

**44.1 kHz.** Neither paper offers an apodizer for 44.1 or 48 kHz. At those rates the transition region "is so narrow that it gives little freedom to adjust the
response" (§1.5). The use of the word for 44.1k playback filters comes later, with Meridian's product (§6) and the chips (§7).

**Audibility: left open by the authors.** The 2004 paper "is not able to contribute to the psychoacoustic debate"; the reports of better sound are "anecdotal"; the
conclusions add "Assuming that time-smear is a valid concept at all". He even argues that the ear's own filter would probably remove a regular ring above
20 kHz, and that *discrete echoes* from passband ripple are the more plausible fault (§1.10; `passband-ripple-echoes.md`). No listening test is reported. The work was supported by Meridian Audio.

## 2. The system argument, stated precisely

For a chain of LTI filters `h_1 * h_2 * … * h_K`, the system response is `Π H_k(f)`. Its ringing (`ringing-and-gibbs.md`
§1) is set by the transition of the *product*: where the product falls from passband to stopband, and how sharply.
If one stage `H_a` has fallen to its stopband by a frequency `f_a` below the transition bands of all other stages,
then on `f > f_a` the product is ≈ 0 regardless of the others, and on `f < f_a` the others are ≈ 1 (flat passbands).
The product is then ≈ `H_a`, and **the system rings like `H_a` alone**. Two conditions are needed, and they are the
whole design problem:

1. `H_a` must reach its stopband *below* every other stage's transition start (otherwise the product inherits the
   sharper edge, multiplied by `H_a`'s slope). This is Craven's stated condition (§1a);
2. `H_a`'s own transition must be *wider* than theirs (otherwise it replaces their ring by an equally long one). Craven gives this as a
   warning: too steep a design and "we are in danger of building another brickwall, at a somewhat lower frequency" (§3.3).

At 88.2k+ both are easy: the ADC's edge is near 40-44 kHz, and `H_a` can fall gently from 20 to 40 kHz. At 44.1k the
ADC's edge is at 20-22.05 kHz; condition 1 forces `H_a` to be at stopband by ~21-22 kHz, and condition 2 then forces
it to start well below 20 kHz.

Stuart & Craven add the cascade argument for analogue stages: eight blameless 2nd-order Butterworths at 30 kHz build
up "temporal-dispersion" [stuart-craven2019 Fig. 3]; computed here, that cascade has 12 µs of excess group delay and
−6.3 dB at 20 kHz (`phase-and-minimum-phase.md` §7). Their "air" benchmark and the 10 µs "blur" target are MQA-era
vendor statements with no defined metric (sph-mqa-qa: "There is no standard measure for temporal blur"); topic 05
weighs them.

## 3. What an apodizer needs to be, by source rate

| Source | Earlier filters' edge (typ.) | Apodizer transition | In-band cost | Feasible as Craven meant? |
|---|---|---|---|---|
| 44.1/48k | 20-22.05k (sharp ADC/SRC) or 20-24.1k (half-band) | must end ≤ ~21-22k; to be gentler than a 2 kHz edge it must start ≤ ~18k | −0.5 to −3.6 dB at 20 kHz, or a narrow edge that rings as long as the ADC's | No (§4) |
| 88.2/96k | ~40-48k | 20 → 40k | none below 20 kHz | Yes |
| 176.4/192k | ~80-96k | 20/25 → 80k (or a short, B-spline-like kernel) | none | Yes, easily |

## 4. A 44.1k recording through eight reconstruction filters (computed here)

Reconstruction filters alone, gain in dB (`apodizing_examples.out`):

| Filter (model) | 18k | 20k | 21k | 22.05k | image of 19.1k at 25k | taps @705.6k |
|---|---|---|---|---|---|---|
| R1 half-band 20-24.1k (chip "sharp") | 0.00 | 0.00 | −0.43 | −6.02 | −107 | 1105 |
| R2 narrow Nyquist 21.8-22.3k (sinc-Ll-like) | 0.00 | 0.00 | 0.00 | −6.02 | −142 | 11015 |
| R3 linear apodizer 20.0-22.05k | 0.00 | 0.00 | −5.45 | −119.8 | −141 | 2689 |
| R4 linear apodizer 18.4-22.05k (WM8741 edges) | 0.00 | −3.63 | −22.5 | −111.3 | −127 | 1377 |
| R5 min-phase apodizer 20.0-22.05k (Meridian-like) | 0.00 | 0.00 | −5.45 | −119.8 | −141 | 2689 |
| R6 linear slow 15.7-28.2k (ESS lin slow edges) | −0.25 | −1.76 | −3.49 | −6.29 | −22.2 | 295 |
| R7 min-phase slow 16-28k (Ayre Listen-like) | −0.15 | −1.49 | −3.22 | −6.19 | −24.2 | 339 |
| R8 sinc-Mx-like narrow at 21.025k (20.9-21.15k) | 0.00 | 0.00 | −2.12 | −170.6 | −182 | 27927 |

System response (recording × reconstruction), extents in ms before / after the peak, re peak:

| Reconstruction | ADC half-band rec.: pre >−60 / >−100 | post >−100 | ADC sharp 20-22.05k: pre >−60 / >−100 | post >−100 | ADC narrow 21.5-22.05k: pre >−60 / >−100 | post >−100 |
|---|---|---|---|---|---|---|
| R1 half-band | 0.53 / 0.76 | 0.76 | 1.04 / 1.68 | 1.68 | 2.81 / 5.36 | 5.36 |
| R2 narrow Nyquist | 2.96 / 6.29 | 6.29 | 1.04 / 1.68 | 1.68 | 2.79 / 5.66 | 5.66 |
| R3 linear apodizer 20k | 1.04 / 1.68 | 1.68 | 1.24 / 2.19 | 2.19 | **1.04 / 1.84** | 1.84 |
| R4 linear apodizer 18.4k | 0.63 / 0.91 | 0.91 | 0.65 / 1.70 | 1.70 | **0.63 / 0.91** | 0.91 |
| R5 min-phase apodizer 20k | 0.08 / 0.09 | 3.04 | 0.34 / 1.26 | 3.39 | 0.08 / 1.09 | 3.74 |
| R6 linear slow | 0.18 / 0.21 | 0.21 | 0.92 / 1.68 | 1.68 | 2.77 / 5.26 | 5.26 |
| R7 min-phase slow | 0.05 / 0.06 | 0.42 | 0.83 / 1.60 | 1.79 | 2.80 / 5.18 | 5.37 |
| R8 sinc-Mx-like | 4.79 / 13.5 | 13.5 | 3.18 / 12.6 | 12.6 | 4.79 / 13.5 | 13.5 |

What the table shows (each point is computed; the interpretation is mine):

1. **For a half-band ADC an apodizer does not shorten the ring; the reason is the edge's width, not an empty file.**
   (Corrected. The text said such an ADC "leaves almost nothing in the samples". That is true only of a
   click that falls exactly *on* a sampling instant, which is where the script above puts it.) A decimator that aliases is not
   time-invariant: at a click position of τ samples the band 20-22.05 kHz holds `A(f) + A(fs−f)·e^{j2πτ}`, which is flat for
   τ = 0 (the samples are a single 1) and falls to zero at Nyquist for τ = ½. Computed (`click_position.out`), half-band recording:

   | click at τ (sample) | 0 | 1/16 | 1/4 | 1/2 |
   |---|---|---|---|---|
   | samples above −100 dB | 1 | 63 | 66 | 68 (1.5 ms in all) |
   | largest sample beyond ±8 | none | −46 dB | −34 dB | −27 dB |
   | system ring > −100 dB, R1 half-band | 0.76 ms | 0.96 | 1.05 | 1.09 |
   | R3 apodizer 20-22.05k | 1.68 | 1.68 | 1.73 | 1.77 |
   | R4 apodizer 18.4-22.05k | 0.91 | 0.92 | 1.06 | 1.10 |

   So the recording does carry a ring, but one no longer than R3's own, and R3 still makes the system worse. R4 is a draw. What an
   apodizer does remove from such a recording is the alias pair above 20 kHz, a frequency-domain gain and the reason the filter's
   response to a transient changes with its position between samples at all. The recordings with sharp edges do not
   alias, and their figures do not depend on τ under R3-R5 (under R1 by up to 0.4 ms).
2. **A sharp mastering SRC is what an apodizer is for.** With the Audition-like recording (21.5-22.05 kHz edge, 5.4 ms
   ring), R3 cuts the system ring to 1.8 ms and R4 to 0.9 ms; R5 removes the pre-ring above −60 dB entirely. With the 20-22.05 kHz
   recording the gain is only at the higher level: R4 takes the ring above −60 dB from 1.04 to 0.65 ms and leaves the one above −100 dB at 1.70. This is
   Meridian's case ("part correction of the pre-echo on the recording" [colloms2009]).
3. **Slow filters are not apodizers.** R6/R7 reach only −6 dB at 22.05k; they leave a sharp recording's ring intact
   (5.3 ms) while leaking images (−22 to −24 dB at 25 kHz). Atkinson's measurement of Ayre's Listen says the same:
   −6 dB at 22.05k "meaning that it will not completely eliminate a recording's pre-ringing" [sph-qb9].
4. **A narrow cut below Nyquist (sinc-Mx-like) is an apodizer by attenuation and the opposite by time**: full
   attenuation at 22.05k, but the longest system ring of all (12.6-13.5 ms for a 250 Hz transition; 160 ms for
   sinc-Mx's 10 Hz one, `ringing-and-gibbs.md` §7-8).
5. **Minimum phase converts, it does not shorten**: R5's post-response (3.0-3.7 ms above −100 dB) is longer than R3's
   two-sided ring.
6. **None of R1-R8 meets Craven's first condition for a half-band recording**, because all are still passing signal at 20 kHz, where that recording's
   transition starts. The table therefore tests the 44.1k filters that exist, not Craven's design rule.

**The rule taken literally at 44.1k** (`craven2004.out` §6; ADC and DAC both modelled, 160 dB transitions, so the figures differ slightly from the
table above). Zero from 20 kHz gives a system ring that no longer depends on the recording at all, as Craven says; what each way costs at 10, 15 and 18 kHz is in the table:

| Filter | gain at 10 / 15 / 18 kHz | ring > −100 dB, before / after, any ADC |
|---|---|---|
| none, half-band / sharp / 21.5-22.05 kHz ADC | 0 | 1.39 / 2.08 / 6.81 ms each side |
| Craven's F run at 44.1k | −0.4 / **−24** / −77 dB | 0.14 / 0.52 ms |
| Craven's B run at 44.1k (zero not reached until later) | −0.3 / −9 / −30 dB | 0.29 / 0.29 ms |
| linear phase, 15-20 kHz | 0 / 0 / −14 dB | 0.88 / 0.88 ms |
| linear phase, 18-20 kHz | 0 / 0 / 0 dB | 2.12 / 2.12 ms (longer than a half-band recording's own) |

**What real recordings lose** (`craven_cost_library.out`; 150 tracks of the local library, linear phase, so the difference is content only). Peak of
what is removed, re the track's peak, percentiles 5 / 50 / 95, and median rms re the track's rms:

| Filter | peak removed | rms removed |
|---|---|---|
| zero from 20 kHz, falling from 15 kHz (the rule) | −40 / **−27** / −14 dB | −46 dB |
| zero from 20 kHz, falling from 18 kHz | −46 / **−31** / −17 dB | −51 dB |
| R4, 18.4-22.05 kHz | −52 / **−37** / −22 dB | −59 dB |
| R3, 20-22.05 kHz | −59 / **−43** / −29 dB | −67 dB |

Set against the census (`ringing-and-gibbs.md` §6): 77 % of the tracks are occupied to at least 21.9 kHz, so their converter's transition runs across Nyquist and the rule
would need zero from about 20 kHz; a further 20 % are cut by a sharp converter at or below 21.5 kHz, whose transition also starts before R3 or R4 reach zero. Only an edge above 21.5 kHz (0.6 % of tracks)
is far enough up for R3 or R4 to work as he describes. **At 44.1k an apodizer that keeps the audio band does not meet the paper's condition for nearly any real track.**

## 6. Meridian's implementation (808.2/808i.2 2009, Ultra DAC 2017)

- **What it is.** Atkinson: "process the audio data with a minimum-phase low-pass filter whose first null is at the
  original Nyquist frequency. This will therefore kill all the ringing from the original A/D converter, replacing the
  preresponse ringing with postresponse ringing"; it "has to begin rolling off below the original Nyquist frequency"
  [sph-808-p1]. Colloms (vendor information via the reviewer): runs at 88.2k on a 150 MIPS DSP, and "provides part
  correction of the pre-echo on the recording via a small, lower level notch in response at the appropriate location"
  [colloms2009].
- **Measured.** No ringing before the peak, "about 1.5ms of damped ringing after it", higher in amplitude than
  Atkinson expected; −0.2 dB at 20 kHz with CD data [sph-808-meas]; Colloms: "dead flat 20Hz to 19kHz, and drops like
  stone at 20kHz with a hint of loss, maybe 0.5dB at the nominal band edge" [colloms2009]. Ultra DAC Long and Medium
  filters are the same type, with "maximum attenuation reached at the Nyquist frequency" [sph-ultradac].
- **Model.** R5 in §4 (min-phase, 20.0-22.05 kHz, −5.45 dB at 21 kHz) matches these numbers to within the precision
  quoted; its computed post-response above −60 dB is 2.2-2.3 ms, the same order as Atkinson's 1.5 ms (his scope
  trace, at an unknown level). Meridian's actual passband edge, notch and length are unpublished.
- **Claims.** Meridian with Craven "concluded that pre-echo was audible, altering timbre and masking transparency,
  even with old 16-bit material" [colloms2009]: a vendor claim; the related listening test (Jackson, Capp & Stuart,
  AES 137th, 2014) is topic 05's.

## 7. What "apodizing" means on menus today

- **HQPlayer** (vendor): an "Apod" column in the filter table, Y / ½ / N [hqp-manual-631 §4.6]. Y filters are those
  "completely cutting off by Nyquist" (poly-sinc-ext2, -xla, gauss-long/-xla/-hires, sinc-M/Mx/MGa); N are half-band
  or Nyquist-centred types (poly-sinc-hb, -xl, gauss-xl, gauss-halfband, sinc-L family, closed-form, polynomial,
  minringFIR). That wording is
  not the whole rule: ext2-xl, gauss-xl and sinc-MG were measured at least 150 dB down at 22.05 kHz [sautium-atlas] and are
  still marked **N**. What separates them from the Y filters is the corner: their −3 dB point is at 21.78-21.79 kHz, that of the
  Y ones at 21.02 kHz or lower. The ½ group (poly-sinc, -short, ext, ext2-short, xtr, gauss-short) mostly has an early corner and a
  transition too wide to be finished at 22.05 kHz. poly-sinc-xtr breaks the pattern: its −3 dB point is at 21.72 kHz, close to
  the N-marked xl filters, and it is only 34 dB down at 22.05 kHz, yet it is marked ½. So Y = "fully attenuated by the
  source Nyquist **and** starting about 1 kHz or more below it" holds for the long poly-sinc, gauss and sinc filters (the older FIR and
  FFT types are Y at 41-43 dB down), while ½ is the
  designer's label and follows no rule we could find (inference from the manual's column and the measured responses). It says nothing about ring length: sinc-Mx is Y. "There is no harm in using apodizing filter for content that doesn't need one. But there is harm
  using non-apodizing filter for content that would need one" (vendor claim). The **Apod counter** increments on
  "detected errors that originate from the recording ADC or mastering tools"; ">10 during any single track" means use
  an apodizing filter [hqp-manual-631 §2.6, §4.6]. Its criterion is not published. What Laako
  tells listeners to listen for (glare, brightness) is a designer's opinion [roon-hqp-2023];
  one forum ABX with two high-count tracks found no audible difference (poly-sinc-gauss-xla vs -xl, the difference
  file audible only at +20 dB) [roon-abx-2023], n = 1, not a controlled test.
- **ESS Sabre** "apodizing fast roll-off" (the default on the ES9038Q2M): linear phase, group delay 35/fs, passband
  0.409 fs (0.075 dB), −3 dB 0.461 fs, stopband < −80 dB at 0.5 fs and < −100 dB at 0.66 fs [es9038q2m p. 53]: at
  44.1k, 18.0 kHz / 20.3 kHz (−3 dB) / −80 dB at 22.05k. A linear-phase apodizer like R4.
- **Wolfson/Cirrus WM8741**: Responses 4 and 5 at low rates are "Linear phase apodising" and "Minimum phase
  apodising": passband 0.417 fs, stopband 0.500 fs, −116 / −112 dB at fs/2 [wm8741 Tables 39, 64]. R4 in §4 uses these
  edges.
- **Mytek** "APDZ" is described by Mytek as "apodizing, fast roll-off linear phase" (quoted by a user [roon-apod-anyone];
  a forum reply suggests it is the Sabre preset, unverified).
- **AKM, TI, Cirrus CS43xx** use no "apodizing" label; their "sharp" filters are half-band-like (−6 dB at fs/2), i.e.
  non-apodizing (`dac-chip-filter-menus.md`).

The common thread: on every current menu "apodizing" implies a stopband reached by fs/2 (sometimes also minimum
phase); none of them can be Craven-gentle at 44.1k.

## 8. The 96k case, and the B-spline hierarchy

Computed (`apodizing_examples.out`, last section): a 96k recording made by a sharp 40-48 kHz ADC, reconstructed by a
Nyquist-type 44-52 kHz filter rings above −100 dB for ±0.44 ms; with a Craven-style taper from 20 to 40 kHz instead,
±0.18 ms (linear phase) or 0.05 ms before / 0.30 ms after (minimum phase), with no loss below 20 kHz (−6 dB at 30 kHz,
−121 dB at 40 kHz). The apodizer works exactly as §2 predicts.

Craven's own 96k filters do better than our taper (`craven2004.out` §5, chain of a half-band or a sharp ADC and a half-band DAC; ring above −100 dB): none 0.70
or 1.06 ms each side; our 20-40 kHz taper (160 dB version) 0.23; his spline (n = 3) 0.35; his symmetric B 0.13 with −0.14 dB at 20 kHz; his F **0.06 ms before, 0.24
after**, −0.10 dB at 20 kHz, 25 µs of delay variation. With F the result is the same to the microsecond for both ADCs. They start to fall from 20 kHz without a
corner, which costs a tenth of a dB and saves nearly half the ring.

His numerical filter for 96k (2004 Table 6 B) is the best balanced of the three (`craven2003.out` §2-3): **0.06 ms before, 0.17 after**, −0.04 dB at 20 kHz, 13 µs of delay variation, half of F's. The price is
a pre-swing at −49.5 dB of the peak, where F has −77 dB. The printed taps are for 192 kHz; at 96 kHz take every second one, doubled (33 taps from index −20: same response below 48 kHz, −108 dB there). If phase must be linear to 20 kHz, Table 6 C does it with ±0.001 dB
of ripple, 0.12/0.20 ms and +0.32 dB at 26 kHz; the symmetric B has a shorter tail and fewer taps. At 192k the numerical filter gains nothing over D. Which of them sounds better is not known.

Stuart & Craven 2019 push this further for capture and distribution: sampling and reconstruction kernels that are
B-splines (rectangle convolved with itself n times, FT `sinc^n`, approaching a Gaussian), with a minimum-phase
maximally-flat corrector for the passband droop; at 96k a triangle-plus-triangle system has a total extent of four
sample periods (42 µs) and a 2.5 dB droop at 20 kHz, reduced to 0.14 dB by a 2nd-order flattener at the cost of one
more sample of extent (Table 3); their implementation runs 192 → 96 → 192 kHz with 6-tap filters each side (11 taps
combined); images are accepted at "at least 40 dB below" for image frequencies under 20 kHz [stuart-craven2019 §4.5-
4.7, Table 3; vendor authors]. That is the root of MQA's "short, leaky" filters; folding, encapsulation and the MQA
controversy are topic 12's. The time-domain side is here: such kernels trade stopband (tens of dB) for an impulse
response a few samples long; at 44.1/48k they leak strongly (the measured MQA filters' 25 kHz image of a 19.1 kHz
tone is only 10-17 dB down [sph-brooklyn, sph-mqa-tested1]).

## 9. Open questions and experiments

- **Settled since:** the Craven 2004 designs (§1a). **Open:** whether any 44.1k
  apodizer's in-band cost (0.5-3.6 dB at 20 kHz, or 0.4-0.5 ms of top-octave group delay if minimum phase) is worth its
  time-domain gain — topic 05.
- **Experiment D (matched apodizer).** Estimate the recording's transition (centre, width) from its spectrum and the
  pre-tails of isolated transients (`ringing-and-gibbs.md` §9 B), then choose the reconstruction's stopband edge just
  below that transition start and its width no narrower than the recording's. Measure, on real tracks, the system
  ring before and after (§4's metrics). This is the per-recording version of Craven's argument and the most
  defensible "apodizing" an upsampler can do at 44.1k.
- **Experiment E (less pre-response).** Compare, on the same tracks, (i) R3/R5-style attenuation and (ii) an
  intermediate-phase reconstruction with p = 0.25 (SoX `-p 12.5`; `phase-and-minimum-phase.md` §6), at equal in-band magnitude. The
  metric: pre-response energy above −60/−100 dB and the in-band group delay at 15/19/20 kHz.
- **Experiment F (96k+ sources).** For hi-res input, a 20-40 kHz apodizer (minimum phase or linear) instead of a
  Nyquist sinc-Ll: computed above, 2.5× shorter ring at no in-band cost; it removes everything above 40 kHz,
  including any genuine ultrasonic content, which is the trade to state.
