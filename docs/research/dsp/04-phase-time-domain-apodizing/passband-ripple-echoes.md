# Paired echoes: the time-domain effect inside the passband (passband ripple, Wheeler, Lagadec-Stockham, Dunn, Purifi)

**Summary.** A cosine ripple of relative size δ and period 1/τ in a filter's passband is exactly two copies of the
signal at ±τ, each δ/2 (linear phase), or one copy of size δ after it (minimum phase). Each is a broadband echo of
the whole passband, so every transient gets a faint early copy: a datasheet's "±0.005 dB" allows echoes up to −71 dB about 0.3-1.3 ms before and after the sound. Computed with a band-limited probe: a 225-tap Parks-McClellan design (±0.01 dB,
120 dB) gives −66.0 dB at ±1.24 ms, reproducing Purifi's 2026 figure; the minimum-phase version one echo at −60 dB.
Window-designed sincs have passband ripple about equal to their stopband ripple: echoes are at −124 dB for a 100 dB Kaiser and at −185 dB for a
32,767-tap one (§3a, a probe without a floor).
Equiripple designs with a heavily weighted stopband, typical of DAC chips, are the bad case. Ripple sets the echo
level, length sets its time.

**Contents**
1. The relation (Wheeler 1939), with numbers
2. History: Lagadec & Stockham 1984, Dunn 1998, Howard 2006, Purifi 2026
3. Computed: echoes of real filter types, measured with a probe; 3a. Topic 05's figures reconciled
4. Datasheet ripple to echo level: the DAC chips
5. Why window designs are immune and equiripple chip filters are not
6. Minimum-phase conversion as a source of ripple
7. Consequences for our chain, and a test to adopt

Scripts: `scripts/paired_echoes.py`, `scripts/echo_levels.py`, `scripts/echo_length.py` (each with `.out`).

---

## 1. The relation

Write the passband as `H(f) = e^{−j2πfD}·[1 + δ·cos(2πfτ)]` (linear phase, bulk delay D). Since
`cos(2πfτ) = (e^{j2πfτ} + e^{−j2πfτ})/2`, the impulse response is `h(t) = h₀(t − D) + (δ/2)·h₀(t − D + τ) +
(δ/2)·h₀(t − D − τ)`: the main response plus two scaled copies τ before and τ after. A single late copy
`1 + δe^{−j2πfτ}` gives both a magnitude ripple of δ and a phase ripple; adding the early mirror cancels the phase
ripple, so **a pair of echoes is the price of linear phase with ripple** (Wheeler, "The interpretation of amplitude
and phase distortion in terms of paired echoes", Proc. IRE 27(6):359-384, 1939; cited from [purifi-preecho-2026,
dunn1998, lagadec-stockham1984]; the derivation is two lines and is checked numerically in §3). A minimum-phase filter with the same
|H| puts one echo of size δ after the sound, 6 dB stronger than each of the pair. Ripple in dB, ±r, gives
`δ = 10^{r/20} − 1 ≈ 0.1151·r` (computed, `paired_echoes.out`):

| passband ripple | each echo of the pair (linear phase) | single echo (minimum phase) |
|---|---|---|
| ±0.5 dB | −30.5 dB | −24.5 dB |
| ±0.2 dB | −38.7 dB | −32.7 dB |
| ±0.035 dB | −53.9 dB | −47.9 dB |
| ±0.01 dB | −64.8 dB | −58.8 dB |
| ±0.005 dB | −70.8 dB | −64.8 dB |
| ±0.001 dB | −84.8 dB | −78.8 dB |
| ±0.0001 dB | −104.8 dB | −98.8 dB |
| ±0.00001 dB | −124.8 dB | −118.8 dB |
| ±1.5·10⁻⁷ dB | −161.3 dB | −155.3 dB |

Rule of thumb: the echo is about 6 dB below the ripple's linear amplitude, i.e. "ripple level − 6 dB"
[purifi-preecho-2026]. An equiripple passband has ripples of period roughly `fs_filter/N` (one cycle per two zeros),
so its echoes sit near the ends of the impulse response, at about ±half the filter length: they are hidden inside the
band-edge ringing on any impulse plot, which is why they were forgotten (§2).

## 2. History

- **Lagadec & Stockham 1984** (AES preprint 2097, Studer and Soundstream; an unreviewed manuscript, read in full) brought Wheeler's echo pairs, which they credit, to digital
  audio [lagadec-stockham1984].
  - *The audible case was not a converter filter* (this text used to say so). It was a 512-band noise-reduction filter bank, linear phase, with **±0.5 dB** of ripple overall.
    Its model is our §1 rule: 1024 ripple cycles up to Nyquist, e(f) = 0.05·cos(2π·2048·f/fs), so two echoes of 0.025, "32 dB below the main pulse", 2048 samples or 40 ms away
    (±0.5 dB is exactly 0.059, i.e. −30.5 dB; their measured figure is "ca. −30 dB"). The **±0.2 dB** in Dunn and Purifi is the paper's figure for *typical converter filters*, to which it gives echoes of about −40 dB;
    ±1 dB for cascaded converters gives −25 dB.
  - *What was heard:* on a 400 Hz tone burst the change of attack was "very perceptible to a majority of untrained listeners". No listener count, level or method is given. The cure was ripple below 0.001 dB.
  - *For converters they claim no such thing:* audibility "has been proven only in some cases"; calling the effect major without proof "would be unscientific", and so would calling it inaudible. Simple
    anti-aliasing filters with components "of similar amplitude seem to give fewer causes for objections". Today's echoes lie 0.3-1.5 ms from the sound, not 40 ms outside backward masking, so the result does not carry over [purifi-preecho-2026].
  - *Echo levels they measured in 1984 equipment* (Fig. 11; ripple, roll-off and, unless linearised, phase together, so not comparable with §3): analogue filters −8 to −15 dB, a sampling-rate converter −18 dB, an oversampling digital filter −30 dB, new designs −40 to −60 dB.
- **Dunn 1998** (AES preprint 4734, Nanophon; the author's own copy was read in full) tabled the ripple of
  contemporary converter chips and its echoes: ADC ±0.005 dB → −68 dB at ±0.3 ms; DAC filter ±0.000015 dB → −118 dB
  at ±0.8 ms; DAC ±0.035 dB → −51 dB at ±0.3 ms; ADC last stage ±0.003 dB → −72 dB at ±0.7 ms (at 48 kHz). He
  showed the echoes sit at the start and end of the impulse response "where the amplitude is smallest", pointed to
  ripple-free designs (Wilkinson's "high-fidelity" FIR filters, IEE Proc. G 138(2), 1991; METEOR, Steiglitz-Parks-
  Kaiser 1992), and showed that at 96k a 63-tap filter with a relaxed transition gets ±0.000006 dB, i.e. −126 dB at
  ±0.18 ms; he asked for audibility tests of echo pairs [dunn1998]. He also tabled the worst-case overshoot (sum of
  |coefficients|) of such filters: 2.9-5.7 dB, the headroom a pathological input needs (topic 11).
- **Howard 2006** (Stereophile, "Ringing False") recounted Lagadec-Stockham, judged the problem solved by modern
  ripple (±0.0002 dB) and moved on to energy smear [sph-ringing-false]. Purifi's 2026 measurements say otherwise.
- **Purifi 2026** (Putzeys and Risbo, Danish Sound Day talk and tech note): a 9-tap Dolph-Chebyshev probe at 44.1k,
  140 dB down above the band edge, cannot excite ringing, so what remains around it is the echo. Measured: a consumer
  DAC chip's sharp linear filter −114 dB at 0.74 ms early; the same DAC's *apodizing* setting −86 dB (28 dB more), its
  minimum-phase setting single echoes after the sound at −96 and −103 dB; another current chip's sharp filter
  (datasheet ±0.005 dB) −73 dB pre-echo, its minimum-phase mode one echo at −66.5 dB at 0.58 ms; NPC's 1995 SM5842
  (±0.00002 dB, half-band) estimated about −130 dB; Roon's default 96→48k converter nothing above −160 dB before the
  sound; their EigenDAC's filter ±1.5·10⁻⁷ dB (echoes below −160 dB), linear phase, −0.1 dB at 20 kHz, coefficients
  wider than 24 bits [purifi-preecho-2026]. These are vendor measurements of anonymised products (class (c) evidence,
  with a published probe anyone can rerun).

## 3. Computed: echoes of real filter types (`paired_echoes.out`)

Method: the 9-tap Dolph-Chebyshev 140 dB probe at 44.1k is interpolated by each filter; the reference is the probe
through a filter with the same phase and unit magnitude to 22.05 kHz (for minimum-phase filters: the minimum-phase
filter of the same magnitude with the 0-20 kHz ripple removed); the residual's envelope, relative to the output
peak, is reported outside ±0.15 ms. Below about −160 dB the probe's own stopband limits the method.

| Filter | passband ripple 0-20 kHz | largest pre-echo | largest post-echo |
|---|---|---|---|
| Parks-McClellan 225 taps @88.2k, weighted for ±0.01 dB / 120 dB (Purifi's example) | +2·10⁻⁵ / −0.0174 dB | **−66.0 dB at −1.24 ms** | −66.0 dB at +1.24 ms |
| same magnitude, minimum phase | same | none (residual −76 dB at the guard edge) | **−60.0 dB at +1.25 ms** |
| Parks-McClellan 227 taps @88.2k, equal weights | ±6·10⁻⁴ dB | −88.8 dB at −1.27 ms | −88.8 dB at +1.27 ms |
| Kaiser windowed sinc, 100 dB, 277 taps @88.2k | ±9·10⁻⁵ dB | −124.3 dB at −1.58 ms | −124.3 dB at +1.58 ms |
| same, minimum phase | same | none | −120.3 dB at +1.58 ms |
| Kaiser windowed sinc, 150 dB, 427 taps | ±3·10⁻⁷ dB | below floor (−161 dB) | below floor |

The first row reproduces Purifi's published −66 dB at ±1.24 ms exactly, which validates the method; the second confirms the single post-echo 6 dB above the pair.

## 3a. Without the probe's floor: topic 05's figures (`echo_levels.out`)

Topic 04 gave long windowed sincs "below −160 dB" and topic 05 "below −120 dB". Both probes leak: a 140 dB Chebyshev
pulse has energy at −140 dB in the band the filter removes, and that shows up as "echo". Here the probe is defined in
frequency and is *exactly* zero above its edge, so the residual `P(f)·(H(f)/H(0) − 1)` holds the ripple and nothing
else. Two edges are used, 17 kHz and 20 kHz (a filter that already droops below 20 kHz shows its droop near t = 0,
not an echo). Check: a synthetic ripple of 10⁻⁶ gives −126.0 dB each as a pair and −120.0 dB single, as §1 says.

| Filter | largest echo, probe to 17 kHz | probe to 20 kHz | at |
|---|---|---|---|
| topic 05's LONG (Kaiser β = 14, 32,767 taps at 352.8k) | −188 dB | −185 dB | 46.5 ms, the ends |
| topic 05's SHORT (Kaiser β = 9, 601 taps) | −118 dB | −114 dB | 0.9 ms |
| Parks-McClellan 225, ±0.01 dB | −66 dB | −66 dB | 1.24 ms |

**Reconciliation.** Neither statement was false and neither was the answer: both were probe floors. Topic 05's −143.6 dB
for its LONG filter, found at ±0.19 ms, right beside its probe, is the probe's own −140 dB leakage; the filter's echo
is at −185 dB, 46 ms away. Topic 04's −161 dB was likewise its probe. There is no single figure for "long windowed sincs":
the level depends on window and length (next table). Topic 05 repeated the
calculation with a separately written script and agrees within 4 dB: LONG −186 dB, SHORT −116 dB.

**Window and length both set the level** (`echo_length.out`; this text used to say that tap count sets only *when* the echo comes, which is
wrong). The same window at growing length, 352.8k, corner 22.05 kHz, probe to 17 kHz. The first figure is for a filter whose last tap falls
on a crest of the sinc, the second for one whose last tap falls on a zero:

| Window | about 600 taps | 1,200 | 2,400 | 9,600 | 32,770 | per doubling, settled |
|---|---|---|---|---|---|---|
| Kaiser β = 9 | −118 / −111 dB | −125 / −117 | −130 / −122 | −142 / −134 | −152 / −145 | 6 dB |
| Kaiser β = 14 | −155 / −156 | −165 / −159 | −172 / −164 | −184 / −176 | −194 / −187 | 6 dB |
| Lanczos | −87 / −90 | −99 / −101 | −111 / −113 | −135 / −137 | −157 / −159 | 12 dB |
| Hann | −109 / −109 | −128 / −127 | −146 / −145 | −182 / −181 | −214 / −213 | 18 dB |
| Chebyshev 120 dB | −147 / −141 | −141 / −145 | −140 / −151 | −139 / −163 | **−139 / −173** | **0** / 6 dB |

- **The slope follows how the window ends:** a step (Kaiser) 6 dB, a corner (Lanczos) 12 dB, a smooth touch (Hann) 18 dB. The length alone sets the
  echo's time.
- **Where the rule starts.** Lanczos and Hann follow it from 600 taps. Kaiser settles to within 1 dB of 6 dB per doubling from about 1,200 taps at β = 9 and 2,400 at
  β = 14. Its sidelobes go as sin(√(x² − β²))/√(x² − β²) with x = πNΔf/fs, Δf being the distance from the corner to the probe's edge (5 kHz here); they
  reach the plain sin(x)/x only when the phase shift β²/2x is small, i.e. for N above about β²·fs/(2πΔf) = 900 and 2,200 taps. (Derived here;
  it fits the table.) Below that, single steps vary from 3 to 10 dB.
- **The last tap's place on the sinc matters**, by 7 dB for Kaiser. The first version of this table took lengths without regard to it: 601 taps end on a
  crest and 1,201 on a zero, so Kaiser β = 9 seemed to get 1 dB *worse* with length. With the phase held, 600 to 1,200 taps gains 5-7 dB.
- **Chebyshev is not a numerical fault.** The first version gave −168.7 dB at 19,201 taps and −147.3 dB at 32,767. An 80-bit computation of the window gives the same
  levels, and taps within 10⁻⁹ of scipy's. The cause is real: a Dolph-Chebyshev window has an isolated spike on its end taps (0.56 % of the centre at
  32,767 taps, 150 times its neighbour) that grows in proportion to N, while the sinc there falls as 1/N. The echo of that spike therefore never falls: −139 to −141 dB at every
  length from 1,200 taps up. If the last tap sits on a zero of the sinc, the spike is multiplied by zero and the echo falls 6 dB per doubling. 1,201 to 19,201 taps all end on a
  zero, 32,767 does not. In practice: end a Chebyshev-windowed sinc on a zero, or drop its two end taps (the latter not computed).
- **SHORT to LONG in topic 05** (69 dB) splits into 27-32 dB for length and 37-42 dB for the window, depending on which is changed first (length first 27 + 42, window
  first 32 + 37).

## 4. Datasheet ripple to echo level: the DAC chips

The datasheet passband ripple is an upper bound, so the echo level computed from it is a bound too (§1 rule; times
need the ripple period, which datasheets do not give; Purifi measured 0.58-0.74 ms for current chips):

| Chip, filter (`dac-chip-filter-menus.md`) | passband ripple spec | echo bound (pair / single) |
|---|---|---|
| AKM AK4497/4493 sharp and short-delay sharp | ±0.005 dB | −71 dB pair / −65 dB single |
| ESS ES9038PRO/Q2M linear fast ("pass band ripple and bandwidth" 0.002 dB to 0.453 fs) | 0.002 dB | −79 dB pair if ±0.002 dB (−85 dB if peak-to-peak) |
| ESS minimum phase fast | 0.005 dB | −65 dB single |
| ESS apodizing fast (same row: 0.075 dB to 0.409 fs) | 0.075 dB | no useful bound: −47 dB if all of it were ripple, but at the edge of an early roll-off most of it is probably droop, which makes no distant echo. Purifi *measured* an apodizing preset (chip not named) at −86 dB, 28 dB worse than the same DAC's linear filter |
| TI PCM1792A/94A sharp | ±0.00001 dB | −125 dB pair |
| TI PCM5x42 normal / low latency / high attenuation | ±0.01 / ±0.001 / ±0.0005 dB | −65 pair / −79 single / −91 pair |
| NPC SM5842 (1995), from Purifi | ±0.00002 dB | about −130 dB (Purifi's estimate) |

The ESS datasheets print the apodizing preset's passband deviation as "pass band ripple", 37 times the linear preset's
[es9038pro-ds], but do not say how much of it is ripple. (The text used to call this preset "by its own specification
the worst for passband echoes"; a specification bound cannot show that.) By their *bounds*, the 1990s TI and NPC filters
are 45-55 dB better than today's AKM and ESS sharp presets.

## 5. Why window designs are immune and equiripple chip filters are not

A window-designed sinc has passband and stopband deviations of the same size (the window's spectral leakage is the
error on both sides of the edge): a 100 dB Kaiser has ±9·10⁻⁵ dB ripple, 150 dB ±3·10⁻⁷ dB (computed). A
Parks-McClellan design lets the designer trade them: weighting the stopband by `δp/δs` (here 1150) buys 120 dB of
stopband with ±0.01 dB passband in 225 taps, and the datasheet looks fine. The equal-weight equiripple design of the
same length has 0.0006 dB ripple and echoes 23 dB lower. A half-band filter forces `δp = δs`, which is why the
1990s half-band chips were so clean [purifi-preecho-2026; dunn1998 §3.2]. Window-designed sincs are therefore on the right side of this by construction, unless they are very
short. The other risks are equiripple designs, chip presets and approximations.

## 6. Minimum-phase conversion as a source of ripple

A cepstral minimum-phase conversion with too small an FFT aliases the cepstrum (`phase-and-minimum-phase.md` §3, §5);
the error appears as a perturbation of |H| across the band, i.e. as passband ripple and therefore as a single
post-echo of the same size. A minimum-phase variant built offline must be checked for its passband deviation, not only
its stopband: the target is the same ≤ 10⁻⁷ dB as the linear-phase original. Single-precision or 24-bit coefficient
storage likewise sets a ripple floor (Purifi: "24 bits is not enough" at ±1.5·10⁻⁷ dB) (topic 10 for numerics).

## 7. Consequences for our chain, and a test to adopt

1. **Adopt the probe test** for every filter we ship and for every variant (minimum, intermediate phase), with the probe that is
   defined in frequency and exactly zero above its edge (§3a, `scripts/echo_levels.py`): report the largest residual before and
   after the sound. Target: below −140 dB, i.e. passband ripple ≤ ±10⁻⁶ dB. It takes a script, not a device. (The text used
   to recommend the 9-tap 140 dB Dolph-Chebyshev pulse here; its own leakage is −140 dB, so it cannot verify that target.
   It remains the right probe for *hardware*, where it can be played as a file and converters stop at about −120 dB.)
2. **Specify passband ripple, not only stopband**, in our filter tables; for window designs it follows from the
   stopband, for any equiripple or least-squares design it must be stated.
3. **For a DAC fed at 705.6/768k**, the chip's own audio-band filter is bypassed or reduced (`dac-chip-filter-menus.md`
   §4), so the chip's −65 to −79 dB echo bounds do not apply; at 1x input they would.
4. **Audibility** of echo pairs at −60 to −120 dB and 0.3-1.5 ms is untested in the literature read here (Lagadec & Stockham asked
   for it in 1984, Dunn in 1998, Purifi in 2026); designer claims that in-band ripple is "quite noticeable" in blind tests
   [purifi-eigendac-wp] are class (c). Topic 05 owns the question.
